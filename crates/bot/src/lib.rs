//! Camera tracking and navigation for a village builder bot, plus a simulator
//! that stands in for the game so all of it can be tested offline.
//!
//! The bot works on normalized frames (at most 720 rows), keeps a camera
//! (zoom + offset) that maps village tiles to screen pixels, and plans taps,
//! drags and pinches from it. The simulator renders the village through a true
//! camera, applies the bot's gestures with the game's limits and fling, and
//! reports what each tap hit.

pub mod army;
pub mod bar;
pub mod bot;
pub mod builder;
pub mod camera;
pub mod chores;
pub mod config;
pub mod end;
pub mod farm;
pub mod frame;
pub mod geom;
pub mod gesture;
pub mod home;
pub mod known;
pub mod landing;
pub mod layout;
pub mod order;
pub mod plan;
pub mod player;
pub mod recovery;
pub mod report;
pub mod rng;
pub mod run;
pub mod screen;
pub mod sim;
pub mod support;
pub mod switch;
pub mod track;
pub mod view;
pub mod village;
pub mod vision;
