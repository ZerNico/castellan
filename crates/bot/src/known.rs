//! What the bot has to know before it can play: the game's font, tables and
//! unit pictures, and the detector with its list of buildings.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use utoipa::ToSchema;

use coc_assets::{models, tables};
use coc_game::Frame;
use coc_script::Village;
use coc_vision::looks::{Look, Looks};
use coc_vision::obstacles::Ordinary;
use coc_vision::upgrades::List;
use coc_vision::{
    Bubbles, Detector, Fighters, Found, Image, Kind, Lettering, Picture, Resource, Scene, Units,
    cards,
};
use humantouch::Profile;

use crate::chores::Super;
use crate::facts::{self, AllFacts};
use crate::follow::Walk;
use crate::order::{Group, Troop};
use crate::report;

/// How many processor cores the search for units may use. More hardly make it faster.
const CORES: usize = 2;

/// Buildings from this Town Hall on aren't in most bases.
const LATE: u32 = 10;

/// The classes of the two models that find buildings, in the order they were trained with.
const HOME: &str = include_str!("classes/home.json");
const BUILDER: &str = include_str!("classes/builder.json");

/// Where files are.
#[derive(Clone, Debug)]
pub struct Folders {
    /// What the asset exporter made of the game's files.
    pub assets: PathBuf,
    /// The trained models.
    pub models: PathBuf,
    /// A touch profile of the user's own, if there's one, see `humantouch`.
    pub touch: PathBuf,
}

impl Folders {
    /// Everything in one folder.
    pub fn within(data: &Path) -> Self {
        Self {
            assets: data.join("assets"),
            models: data.join("models"),
            touch: data.join("touch.json"),
        }
    }

    pub fn touch_profile(&self) -> Result<Profile, Error> {
        match std::fs::read(&self.touch) {
            Ok(text) => {
                let wrong = |e| format!("{}: {e}", self.touch.display());
                Ok(serde_json::from_slice(&text).map_err(wrong)?)
            }
            Err(_) => Ok(Profile::default()),
        }
    }
}

pub struct Known {
    pub lettering: Lettering,
    /// The font of signs over buildings.
    pub signs: Lettering,
    pub units: Units,
    /// What every unit is for, by its name.
    pub groups: HashMap<String, Group>,
    pub bubbles: Bubbles,
    pub obstacles: Vec<Ordinary>,
    /// What can be upgraded by builders and in the laboratory.
    pub buildings: Vec<String>,
    pub army: Vec<String>,
    pub builder_buildings: Vec<String>,
    pub builder_army: Vec<String>,
    pub equipment: Vec<String>,
    pub pets: Vec<String>,
    /// The Clan Games' challenges by their titles, and in which village battles fulfill them.
    /// `None` if they want something else.
    pub challenges: HashMap<String, Option<report::Village>>,
    pub collectors: Looks,
    pub halls: Looks,
    pub detector: Detector,
    /// The detector's classes.
    pub kinds: Vec<Kind>,
    /// Finds units in a battle.
    pub fighters: Fighters,
    pub supers: Vec<Super>,
    /// How every unit gets around, by its name.
    pub walks: HashMap<String, Walk>,
    /// What troops of the Builder Base do when their card is tapped, by their names.
    pub abilities: HashMap<String, Ability>,
    /// How many tiles each defense shoots.
    pub reach: HashMap<String, f64>,
    /// What scripts get to know about buildings.
    pub facts: AllFacts,
    folders: Folders,
    /// The Builder Base's detector and its classes, while it's visited.
    builder: Option<(Detector, Vec<Kind>)>,
}

type Error = Box<dyn std::error::Error + Send + Sync>;

