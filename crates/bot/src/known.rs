//! What the bot has to know before it can play: the game's font, tables and
//! unit pictures, and the detector with its list of buildings.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use utoipa::ToSchema;

use coc_assets::tables;
use coc_vision::upgrades::List;
use coc_vision::{Bubbles, Detector, Image, Kind, Lettering, Picture, Resource, Units, cards};

use crate::order::{Group, Troop};

pub struct Known {
    pub lettering: Lettering,
    pub units: Units,
    /// What every unit is for, by its name.
    pub groups: HashMap<String, Group>,
    pub bubbles: Bubbles,
    /// What can be upgraded by builders and in the laboratory.
    pub buildings: Vec<String>,
    pub army: Vec<String>,
    pub detector: Detector,
    /// The detector's classes.
    pub kinds: Vec<Kind>,
    /// How many tiles each defense shoots.
    pub reach: HashMap<String, f64>,
}

type Error = Box<dyn std::error::Error + Send + Sync>;

impl Known {
    /// Loads everything from the data folder, for screens of one height.
    pub fn load(data: &Path, height: usize) -> Result<Self, Error> {
        let assets = data.join("assets");
        let detector = data.join("models/detector.onnx");
        let classes = data.join("dataset/attack_coco/classes.json");
        let font = std::fs::read(assets.join("font/Supercell-Magic.ttf"))?;
        let rows = table(&assets, "buildings")?;
        let mut sizes: HashMap<&str, i32> = HashMap::new();
        let mut reach = HashMap::new();
        for row in &rows {
            let Some(name) = row.get("Name") else {
                continue;
            };
            let number = |key| row.get(key).and_then(|v| v.parse::<i32>().ok());
            if let Some(size) = number("Width") {
                sizes.entry(name).or_insert(size);
            }
            if let Some(range) = number("AttackRange") {
                reach
                    .entry(name.clone())
                    .or_insert(f64::from(range) / 100.0);
            }
        }
        let names: Vec<String> = serde_json::from_slice(&std::fs::read(classes)?)?;
        let kind = |name: String| {
            let size = sizes.get(name.as_str()).copied();
            let size = size.ok_or_else(|| format!("no size for {name}"))?;
            Ok::<_, Error>(Kind { name, size })
        };
        Ok(Self {
            lettering: Lettering::new(font)?,
            units: units(&assets)?,
            groups: groups(&assets)?,
            bubbles: bubbles(&assets, height)?,
            buildings: upgrades(&assets, List::Buildings)?,
            army: upgrades(&assets, List::Army)?,
            detector: Detector::open(&detector)?,
            kinds: names.into_iter().map(kind).collect::<Result<_, _>>()?,
            reach,
        })
    }
}

fn table(assets: &Path, name: &str) -> Result<Vec<HashMap<String, String>>, Error> {
    let table = std::fs::read(assets.join(format!("tables/logic/{name}.csv")))?;
    Ok(tables::rows(&table).map_err(|e| e.to_string())?)
}

#[derive(serde::Deserialize)]
struct Manifest {
    exports: Vec<Export>,
}

#[derive(serde::Deserialize)]
struct Export {
    name: String,
    file: String,
    #[serde(default)]
    origin_x: f64,
    #[serde(default)]
    origin_y: f64,
}

/// What's in a folder of exported pictures, by name.
fn exports(folder: &Path) -> Result<HashMap<String, Export>, Error> {
    let manifest = std::fs::read(folder.join("manifest.json"))?;
    let exports = serde_json::from_slice::<Manifest>(&manifest)?.exports;
    let named = exports
        .into_iter()
        .map(|export| (export.name.clone(), export));
    Ok(named.collect())
}

fn image(folder: &Path, export: &Export) -> Result<Image, Error> {
    let file = std::io::BufReader::new(std::fs::File::open(folder.join(&export.file))?);
    let mut reader = png::Decoder::new(file).read_info()?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("a huge picture")?];
    let info = reader.next_frame(&mut rgba)?;
    if info.color_type != png::ColorType::Rgba {
        return Err(format!("{} isn't RGBA", export.file).into());
    }
    Ok(Image {
        width: info.width as usize,
        height: info.height as usize,
        rgba,
        origin: (export.origin_x, export.origin_y),
    })
}

