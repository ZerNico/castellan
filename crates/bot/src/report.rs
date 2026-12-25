//! What the bot tells about itself while it plays.

use coc_game::Frame;
use coc_vision::{Loot, Stored};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Doing {
    Collecting,
    Upgrading,
    /// Removes obstacles.
    Clearing,
    /// Gives clan mates what they ask for.
    Donating,
    Searching,
    Attacking,
    Switching,
    /// Waits at home.
    Resting,
}

/// A player's two villages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Village {
    Home,
    /// The Builder Base, with gold and elixir of its own.
    Builder,
}

/// An attack that's over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attack {
    pub village: Village,
    /// The Builder Base doesn't tell.
    pub offered: Option<Loot>,
    pub gained: Loot,
    /// In percent, up to 200 in the Builder Base.
    pub damage: u32,
    pub seconds: u32,
}

/// A unit in a battle that a script plays, as far as the bot knows.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Spot {
    /// As in the game's tables.
    pub name: String,
    /// Whether it's the attacker's.
    pub ours: bool,
    /// The ground it stands on, in parts of the screen's width and height.
    pub x: f64,
    pub y: f64,
}

/// Who upgrades something in the home village.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Crew {
    Builders,
    Laboratory,
    PetHouse,
}

/// What a crew does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub crew: Crew,
    pub free: u32,
    pub all: u32,
    /// What's upgraded, and how many seconds it still takes.
    pub running: Vec<(String, u32)>,
    /// What comes next, but is too expensive yet.
    pub saving: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Event {
    Doing(Doing),
    Attacked(Attack),
    /// What the village has now.
    Stored(Stored),
    /// What's upgraded in the home village.
    Works(Vec<Work>),
    /// Where units are while a script plays. Empty once it's done.
    Units(Vec<Spot>),
    /// What the screen shows, small. Every few seconds.
    Screen(Frame),
    /// Something the user should look at, while the bot goes on.
    Trouble(String),
}

/// Where events go.
pub type Report = Box<dyn Fn(Event) + Send>;
