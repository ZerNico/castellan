//! What a user can choose from, with the names the game shows.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use coc_assets::playing;
use coc_script::Village;
use coc_vision::screens::upgrades::List;
use serde::Serialize;
use utoipa::ToSchema;

use super::pictures::exports;
use super::stats::{groups, supers, table, texts, upgrades};
use super::{BUILDER, Error, HOME, kinds};

/// A unit the player can train, for choosing it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Unit {
    /// Its name in the game's tables, which configs use.
    pub name: String,
    /// How the game writes it.
    pub label: String,
}

/// Something an army can have, for putting one together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Part {
    /// Its name in the game's tables, for its picture.
    pub name: String,
    /// How the game writes it.
    pub label: String,
    pub kind: PartKind,
    /// Its number in the game's links to share armies.
    pub id: u32,
    /// How much room it takes.
    pub space: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Hero,
    Troop,
    Siege,
    Spell,
}

/// The names attack scripts get, by their types in `home.d.ts` and `builder.d.ts`.
pub type Names = BTreeMap<&'static str, Vec<String>>;

/// Whether someone is trained in the Builder Base. The tables also have some that aren't any
/// more.
pub(super) fn is_trained_there(row: &HashMap<String, String>) -> bool {
    let is = |key: &str, value: &str| row.get(key).is_some_and(|v| v.eq_ignore_ascii_case(value));
    is("ProductionBuilding", "BB Barracks") && !is("DisableProduction", "true")
}

/// The names for a village. They're those of the game's tables, not what it shows.
pub fn names(assets: &Path, village: Village) -> Result<Names, Error> {
    let own = |name: &String| name.strip_prefix("BB ").map(String::from);
    let filled = |row: &HashMap<String, String>, key: &str| {
        row.get(key).is_some_and(|v| !v.is_empty() && v != "0")
    };
    let classes = |all: &str| kinds(assets, all).map(|all| all.into_iter().map(|k| k.name));
    let mut names = Names::new();
    match village {
        Village::Home => {
            let units = choices(assets)?.units.into_iter().map(|unit| unit.name);
            names.insert("UnitName", units.collect());
            let spells = table(assets, "spells")?;
            let brewed = spells.iter().filter(|row| {
                let off = ["DisableProduction", "EnabledByCalendar"];
                filled(row, "SpellForgeLevel") && !off.iter().any(|key| filled(row, key))
            });
            let brewed = brewed.filter_map(|row| row.get("Name").cloned());
            names.insert("SpellName", brewed.collect());
            names.insert("BuildingName", classes(HOME)?.collect());
        }
        Village::Builder => {
            let mut units = Vec::new();
            for row in table(assets, "characters")? {
                if is_trained_there(&row) {
                    units.extend(row.get("Name").and_then(own));
                }
            }
            for row in table(assets, "heroes")? {
                units.extend(row.get("Name").and_then(own));
            }
            names.insert("UnitName", units);
            let buildings = classes(BUILDER)?.filter_map(|name| own(&name));
            names.insert("BuildingName", buildings.collect());
        }
    }
    for all in names.values_mut() {
        all.retain(|name| !name.is_empty());
        all.sort();
        all.dedup();
    }
    Ok(names)
}

/// What a config can name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Choices {
    pub units: Vec<Unit>,
    /// Heroes, troops, siege machines and spells.
    pub parts: Vec<Part>,
    /// Buildings, traps and heroes, for builders.
    pub buildings: Vec<String>,
    /// Troops, spells and sieges, for the laboratory.
    pub army: Vec<String>,
    /// The same two for the Builder Base.
    pub builder_buildings: Vec<String>,
    pub builder_army: Vec<String>,
    /// Who can battle there.
    pub builder_heroes: Vec<Unit>,
    pub builder_troops: Vec<Unit>,
    /// What heroes can wear.
    pub equipment: Vec<String>,
    pub pets: Vec<String>,
    /// Those that can be activated.
    pub super_troops: Vec<String>,
}

