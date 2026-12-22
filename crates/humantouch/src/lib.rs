//! Human-like touchscreen gestures.
//!
//! A [`Profile`] holds a few distributions that describe how one person
//! touches a screen: how long taps last, how pressure ramps up and sags, how
//! the contact patch grows with pressure, how long drags take and how their
//! speed rises and falls, how far they bow sideways, how long the person
//! pauses. It is fitted from raw touch recordings ([`getevent`]), and a
//! [`Human`] draws new gestures from it. Nothing recorded is replayed.
//!
//! Drags follow the sigma-lognormal model of human strokes: progress along
//! the path is a lognormal CDF of time, cut off at the lift. A curve that
//! hasn't flattened at the lift gives the fling a real flick has.
//!
//! Positions are in screen pixels in the gestures a [`Human`] makes, and in
//! screen heights inside a profile, so one profile works on any screen.

pub mod features;
mod geom;
pub mod getevent;
mod human;
pub mod math;
mod profile;
mod touch;

pub use geom::{Point, Rect};
pub use human::Human;
pub use profile::{
    Contact, DragProfile, Laplace, LogLinear, LogNormal, Normal, PinchProfile, Profile, Report,
    TapProfile, split_pinches as profile_split,
};
pub use touch::{Frame, FrameKind, Gesture, Sample, Touch};