impl Known {
    /// Loads everything from the data folder, for screens of one height.
    pub fn load(folders: &Folders, height: usize) -> Result<Self, Error> {
        let assets = &folders.assets;
        let font = std::fs::read(assets.join("font/Supercell-Magic.ttf"))?;
        let rows = table(assets, "buildings")?;
        let facts = facts::facts(&rows);
        let shoot = facts.iter().filter(|(_, facts)| facts.range > 0.0);
        let reach = shoot.map(|(name, facts)| (name.clone(), facts.range));
        let reach = reach.collect();
        Ok(Self {
            lettering: Lettering::new(font)?,
            signs: Lettering::new(std::fs::read(assets.join("font/CCBackBeat-Light.ttf"))?)?,
            units: units(assets)?,
            groups: groups(assets)?,
            bubbles: bubbles(assets, height)?,
            obstacles: obstacles(assets)?,
            buildings: upgrades(assets, List::Buildings)?,
            army: upgrades(assets, List::Army)?,
            builder_buildings: upgrades(assets, List::BuilderBuildings)?,
            builder_army: upgrades(assets, List::BuilderArmy)?,
            equipment: upgrades(assets, List::Equipment)?,
            pets: upgrades(assets, List::Pets)?,
            challenges: challenges(assets)?,
            collectors: collectors(assets)?,
            halls: halls(assets)?,
            detector: Detector::open(&models::HOME.file(&folders.models))?,
            kinds: kinds(assets, HOME)?,
            fighters: Fighters::open(&models::UNITS.file(&folders.models), CORES)?,
            walks: walks(assets)?,
            supers: supers(assets)?,
            abilities: abilities(assets)?,
            reach,
            facts,
            folders: folders.clone(),
            builder: None,
        })
    }

    /// A picture to ask for what's written on it.
    pub fn scene<'a>(&'a self, frame: &'a Frame) -> Scene<'a> {
        Scene::new(frame, &self.lettering)
    }

    /// Finds buildings in the Builder Base. It's a model of its own, which is only
    /// loaded when it's needed.
    pub fn find_in_builder_base(
        &mut self,
        frame: &Frame,
        least: f32,
        side: f64,
    ) -> Result<(Vec<Found>, &[Kind]), Error> {
        if self.builder.is_none() {
            let detector = Detector::open(&models::BUILDER.file(&self.folders.models))?;
            self.builder = Some((detector, kinds(&self.folders.assets, BUILDER)?));
        }
        let (detector, kinds) = self.builder.as_mut().ok_or("no model")?;
        Ok((detector.find(frame, least, side)?, kinds))
    }

    /// Frees the memory for that again.
    pub fn leave_builder_base(&mut self) {
        self.builder = None;
    }
}

/// A detector's classes with their sizes.
fn kinds(assets: &Path, classes: &str) -> Result<Vec<Kind>, Error> {
    let names: Vec<String> = serde_json::from_str(classes)?;
    let rows = table(assets, "buildings")?;
    let size = |name: &String| {
        let row = rows.iter().find(|row| row.get("Name") == Some(name))?;
        row.get("Width")?.parse().ok()
    };
    let kind = |name: String| {
        let size = size(&name).ok_or_else(|| format!("no size for {name}"))?;
        Ok(Kind { name, size })
    };
    names.into_iter().map(kind).collect()
}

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
    let first = images(folder, export, 1)?.pop();
    first.ok_or_else(|| format!("{} is empty", export.file).into())
}

/// The first and then every third frame of an animation, `most` of them. Those
/// that only change a part of the picture are left out.
fn images(folder: &Path, export: &Export, most: usize) -> Result<Vec<Image>, Error> {
    let file = std::io::BufReader::new(std::fs::File::open(folder.join(&export.file))?);
    let mut reader = png::Decoder::new(file).read_info()?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("a huge picture")?];
    let frames = reader
        .info()
        .animation_control()
        .map_or(1, |a| a.num_frames);
    let size = reader.info().size();
    let mut out = Vec::new();
    for i in 0..frames as usize {
        let info = reader.next_frame(&mut rgba)?;
        if info.color_type != png::ColorType::Rgba {
            return Err(format!("{} isn't RGBA", export.file).into());
        }
        if i % 3 == 0 && (info.width, info.height) == size {
            out.push(Image {
                width: info.width as usize,
                height: info.height as usize,
                rgba: rgba.clone(),
                origin: (export.origin_x, export.origin_y),
            });
        }
        if out.len() == most {
            break;
        }
    }
    Ok(out)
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
        ("gem", Resource::Gems),
        ("gold2", Resource::BuilderGold),
        ("elixir2", Resource::BuilderElixir),
    ] {
        for (end, full) in [("", false), ("_full", true)] {
            let name = format!("building_resources_{name}{end}");
            let export = exports.get(&name).ok_or_else(|| format!("no {name}"))?;
            pictures.push((resource, full, image(&folder, export)?));
        }
    }
    let name = "building_clock_tower_boost_now";
    let export = exports.get(name).ok_or_else(|| format!("no {name}"))?;
    pictures.push((Resource::ClockTower, false, image(&folder, export)?));
    Ok(Bubbles::new(&pictures, height))
}

