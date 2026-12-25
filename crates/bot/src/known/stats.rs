//! What the game's tables say about units, buildings and everything else.

use std::collections::HashMap;
use std::path::Path;

use coc_assets::tables;
use coc_vision::Resource;
use coc_vision::screens::cards;
use coc_vision::screens::obstacles::Ordinary;
use coc_vision::screens::upgrades::List;

use super::Error;
use crate::attack::follow::Walk;
use crate::attack::order::{Group, Troop};
use crate::chores::Super;
use crate::known::facts::{self, AllFacts};
use crate::report;

/// Buildings from this Town Hall on aren't in most bases.
const LATE: u32 = 10;

/// What tapping a fighting troop's card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    /// Something that works once. The game does it when the troop dies, at last.
    Once,
    /// Something that works again after a while.
    Again,
    /// Changes how it fights until the next tap.
    Switch,
}

/// From the game's tables. Troops whose ability works by itself aren't in it.
pub fn abilities(assets: &Path) -> Result<HashMap<String, Ability>, Error> {
    let mut tapped = HashMap::new();
    for row in table(assets, "special_abilities")? {
        let is = |key| row.get(key).is_some_and(|v| v == "TRUE");
        let number = |key| row.get(key).and_then(|v| v.parse::<u64>().ok());
        let Some(name) = row.get("Name").filter(|_| is("ActiveAfterPlayerInput")) else {
            continue;
        };
        let ability = if is("DeactivateAfterPlayerInput") {
            Ability::Switch
        } else if number("MaxActivations") == Some(1) {
            Ability::Once
        } else {
            Ability::Again
        };
        tapped.entry(name.clone()).or_insert(ability);
    }
    let mut out = HashMap::new();
    for row in table(assets, "characters")? {
        let builder = row.get("VillageType").is_some_and(|v| v == "1");
        let (Some(name), Some(all)) = (row.get("Name"), row.get("SpecialAbilities")) else {
            continue;
        };
        if let Some(ability) = all.split(';').find_map(|one| tapped.get(one))
            && builder
        {
            out.entry(name.clone()).or_insert(*ability);
        }
    }
    Ok(out)
}

pub(super) fn table(assets: &Path, name: &str) -> Result<Vec<HashMap<String, String>>, Error> {
    let table = std::fs::read(assets.join(format!("tables/logic/{name}.csv")))?;
    Ok(tables::rows(&table).map_err(|e| e.to_string())?)
}

/// What can be upgraded in the home village, as the game writes it in English.
pub fn upgrades(assets: &Path, list: List) -> Result<Vec<String>, Error> {
    let files: &[&str] = match list {
        List::Buildings | List::BuilderBuildings => &["buildings", "traps", "heroes"],
        List::Army | List::BuilderArmy => &["characters", "spells"],
        List::Equipment => &["character_items"],
        List::Pets => &["pets"],
    };
    named(assets, files, list.is_builder())
}

/// The heroes of the home village, the same way.
pub fn heroes(assets: &Path) -> Result<Vec<String>, Error> {
    named(assets, &["heroes"], false)
}

/// What the game calls everything in some tables, of one village.
fn named(assets: &Path, files: &[&str], builder: bool) -> Result<Vec<String>, Error> {
    let texts = texts(assets)?;
    let mut names = Vec::new();
    for file in files {
        for row in table(assets, file)? {
            let there = row.get("VillageType").is_some_and(|v| v == "1");
            let own = there == builder;
            let name = row.get("TID").and_then(|tid| texts.get(tid));
            if let Some(name) = name.filter(|name| own && !names.contains(*name)) {
                names.push(name.clone());
            }
        }
    }
    Ok(names)
}

/// The Clan Games' challenges that aren't switched off.
pub fn challenges(assets: &Path) -> Result<HashMap<String, Option<report::Village>>, Error> {
    let texts = texts(assets)?;
    let mut challenges = HashMap::new();
    for row in table(assets, "tasks")? {
        let text = |key: &str| row.get(key).map_or("", String::as_str);
        let Some(title) = texts.get(text("TID")) else {
            continue;
        };
        if text("Disabled").eq_ignore_ascii_case("true") {
            continue;
        }
        let village = match text("TaskType") {
            "DestroyHomeBuildings"
            | "DestroyHomeWalls"
            | "GetHomeBattleStars"
            | "GetHomeBattleDestruction" => Some(report::Village::Home),
            "LootResources" if text("ProgressType") == "Accumulative" => {
                Some(report::Village::Home)
            }
            "GetBuilderBattleStars"
            | "GetBuilderBattleDestruction"
            | "DestroyBuilderBuildings"
            | "DestroyBuilderWalls" => Some(report::Village::Builder),
            "DestroyBuilding" if text("Data1").starts_with("BB ") => Some(report::Village::Builder),
            // Not every base has what comes late.
            "DestroyBuilding" if text("MinTHLevel").parse().unwrap_or(0) < LATE => {
                Some(report::Village::Home)
            }
            _ => None,
        };
        challenges.insert(title.clone(), village);
    }
    Ok(challenges)
}

