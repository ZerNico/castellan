//! What the bot tells about itself while it plays.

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Doing(Doing),
    Attacked(Attack),
    /// What the village has now.
    Stored(Stored),
    Log(String),
}

/// Where events go.
pub type Report = Box<dyn Fn(Event) + Send>;
