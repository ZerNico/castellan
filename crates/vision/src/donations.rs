//! What clan mates ask for in the chat, and the window to give it to them. Both are at the
//! screen's left, whatever its width.

use coc_game::Frame;

use crate::cards::Kind;
use crate::lettering::{Lettering, UNITS, gray};
use crate::patches::filled;
use crate::units::Units;

/// Texts by their middle from the left, their line if it's always the same, and their size.
const DONATE: (&str, f64, f64) = ("Donate", 339.7, 12.0);
const TITLE: (&str, f64, f64, f64) = ("Donation Resource", 595.5, 84.4, 17.75);
/// Above the units someone asks for, in the font of signs, and how far above Donate.
const REQUESTED: (&str, f64, f64) = ("Requested:", 78.4, 14.25);
const ABOVE: (f64, f64) = (160.0, 90.0);
/// Between which lines the chat is.
const CHAT: (f64, f64) = (60.0, 575.0);
/// How well a text has to fit, and how far it can be off to a side.
const FIT: f32 = 0.78;
const OFF: i64 = 4;

/// Where the window's cards are, from the left and from the top.
const CARDS: (f64, f64) = (455.0, 130.0);
const BOTTOM: f64 = 510.0;
/// How wide a card is inside its rim at least, and at most.
const WIDTH: (f64, f64) = (56.0, 72.0);
/// The foot of a card has its price. How far it goes up, and its color for each kind. If it
/// costs gems it's green, and gray if it can't be given.
const FOOT: f64 = 17.0;
const TROOP: [u8; 3] = [64, 121, 184];
const SPELL: [u8; 3] = [111, 71, 193];
/// How much every part of a color can be off.
const SHADE: u8 = 12;
/// How much of the foot is the price's white. It's red if there isn't enough.
const WHITE: f64 = 0.05;
/// From the foot's end up to the middle of the unit's picture, and its size compared to the
/// one on a card in a battle.
const PICTURE: (f64, f64) = (64.0, 0.94);

/// Someone who asks for something, and can get it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    /// The middle of Donate, in pixels.
    pub at: (f64, f64),
    /// Whether it says what they want. Otherwise anything is fine.
    pub particular: bool,
}

/// A unit that can be given for elixir or dark elixir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gift<'a> {
    /// Its middle, in pixels.
    pub at: (f64, f64),
    /// `None` if it has no known picture.
    pub name: Option<&'a str>,
}

/// The requests in view, the newest first. `signs` is the font of signs.
pub fn requests(frame: &Frame, lettering: &Lettering, signs: &Lettering) -> Vec<Request> {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let (text, middle, size) = DONATE;
    let x = middle * unit;
    let left = x - lettering.width(text) * size * unit / 2.0;
    let donate = lettering.draw(text, left, 0.0, size * unit, unit);
    let (from, to) = ((CHAT.0 * unit) as i64, (CHAT.1 * unit) as i64);
    let mut places = donate.places(&gray, (-OFF, from), (OFF, to), FIT, |_, _| true);
    places.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut lines: Vec<i64> = Vec::new();
    for (_, _, line) in places {
        if lines
            .iter()
            .all(|other| line.abs_diff(*other) as f64 > size * unit)
        {
            lines.push(line);
        }
    }
    lines.sort_by(|a, b| b.cmp(a));

    let (text, middle, wanted) = REQUESTED;
    let left = middle * unit - signs.width(text) * wanted * unit / 2.0;
    let requested = signs.draw(text, left, 0.0, wanted * unit, unit);
    let request = |line: i64| {
        let up = |by: f64| line - (by * unit) as i64;
        let (fit, ..) = requested.best(&gray, (-OFF, up(ABOVE.0)), (OFF, up(ABOVE.1)));
        Request {
            at: (x, line as f64 - 0.36 * size * unit),
            particular: fit > FIT,
        }
    };
    lines.into_iter().map(request).collect()
}

/// Whether the window is open, and nothing is over it.
pub fn is_open(frame: &Frame, lettering: &Lettering) -> bool {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let (text, middle, line, size) = TITLE;
    let left = (middle - lettering.width(text) * size / 2.0) * unit;
    let shape = lettering.draw(text, left, line * unit, size * unit, unit);
    let (fit, u, v) = shape.best(&gray, (-OFF, -OFF), (OFF, OFF));
    fit > FIT && shape.brightness(&gray, u, v) > 170.0
}

/// What can be given and paid for without gems, row by row.
pub fn gifts<'a>(frame: &Frame, units: &'a Units) -> Vec<Gift<'a>> {
    let unit = frame.height as f64 / UNITS;
    let mut out = Vec::new();
    for (color, spell) in [(TROOP, false), (SPELL, true)] {
        for (x, end) in feet(frame, color) {
            if !is_white_enough(frame, (x, end)) {
                continue;
            }
            let (up, scale) = PICTURE;
            let at = (x, end - up * unit);
            let name = units.at(frame, at, scale, |kind| match kind {
                Kind::Spell => spell,
                Kind::Troop | Kind::Siege => !spell,
                Kind::Hero => false,
            });
            out.push(Gift { at, name });
        }
    }
    out
}

/// Where the feet of a color end: their middles, and the last line of each.
fn feet(frame: &Frame, color: [u8; 3]) -> Vec<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let is = |x: usize, y: usize| {
        let pixel = frame.pixel(x, y);
        pixel.iter().zip(color).all(|(a, b)| a.abs_diff(b) < SHADE)
    };
    let mut out: Vec<(f64, f64)> = Vec::new();
    // From below, so a foot's last line comes first. The price covers some of the others.
    for y in ((CARDS.1 * unit) as usize..(BOTTOM * unit) as usize).rev() {
        let mut x = (CARDS.0 * unit) as usize;
        while x < frame.width {
            let start = x;
            while x < frame.width && is(x, y) {
                x += 1;
            }
            let wide = (x - start) as f64 / unit;
            let middle = (start + x) as f64 / 2.0;
            let same = |(other, end): &(f64, f64)| {
                (middle - other).abs() < WIDTH.0 * unit / 2.0 && end - (y as f64) < FOOT * unit
            };
            if (WIDTH.0..WIDTH.1).contains(&wide) && !out.iter().any(same) {
                out.push((middle, y as f64));
            }
            x += 1;
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    out
}

/// Whether the price in a foot is white.
fn is_white_enough(frame: &Frame, (x, end): (f64, f64)) -> bool {
    let unit = frame.height as f64 / UNITS;
    let white = |[r, g, b]: [u8; 3]| r > 230 && g > 230 && b > 230;
    let half = FOOT / 2.0 * unit;
    filled(frame, (x, end - half), half, white) > WHITE
}
