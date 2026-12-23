//! From a frame to facts about it. Nothing in here waits, remembers or does I/O.

pub mod accounts;
pub mod base;
pub mod battle;
pub mod bubbles;
pub mod builder;
pub mod cards;
pub mod cart;
mod cut;
pub mod detector;
pub mod grid;
mod lab;
pub mod lettering;
pub mod line;
pub mod looks;
pub mod motion;
pub mod numbers;
pub mod obstacles;
mod plane;
pub mod recipes;
mod resize;
pub mod shop;
pub mod units;
pub mod upgrades;
pub mod words;
pub mod zone;

pub use base::{Base, Kind};
pub use battle::{Outcome, Stored};
pub use bubbles::{Bubble, Bubbles, Resource};
pub use cards::Card;
pub use detector::{Detector, Found};
pub use grid::Footprint;
pub use lettering::{Lettering, gray};
pub use numbers::{Field, Loot};
pub use units::{Image, Picture, Units};
pub use words::{Seen, Word, Words};
pub use zone::{Ground, Zone};
