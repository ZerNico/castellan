//! Simulates attacks on a Clash of Clans home village.
//!
//! [`Battle::run`] plays a whole plan. To react during the battle, make a
//! [`Battle`], call [`Battle::act`] and [`Battle::step`] and look at
//! [`Battle::state`]. All numbers come from the game's tables ([`GameData`]),
//! the rules are in `docs/battle.md`. [`BuilderBattle`] does the same for the
//! Builder Base.

mod battle;
mod builder;
mod data;
mod map;
mod replay;
mod stats;
pub mod tuning;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use battle::{Battle, BuildingState, State, UnitState};
pub use builder::{
    BUILDER, BuilderArmy, BuilderBase, BuilderBattle, BuilderOutcome, Camp, Card, CardState, Move,
    TimedMove,
};
pub use data::GameData;
pub use replay::Replay;

#[derive(Clone, Debug, PartialEq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// A village. Tiles go from 0 to 43, a building's tile is its corner with the
/// lowest `x` and `y`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Base {
    /// Buildings, walls and traps, named like in the game's tables.
    pub buildings: Vec<Placed>,
    /// Troops in the defending Clan Castle.
    #[serde(default)]
    pub castle: Vec<Squad>,
    #[serde(default)]
    pub heroes: Vec<Guard>,
    /// What the attacker can win, as the screen shows it.
    #[serde(default)]
    pub loot: Loot,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    #[serde(rename = "type")]
    pub name: String,
    /// Unknown levels count as the highest the Town Hall allows.
    #[serde(default)]
    pub level: Option<u32>,
    pub x: i32,
    pub y: i32,
    /// The second attack mode: X-Bow air and ground, Inferno Tower multi, geared
    /// up defenses. For Skeleton Traps air.
    #[serde(default)]
    pub alt: bool,
    /// Where an Air Sweeper looks, in degrees from the x axis towards y.
    #[serde(default)]
    pub facing: f32,
    /// Out of ammunition, like X-Bows, Inferno Towers and Eagle Artilleries of
    /// players who don't play anymore. It never shoots.
    #[serde(default)]
    pub empty: bool,
    /// What a Spell Tower casts, by its name in the weapons table.
    #[serde(default)]
    pub mode: Option<String>,
    /// Lightning jumps to the lowest of equally near buildings, 0 to 1. On
    /// goblin maps they're in the order of the game's table. A player's order
    /// never shows before the attack, so it's drawn by chance if it's missing.
    #[serde(default)]
    pub order: Option<f32>,
    /// Loot in this building, if known. Otherwise the base's is shared out.
    #[serde(default)]
    pub loot: Option<Loot>,
}

/// A defending hero and where it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guard {
    pub name: String,
    pub level: u32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Squad {
    pub name: String,
    pub level: u32,
    #[serde(default = "one")]
    pub count: u32,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
#[schema(as = ReplayLoot)]
pub struct Loot {
    pub gold: f32,
    pub elixir: f32,
    pub dark: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Army {
    /// The attacker's Town Hall. Heroes are weaker below level 6, and loot
    /// depends on the difference to the base's.
    pub town_hall: Option<u32>,
    pub troops: Vec<Squad>,
    pub spells: Vec<Squad>,
    pub heroes: Vec<Hero>,
    pub siege: Vec<Squad>,
    /// Clan Castle troops. They ride in the siege machine, or come out with the
    /// deploy action "Clan Castle".
    pub castle: Vec<Squad>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hero {
    pub name: String,
    pub level: u32,
    /// Nothing means the hero's default equipment at level 1.
    #[serde(default)]
    pub items: Option<Vec<Squad>>,
    #[serde(default)]
    pub pet: Option<Squad>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Action {
    /// Troops, heroes, siege machines or "Clan Castle".
    Deploy {
        unit: String,
        x: f32,
        y: f32,
        #[serde(default = "one")]
        count: u32,
    },
    Spell {
        spell: String,
        x: f32,
        y: f32,
    },
    /// A hero's ability, or a siege machine's self destruction.
    Ability {
        unit: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timed {
    /// Milliseconds since the battle began.
    pub at: i32,
    #[serde(flatten)]
    pub action: Action,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Plan(pub Vec<Timed>);

/// How a battle ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Outcome {
    pub percent: u32,
    pub stars: u32,
    pub loot: Loot,
    /// Milliseconds.
    pub time: i32,
    /// Living and not deployed units at the end.
    pub survivors: Vec<Squad>,
    pub lost: Vec<Squad>,
    /// Everything that was simplified, guessed or skipped.
    pub warnings: Vec<String>,
}

/// What an attacker can take from stored resources: the share and cap for the
/// defender's Town Hall, collectors at their own share, all of it changed by
/// the difference in Town Hall levels. Clan Castle treasury isn't included.
pub fn stealable(
    data: &GameData,
    stored: Loot,
    collectors: Loot,
    defender: u32,
    attacker: u32,
) -> Result<Loot, Error> {
    data.stealable(stored, collectors, defender, attacker)
}
