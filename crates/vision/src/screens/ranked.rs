//! Ranked battles, beside the usual ones in the battle menu.

use coc_game::Frame;

use crate::scene::{Scene, Text, left};
use crate::text::lettering::Lettering;

/// The button of its card, before and after signing up.
const JOIN: Text<'static> = Text::at("Join Tournament", left(494.6, 479.1), 16.0).in_front();
const JOINED: Text<'static> = Text::at("Signed up!", left(494.4, 463.1), 17.0).in_front();

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ranked {
    /// The next tournament can be joined, by a tap there.
    Open((f64, f64)),
    Joined,
}

/// `None` if it's locked, battles are running, or the menu isn't open.
pub fn state(frame: &Frame, lettering: &Lettering) -> Option<Ranked> {
    let scene = Scene::new(frame, lettering);
    if scene.shows(&JOINED) {
        return Some(Ranked::Joined);
    }
    // While someone explains it the button is gray, and does nothing.
    let found = scene.find(&JOIN)?;
    let (x, y) = found.at;
    let [r, _, b] = frame.pixel(x as usize, (y + 13.0 * scene.unit) as usize);
    (b > r.saturating_add(60)).then_some(Ranked::Open(found.at))
}
