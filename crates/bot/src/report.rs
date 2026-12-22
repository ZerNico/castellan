//! What the bot tells about itself while it plays.

use coc_vision::{Loot, Stored};
use serde::Serialize;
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

/// An attack that's over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attack {
    pub offered: Loot,
    pub gained: Loot,
    /// In percent.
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
