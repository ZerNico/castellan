//! Walls that are selected while the list of upgrades is open: their level, how many there
//! are, and the buttons that select more.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::plane::Plane;

/// The name of what's selected: its middle from the screen's, its line and size, in units.
const NAME: (f64, f64, f64) = (-153.8, 377.8, 22.0);
/// The highest level that's tried, and the most walls.
const LEVELS: u32 = 30;
const MOST: u32 = 110;
/// Where the buttons are: left, right (from the screen's right), top and bottom.
const BUTTONS: [f64; 4] = [10.0, 340.0, 400.0, 632.0];
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;

/// A button that selects more walls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    /// Lets one choose several, starting with the one that's selected.
    Several,
    One,
    Ten,
}

/// The level of the wall that's selected.
pub fn level(frame: &Frame, lettering: &Lettering) -> Option<u32> {
    named(frame, lettering, LEVELS, |level| {
        format!("Wall (Level {level})")
    })
}

/// How many are selected, once one can choose several. They all have the same level.
pub fn count(frame: &Frame, lettering: &Lettering, level: u32) -> Option<u32> {
    named(frame, lettering, MOST, |count| {
        format!("Wall (Level {level})x {count}")
    })
}

/// Which number up to `most` the name of what's selected has.
fn named(
    frame: &Frame,
    lettering: &Lettering,
    most: u32,
    text: impl Fn(u32) -> String,
) -> Option<u32> {
    let gray = gray(frame);
    let fits = (1..=most).map(|number| (fit(&gray, lettering, &text(number)), number));
    let (fit, number) = fits.max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > FIT).then_some(number)
}

fn fit(gray: &Plane, lettering: &Lettering, text: &str) -> f32 {
    let unit = gray.height as f64 / UNITS;
    let (x, line, size) = NAME;
    let x = gray.width as f64 / 2.0 + (x - lettering.width(text) * size / 2.0) * unit;
    let shape = lettering.draw(text, x, line * unit, size * unit, unit);
    shape.best(gray, (-2, -2), (2, 2)).0
}

/// Where to tap to select more.
pub fn more(frame: &Frame, lettering: &Lettering, more: More) -> Option<(f64, f64)> {
    let gray = gray(frame);
    let find = |text, size, not| button(&gray, lettering, text, size, not);
    let ten = || find("+10", 18.25, None);
    match more {
        More::Several => find("More", 12.75, None),
        More::Ten => ten(),
        // It's also in the other one.
        More::One => find("+1", 18.25, ten()),
    }
}

/// Where a button is that says this, but not close to another one.
fn button(
    gray: &Plane,
    lettering: &Lettering,
    text: &str,
    size: f64,
    not: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    let unit = gray.height as f64 / UNITS;
    let size = size * unit;
    let shape = lettering.draw(text, 0.0, 0.0, size, unit);
    let half = lettering.width(text) * size / 2.0;
    let [left, right, top, bottom] = BUTTONS.map(|v| v * unit);
    let to = (gray.width as f64 - right - 2.0 * half) as i64;
    let middle = |u: i64, v: i64| (u as f64 + half, v as f64 - size / 2.0);
    let apart = |u, v| {
        let (x, y) = middle(u, v);
        not.is_none_or(|(a, b)| (x - a).abs().max((y - b).abs()) > 2.0 * size)
    };
    let places = shape.places(
        gray,
        (left as i64, top as i64),
        (to, bottom as i64),
        FIT,
        apart,
    );
    let best = places.into_iter().max_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|(_, u, v)| middle(u, v))
}
