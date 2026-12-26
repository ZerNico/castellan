//! What the bot has to know before it can play: the game's font, tables and
//! unit pictures, and the detector with its list of buildings.

mod choices;
pub mod facts;
mod pictures;
mod stats;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use coc_assets::models;
use coc_game::Frame;
use coc_vision::base::looks::Looks;
use coc_vision::screens::obstacles::Ordinary;
use coc_vision::screens::upgrades::List;
use coc_vision::{Bubbles, Detector, Fighters, Found, Kind, Lettering, Scene, Units};
use humantouch::Profile;

use crate::attack::follow::Walk;
use crate::attack::order::Group;
use crate::chores::Super;
use crate::known::facts::AllFacts;
use crate::report;

pub use choices::*;
pub use pictures::*;
pub use stats::*;

/// How many processor cores the search for units may use. More hardly make it faster.
const CORES: usize = 2;

/// The classes of the two models that find buildings, in the order they were trained with.
pub(crate) const HOME: &str = include_str!("classes/home.json");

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
    /// Those of the buildings that are heroes.
    pub heroes: Vec<String>,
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
    pub sweepers: Looks,
    pub detector: Detector,
    /// The detector's classes.
    pub kinds: Vec<Kind>,
    /// Finds units in a battle.
    pub fighters: Fighters,
    pub supers: Vec<Super>,
    /// How every unit gets around, by its name.
    pub walks: HashMap<String, Walk>,
    /// How many tiles every spell reaches around its middle.
    pub spells: HashMap<String, f64>,
    /// What troops of the Builder Base do when their card is tapped, by their names.
    pub abilities: HashMap<String, Ability>,
    /// How many tiles each defense shoots.
    pub reach: HashMap<String, f64>,
    /// What scripts get to know about buildings.
    pub facts: AllFacts,
    folders: Folders,
    /// The Builder Base's detector and its classes, while it's visited.
    builder: Option<(Detector, Vec<Kind>)>,
    /// What finds units there.
    builder_fighters: Option<Fighters>,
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
            heroes: heroes(assets)?,
            army: upgrades(assets, List::Army)?,
            builder_buildings: upgrades(assets, List::BuilderBuildings)?,
            builder_army: upgrades(assets, List::BuilderArmy)?,
            equipment: upgrades(assets, List::Equipment)?,
            pets: upgrades(assets, List::Pets)?,
            challenges: challenges(assets)?,
            collectors: collectors(assets)?,
            halls: halls(assets)?,
            sweepers: sweepers(assets)?,
            detector: Detector::open(&models::HOME.file(&folders.models))?,
            kinds: kinds(assets, HOME)?,
            fighters: Fighters::open(&models::UNITS.file(&folders.models), CORES)?,
            walks: walks(assets)?,
            spells: spells(assets)?,
            supers: supers(assets)?,
            abilities: abilities(assets)?,
            reach,
            facts,
            folders: folders.clone(),
            builder: None,
            builder_fighters: None,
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

    /// Finds units in battles there, also a model of its own.
    pub fn builder_fighters(&mut self) -> Result<&mut Fighters, Error> {
        if self.builder_fighters.is_none() {
            let model = models::BUILDER_UNITS.file(&self.folders.models);
            self.builder_fighters = Some(Fighters::open(&model, CORES)?);
        }
        Ok(self.builder_fighters.as_mut().ok_or("no model")?)
    }

    /// Frees the memory for that again.
    pub fn leave_builder_base(&mut self) {
        self.builder = None;
        self.builder_fighters = None;
    }
}

/// A detector's classes with their sizes.
pub(crate) fn kinds(assets: &Path, classes: &str) -> Result<Vec<Kind>, Error> {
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
