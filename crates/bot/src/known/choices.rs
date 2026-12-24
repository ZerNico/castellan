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

/// The names attack scripts get, by their types in `home.d.ts` and `builder.d.ts`.
pub type Names = BTreeMap<&'static str, Vec<String>>;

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
                if row
                    .get("ProductionBuilding")
                    .is_some_and(|from| from == "BB Barracks")
                {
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
    /// Buildings, traps and heroes, for builders.
    pub buildings: Vec<String>,
    /// Troops, spells and sieges, for the laboratory.
    pub army: Vec<String>,
    /// The same two for the Builder Base.
    pub builder_buildings: Vec<String>,
    pub builder_army: Vec<String>,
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
    let mut builder_army = Vec::new();
    for row in table(assets, "characters")? {
        let trained = row
            .get("ProductionBuilding")
            .is_some_and(|from| from == "BB Barracks");
        if let Some(label) = label(&row).filter(|l| trained && !builder_army.contains(l)) {
            builder_army.push(label);
        }
    }
    Ok(Choices {
        units,
        buildings,
        army,
        builder_buildings,
        builder_army,
        equipment: upgrades(assets, List::Equipment)?,
        pets: upgrades(assets, List::Pets)?,
        super_troops: supers(assets)?.into_iter().map(|one| one.name).collect(),
    })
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
