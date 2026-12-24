//! From a frame to facts about it. Nothing in here waits, remembers or does I/O.
//!
//! `screens` has everything the game shows, made of the texts and colors in `scene`. `base`
//! reads a village that can be attacked, `models` finds buildings and units.

pub mod base;
pub mod models;
pub mod pixels;
pub mod scene;
pub mod screens;
pub mod text;

pub use base::grid::Footprint;
pub use base::zone::{Ground, Zone};
pub use base::{Base, Kind};
pub use models::detector::{Detector, Found};
pub use models::fighters::Fighters;
pub use scene::Scene;
pub use screens::battle::{Loot, Outcome, Stored};
pub use screens::bubbles::{Bubble, Bubbles, Resource};
pub use screens::cards::Card;
pub use screens::units::{Image, Picture, Units};
pub use text::lettering::{Lettering, gray};
pub use text::numbers::Field;
pub use text::words::{Seen, Word, Words};