pub fn choices(assets: &Path) -> Result<Choices, Error> {
    let texts = texts(assets)?;
    let groups = groups(assets)?;
    let is = |row: &HashMap<String, String>, key: &str| {
        row.get(key).is_some_and(|v| v.eq_ignore_ascii_case("true"))
    };
    let home = |row: &HashMap<String, String>| {
        row.get("VillageType")
            .is_none_or(|v| v.is_empty() || v == "0")
    };
    let label = |row: &HashMap<String, String>| texts.get(row.get("TID")?).cloned();
    let mut units: Vec<Unit> = Vec::new();
    let mut army: Vec<String> = Vec::new();
    for row in table(assets, "characters")? {
        let from = row.get("ProductionBuilding").map_or("", String::as_str);
        let real = ["Barracks", "Dark Barracks", "Siege Workshop"].contains(&from)
            && row
                .get("BarrackLevel")
                .is_some_and(|v| !v.is_empty() && v != "0")
            && !is(&row, "DisableProduction")
            && !is(&row, "EnabledByCalendar");
        let (Some(name), Some(label)) = (row.get("Name"), label(&row)) else {
            continue;
        };
        let known = units.iter().any(|unit| unit.label == label);
        if groups.contains_key(name) && real && home(&row) && !known {
            // Super troops follow their normal ones.
            if !is(&row, "EnabledBySuperLicence") {
                army.push(label.clone());
            }
            units.push(Unit {
                name: name.clone(),
                label,
            });
        }
    }
    for row in table(assets, "heroes")? {
        // Every level has a row.
        if let (Some(name), Some(label), true) = (row.get("Name"), label(&row), home(&row))
            && !units.iter().any(|unit| unit.name == *name)
        {
            units.push(Unit {
                name: name.clone(),
                label,
            });
        }
    }
    for row in table(assets, "spells")? {
        let brewed = row
            .get("SpellForgeLevel")
            .is_some_and(|v| !v.is_empty() && v != "0");
        let off = is(&row, "DisableProduction") || is(&row, "EnabledByCalendar");
        if let Some(label) = label(&row).filter(|l| brewed && !off && !army.contains(l)) {
            army.push(label);
        }
    }
    // What a Town Hall allows are the real ones.
    let halls = table(assets, "townhall_levels")?;
    // Rows leave out what isn't there yet, the last one has the most.
    let real: HashSet<&String> = halls.iter().flat_map(|row| row.keys()).collect();
    let mut buildings: Vec<String> = Vec::new();
    for file in ["buildings", "traps", "heroes"] {
        for row in table(assets, file)? {
            let allowed =
                file == "heroes" || row.get("Name").is_some_and(|name| real.contains(name));
            if let Some(label) =
                label(&row).filter(|l| allowed && home(&row) && !buildings.contains(l))
            {
                buildings.push(label);
            }
        }
    }
    let mut builder_buildings = upgrades(assets, List::BuilderBuildings)?;
    builder_buildings.retain(|label| !label.is_empty());
    // Only what the barracks train, not what others bring along.
    let mut builder_troops = Vec::new();
    let mut builder_heroes = Vec::new();
    for (file, all) in [
        ("characters", &mut builder_troops),
        ("heroes", &mut builder_heroes),
    ] {
        for row in table(assets, file)? {
            let ours = match file {
                "heroes" => !home(&row),
                _ => is_trained_there(&row),
            };
            let (Some(name), Some(label), true) = (row.get("Name"), label(&row), ours) else {
                continue;
            };
            // Every level of a hero has a row.
            if name.starts_with("BB ") && !all.iter().any(|unit: &Unit| unit.name == *name) {
                let name = name.clone();
                all.push(Unit { name, label });
            }
        }
    }
    let builder_army = builder_troops.iter().map(|unit| unit.label.clone());
    let builder_army = builder_army.collect();
    let parts = parts(assets, &units, &army)?;
    Ok(Choices {
        units,
        parts,
        buildings,
        army,
        builder_buildings,
        builder_army,
        builder_heroes,
        builder_troops,
        equipment: upgrades(assets, List::Equipment)?,
        pets: upgrades(assets, List::Pets)?,
        super_troops: supers(assets)?.into_iter().map(|one| one.name).collect(),
    })
}