/// The bubbles over buildings with something to collect.
pub fn bubbles(assets: &Path, height: usize) -> Result<Bubbles, Error> {
    let folder = assets.join("overlays");
    let exports = exports(&folder)?;
    let mut pictures = Vec::new();
    for (name, resource) in [
        ("gold", Resource::Gold),
        ("elixir", Resource::Elixir),
        ("dark_elixir", Resource::DarkElixir),
    ] {
        for (end, full) in [("", false), ("_full", true)] {
            let name = format!("building_resources_{name}{end}");
            let export = exports.get(&name).ok_or_else(|| format!("no {name}"))?;
            pictures.push((resource, full, image(&folder, export)?));
        }
    }
    Ok(Bubbles::new(&pictures, height))
}

/// The units' pictures with their names in the game's tables.
pub fn units(assets: &Path) -> Result<Units, Error> {
    let folder = assets.join("hud/icons");
    let mut icons = exports(&folder)?;
    let mut pictures = Vec::new();
    for name in ["characters", "spells", "heroes"] {
        for row in table(assets, name)? {
            // Some share a picture, like a Golem and its Golemites. The first
            // one is what's on a card.
            let icon = row.get("IconExportName").and_then(|v| icons.remove(v));
            let (Some(icon), Some(unit)) = (icon, row.get("Name")) else {
                continue;
            };
            let kind = match name {
                "spells" => cards::Kind::Spell,
                "heroes" => cards::Kind::Hero,
                _ if icon.name.contains("siege") => cards::Kind::Siege,
                _ => cards::Kind::Troop,
            };
            pictures.push(Picture {
                name: unit.clone(),
                kind,
                image: image(&folder, &icon)?,
            });
        }
    }
    Ok(Units::new(&pictures))
}

/// What can be upgraded in the home village, as the game writes it in English.
pub fn upgrades(assets: &Path, list: List) -> Result<Vec<String>, Error> {
    let texts = texts(assets)?;
    let files: &[&str] = match list {
        List::Buildings => &["buildings", "traps", "heroes"],
        List::Army => &["characters", "spells"],
    };
    let mut names = Vec::new();
    for file in files {
        for row in table(assets, file)? {
            let home = row
                .get("VillageType")
                .is_none_or(|v| v.is_empty() || v == "0");
            let name = row.get("TID").and_then(|tid| texts.get(tid));
            if let Some(name) = name.filter(|name| home && !names.contains(*name)) {
                names.push(name.clone());
            }
        }
    }
    Ok(names)
}

/// A unit the player can train, for choosing it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Unit {
    /// Its name in the game's tables, which configs use.
    pub name: String,
    /// How the game writes it.
    pub label: String,
    pub group: Group,
}

/// What a config can name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Choices {
    pub units: Vec<Unit>,
    /// Buildings, traps and heroes, for builders.
    pub buildings: Vec<String>,
    /// Troops, spells and sieges, for the laboratory.
    pub army: Vec<String>,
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
        if let Some(group) = groups.get(name).filter(|_| real && home(&row) && !known) {
            // Super troops follow their normal ones.
            if !is(&row, "EnabledBySuperLicence") {
                army.push(label.clone());
            }
            units.push(Unit {
                name: name.clone(),
                label,
                group: *group,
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
                group: Group::Heroes,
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
    Ok(Choices {
        units,
        buildings,
        army,
    })
}

fn texts(assets: &Path) -> Result<HashMap<String, String>, Error> {
    let texts = std::fs::read(assets.join("tables/localization/texts.csv"))?;
    let texts = tables::rows(&texts).map_err(|e| e.to_string())?;
    let text =
        |row: &HashMap<String, String>| Some((row.get("TID")?.clone(), row.get("EN")?.clone()));
    Ok(texts.iter().filter_map(text).collect())
}

/// Where units' icons are, by their names in the game's tables.
pub fn icons(assets: &Path) -> Result<HashMap<String, PathBuf>, Error> {
    let folder = assets.join("hud/icons");
    let exports = exports(&folder)?;
    let mut out = HashMap::new();
    for file in ["characters", "heroes"] {
        for row in table(assets, file)? {
            let icon = row.get("IconExportName").and_then(|icon| exports.get(icon));
            if let (Some(name), Some(icon)) = (row.get("Name"), icon) {
                out.entry(name.clone())
                    .or_insert_with(|| folder.join(&icon.file));
            }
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
                Group::Heroes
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
