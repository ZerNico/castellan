//! What the bot tells about itself while it plays.

use coc_vision::Loot;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Doing {
    Collecting,
    Upgrading,
    Searching,
    Attacking,
    Switching,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Doing(Doing),
    /// An attack is over. The base offered this, not all of it was taken.
    Attacked(Loot),
    Log(String),
}

/// Where events go.
pub type Report = Box<dyn Fn(Event) + Send>;