/// Those of `units` and the spells in `army` that links to share armies can have.
fn parts(assets: &Path, units: &[Unit], army: &[String]) -> Result<Vec<Part>, Error> {
    let texts = texts(assets)?;
    let mut out: Vec<Part> = Vec::new();
    for file in ["heroes", "characters", "spells"] {
        let mut seen: Vec<String> = Vec::new();
        for row in table(assets, file)? {
            let text = |key: &str| row.get(key).map_or("", String::as_str);
            let number = |key: &str| text(key).parse::<u32>().ok();
            let name = text("Name");
            // Every level has a row, and the first row of all says what's in the columns.
            if name.is_empty() || name == "String" || seen.iter().any(|one| one == name) {
                continue;
            }
            seen.push(name.into());
            // Heroes are just counted, also those of the Builder Base.
            let id = match file {
                "heroes" => u32::try_from(seen.len() - 1).ok(),
                _ => number("GlobalID").map(|id| id % 1_000_000),
            };
            let label = texts.get(text("TID"));
            let known = match file {
                // Events and equipment have some with the same names.
                "spells" => {
                    number("SpellForgeLevel").is_some_and(|level| level > 0)
                        && ["DisableProduction", "EnabledByCalendar"]
                            .iter()
                            .all(|key| !text(key).eq_ignore_ascii_case("true"))
                        && label.is_some_and(|label| army.contains(label))
                }
                _ => units.iter().any(|unit| unit.name == name),
            };
            let (Some(id), Some(label), true) = (id, label, known) else {
                continue;
            };
            out.push(Part {
                name: name.into(),
                label: label.clone(),
                kind: match file {
                    "heroes" => PartKind::Hero,
                    "spells" => PartKind::Spell,
                    _ if text("ProductionBuilding") == "Siege Workshop" => PartKind::Siege,
                    _ => PartKind::Troop,
                },
                id,
                space: number("HousingSpace").unwrap_or(0),
            });
        }
    }
    Ok(out)
}

/// Where pictures are, by the names in the game's tables and by the ones it shows.
pub fn icons(assets: &Path) -> Result<HashMap<String, PathBuf>, Error> {
    let texts = texts(assets)?;
    let mut out = HashMap::new();
    let folder = assets.join("hud/icons");
    let icons = exports(&folder)?;
    let tables = [
        "characters",
        "heroes",
        "spells",
        "pets",
        "character_items",
        "resources",
    ];
    for file in tables {
        for row in table(assets, file)? {
            let icon = row.get("IconExportName").and_then(|icon| icons.get(icon));
            let Some(icon) = icon else { continue };
            let label = row.get("TID").and_then(|tid| texts.get(tid));
            for name in [row.get("Name"), label].into_iter().flatten() {
                out.entry(name.clone())
                    .or_insert_with(|| folder.join(&icon.file));
            }
        }
    }
    // They were added later, and nothing depends on them.
    let pictures = playing::PICTURES.map(|(dir, sc)| {
        let folder = assets.join(dir);
        (sc, exports(&folder).unwrap_or_default(), folder)
    });
    for file in ["buildings", "traps"] {
        for (tid, (sc, export)) in playing::looks_of(&table(assets, file)?) {
            let own = pictures.iter().find(|(from, ..)| *from == sc);
            let picture =
                own.and_then(|(_, all, folder)| Some(folder.join(&all.get(&export)?.file)));
            if let (Some(label), Some(picture)) = (texts.get(&tid), picture) {
                out.entry(label.clone()).or_insert(picture);
            }
        }
    }
    Ok(out)
}