/// What scripts get to know about buildings.
pub fn building_facts(assets: &Path) -> Result<AllFacts, Error> {
    Ok(facts::facts(&table(assets, "buildings")?))
}

/// How many tiles every spell reaches around its middle, by its name.
pub fn spells(assets: &Path) -> Result<HashMap<String, f64>, Error> {
    let mut all = HashMap::new();
    // The first level's row. The others reach as far.
    for row in table(assets, "spells")? {
        let radius = row.get("Radius").and_then(|v| v.parse::<f64>().ok());
        if let (Some(name), Some(radius)) = (row.get("Name"), radius) {
            all.entry(name.clone()).or_insert(radius / 100.0);
        }
    }
    Ok(all)
}

/// How every unit gets around, by its name.
pub fn walks(assets: &Path) -> Result<HashMap<String, Walk>, Error> {
    let groups = groups(assets)?;
    let mut walks = HashMap::new();
    for table_name in ["characters", "heroes", "pets"] {
        // The first level's row. The others are as fast.
        for row in table(assets, table_name)? {
            let number = |key| row.get(key).and_then(|v| v.parse::<f64>().ok());
            let speed = number("Speed");
            let (Some(name), Some(speed)) = (row.get("Name"), speed) else {
                continue;
            };
            let is = |key| {
                row.get(key)
                    .is_some_and(|v: &String| v.eq_ignore_ascii_case("true"))
            };
            walks.entry(name.clone()).or_insert(Walk {
                speed: speed / 100.0,
                digs: is("IsUnderground"),
                flies: is("IsFlying"),
                weight: match groups.get(name) {
                    Some(Group::Healers) => 1.0,
                    // Heroes need no space, but matter as much as large troops.
                    _ => number("HousingSpace").unwrap_or(25.0),
                },
            });
        }
    }
    Ok(walks)
}

/// The super troops that can be activated for dark elixir at any time.
pub(super) fn supers(assets: &Path) -> Result<Vec<Super>, Error> {
    let rows = table(assets, "super_licences")?;
    let one = |row: &HashMap<String, String>| {
        let always = row.get("EnabledByCalendar").is_none_or(String::is_empty);
        let dark = row.get("Resource").is_some_and(|with| with == "DarkElixir");
        Some(Super {
            name: row.get("Replacement").filter(|_| always && dark)?.clone(),
            price: row.get("ResourceCost")?.parse().ok()?,
        })
    };
    Ok(rows.iter().filter_map(one).collect())
}

pub(super) fn texts(assets: &Path) -> Result<HashMap<String, String>, Error> {
    let texts = std::fs::read(assets.join("tables/localization/texts.csv"))?;
    let texts = tables::rows(&texts).map_err(|e| e.to_string())?;
    let text =
        |row: &HashMap<String, String>| Some((row.get("TID")?.clone(), row.get("EN")?.clone()));
    Ok(texts.iter().filter_map(text).collect())
}

/// The obstacles that grow again. Those from events cost and give something
/// else, never come back, and players like to keep them.
pub fn obstacles(assets: &Path) -> Result<Vec<Ordinary>, Error> {
    let texts = texts(assets)?;
    let mut out: Vec<Ordinary> = Vec::new();
    for row in table(assets, "obstacles")? {
        let text = |key: &str| row.get(key).map_or("", String::as_str);
        let price = text("ClearCost").parse().unwrap_or(0);
        let resource = match text("ClearResource") {
            "Gold" => Resource::Gold,
            "Elixir" => Resource::Elixir,
            _ => continue,
        };
        let home = ["", "0"].contains(&text("VillageType"));
        let grows = ["", "Diamonds"].contains(&text("LootResource"))
            && ["", "0"].contains(&text("LootCount"))
            && text("ExportName").starts_with("env_");
        let Some(name) = texts
            .get(text("TID"))
            .filter(|_| home && grows && price > 0)
        else {
            continue;
        };
        let one = Ordinary {
            name: name.clone(),
            price,
            resource,
        };
        if !out.contains(&one) {
            out.push(one);
        }
    }
    Ok(out)
}

/// What every unit is for, by its name.
pub fn groups(assets: &Path) -> Result<HashMap<String, Group>, Error> {
    let mut out = HashMap::new();
    for (file, kind) in [
        ("characters", cards::Kind::Troop),
        ("heroes", cards::Kind::Hero),
    ] {
        for row in table(assets, file)? {
            let text = |key| row.get(key).map_or("", String::as_str);
            let number = |key| text(key).parse::<f64>().unwrap_or(0.0);
            let siege = text("IconExportName").contains("siege");
            let group = if kind == cards::Kind::Hero {
                Group::of_hero(number("AttackRange"))
            } else if siege {
                Group::Sieges
            } else {
                Group::of_troop(&Troop {
                    hitpoints: number("Hitpoints"),
                    damage: number("DPS"),
                    space: number("HousingSpace"),
                    target: text("PreferedTargetBuildingClass"),
                })
            };
            // The first row has all of it, the others are for higher levels.
            if !text("Name").is_empty() {
                out.entry(text("Name").to_string()).or_insert(group);
            }
        }
    }
    Ok(out)
}