/// Every look of an elixir collector: each level, from empty to full.
pub fn collectors(assets: &Path) -> Result<Looks, Error> {
    let states = [
        ("buildings", 0),
        ("states/fill0.3", 30),
        ("states/fill0.65", 65),
        ("states/fill0.99", 100),
    ];
    looks(assets, "Elixir Collector", &states)
}

/// A Town Hall of each level.
pub fn halls(assets: &Path) -> Result<Looks, Error> {
    looks(assets, "Town Hall", &[("buildings", 0)])
}

/// A building's pictures of every level, from folders with how full it is there.
fn looks(assets: &Path, building: &str, folders: &[(&str, u32)]) -> Result<Looks, Error> {
    let rows = table(assets, "buildings")?;
    let first = rows
        .iter()
        .position(|row| row.get("Name").is_some_and(|name| name == building));
    let own = rows[first.ok_or_else(|| format!("no {building}"))?..]
        .iter()
        .enumerate();
    // Only a building's first row has its name.
    let own = own.take_while(|(i, row)| {
        let name = row.get("Name").map_or("", String::as_str);
        *i == 0 || name.is_empty() || name == building
    });
    let own: Vec<_> = own.map(|(_, row)| row).collect();
    let mut looks = Vec::new();
    for (folder, fill) in folders {
        let folder = assets.join(folder);
        let exports = exports(&folder)?;
        for (i, row) in own.iter().enumerate() {
            if let Some(export) = row.get("ExportName").and_then(|name| exports.get(name)) {
                let images = images(&folder, export, 4)?.into_iter();
                looks.extend(images.map(|image| Look {
                    level: i as u32 + 1,
                    fill: *fill,
                    image,
                }));
            }
        }
    }
    Ok(Looks::new(building, looks))
}

/// The units' pictures with their names in the game's tables.
pub fn units(assets: &Path) -> Result<Units, Error> {
    let folder = assets.join("hud/icons");
    let icons = exports(&folder)?;
    let mut taken = HashSet::new();
    let mut pictures = Vec::new();
    for name in ["characters", "spells", "heroes"] {
        for row in table(assets, name)? {
            // Some share a picture, like a Golem and its Golemites. The first
            // one is what's on a card, in each village.
            let icon = row.get("IconExportName").and_then(|v| icons.get(v));
            let (Some(icon), Some(unit)) = (icon, row.get("Name")) else {
                continue;
            };
            if !taken.insert((&icon.name, unit.starts_with("BB "))) {
                continue;
            }
            let kind = match name {
                "spells" => cards::Kind::Spell,
                "heroes" => cards::Kind::Hero,
                _ if icon.name.contains("siege") => cards::Kind::Siege,
                _ => cards::Kind::Troop,
            };
            pictures.push(Picture {
                name: unit.clone(),
                kind,
                image: image(&folder, icon)?,
            });
        }
    }
    Ok(Units::new(&pictures))
}

/// What can be upgraded in the home village, as the game writes it in English.
pub fn upgrades(assets: &Path, list: List) -> Result<Vec<String>, Error> {
    let texts = texts(assets)?;
    let files: &[&str] = match list {
        List::Buildings | List::BuilderBuildings => &["buildings", "traps", "heroes"],
        List::Army | List::BuilderArmy => &["characters", "spells"],
        List::Equipment => &["character_items"],
        List::Pets => &["pets"],
    };
    let mut names = Vec::new();
    for file in files {
        for row in table(assets, file)? {
            let builder = row.get("VillageType").is_some_and(|v| v == "1");
            let own = builder == list.is_builder();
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
            let digs = row.get("IsUnderground");
            let digs = digs.is_some_and(|v| v.eq_ignore_ascii_case("true"));
            walks.entry(name.clone()).or_insert(Walk {
                speed: speed / 100.0,
                digs,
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

/// The super troops that can be activated for dark elixir at any time.
fn supers(assets: &Path) -> Result<Vec<Super>, Error> {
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
