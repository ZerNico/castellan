//! Ranked battles, beside the usual ones in the battle menu.

use coc_game::Frame;

use crate::scene::{Scene, Text, left};
use crate::text::lettering::Lettering;

/// The button of its card: before and after signing up, and while there are attacks left.
const JOIN: Text<'static> = Text::at("Join Tournament", left(494.6, 479.1), 16.0).in_front();
const JOINED: Text<'static> = Text::at("Signed up!", left(494.4, 463.1), 17.0).in_front();
const FIND: Text<'static> = Text::at("Find a Match", left(494.6, 469.3), 16.75).in_front();
/// How far below the text the button's own color is.
const BUTTON: f64 = 13.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ranked {
    /// The next tournament can be joined, by a tap there.
    Open((f64, f64)),
    Joined,
    /// There are attacks left, and a tap there finds someone.
    Ready((f64, f64)),
}

/// `None` if it's locked, all attacks are used up, or the menu isn't open.
pub fn state(frame: &Frame, lettering: &Lettering) -> Option<Ranked> {
    let scene = Scene::new(frame, lettering);
    if scene.shows(&JOINED) {
        return Some(Ranked::Joined);
    }
    // A gray button does nothing, like while someone explains it.
    let color = |(x, y): (f64, f64)| frame.pixel(x as usize, (y + BUTTON * scene.unit) as usize);
    if let Some(found) = scene.find(&JOIN) {
        let [r, _, b] = color(found.at);
        return (b > r.saturating_add(60)).then_some(Ranked::Open(found.at));
    }
    let found = scene.find(&FIND)?;
    let [r, _, b] = color(found.at);
    (r > b.saturating_add(60)).then_some(Ranked::Ready(found.at))
}
