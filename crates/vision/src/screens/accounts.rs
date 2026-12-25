//! The list of accounts to switch between. Names can be in any language and
//! aren't in the game's font, so they aren't read. An account is recognized by
//! the picture of its card.

use coc_game::Frame;

use crate::pixels::resize::shrink;
use crate::scene::{Scene, Text, middle, share};
use crate::text::lettering::{Lettering, UNITS};

/// Everything here is in units, and from the screen's right edge if it goes
/// across: a column where cards have nothing on them, one through the left
/// part of the player's picture, and where a card's picture is cut.
const EMPTY: f64 = 160.0;
const FACE: f64 = 582.0;
const CARD: (f64, f64) = (598.0, 116.0);
/// A card's height.
const HIGH: f64 = 93.3;
/// The part with the names, from the card's top. Below it is the Town Hall's
/// level, which changes.
const NAMES: (f64, f64) = (10.0, 62.0);
/// How much two pictures of the same account may differ, from 0 to 1, and how
/// much more any other one has to.
const SAME: f32 = 0.2;
const CLEAR: f32 = 0.15;

/// The button that opens Supercell ID in the settings, and from there the one to switch.
const OPEN: Text<'static> = Text::at("Open", middle(299.5, 126.2), 14.75).off(40.0, 14.0);
const SWITCH: f64 = -119.0;

/// Where to tap to switch between accounts, in the game's settings.
pub fn switch(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let place = scene.place(scene.find(&OPEN)?.at).plus(SWITCH, 0.0);
    // Two white arrows on blue.
    let is_blue = |[r, g, b]: [u8; 3]| r < 110 && g > 100 && b > 200;
    (share(frame, place, 12.0, is_blue) > 0.4).then(|| place.on(frame))
}

pub struct Card {
    /// Its middle in pixels, to tap it.
    pub at: (f64, f64),
    /// What it looks like, without the league.
    pub picture: Frame,
}

/// The accounts' cards from top to bottom. Empty if the list isn't open.
pub fn read(frame: &Frame) -> Vec<Card> {
    let (w, h) = (frame.width, frame.height);
    let unit = h as f64 / UNITS;
    let from_right = |units: f64| w.checked_sub((units * unit) as usize);
    let (Some(empty), Some(face), Some(left)) =
        (from_right(EMPTY), from_right(FACE), from_right(CARD.0))
    else {
        return Vec::new();
    };
    let right = w - (CARD.1 * unit) as usize;
    let least = |x: usize, y: usize| frame.pixels[(y * w + x) * 3..][..3].iter().min().copied();
    let white = |x, y| least(x, y) > Some(250);
    // Around the cards it's a light gray, down to their shadows.
    let gray = |x, y| (Some(215)..=Some(250)).contains(&least(x, y));
    let mut out = Vec::new();
    let (mut top, mut other) = (None, 0);
    for y in 0..h {
        if white(empty, y) {
            top = top.or(Some(y));
            continue;
        }
        let Some(top) = top.take() else {
            // There's a thin line above the card to sign in.
            other += usize::from(!gray(empty, y));
            if other > h / 50 {
                return Vec::new();
            }
            continue;
        };
        let high = y - top;
        let middle = top + high / 2;
        // The card to sign in has no player's picture.
        if (high as f64 - HIGH * unit).abs() < 3.0 * unit && !white(face, middle) {
            let rows =
                (top..y).flat_map(|y| &frame.pixels[(y * w + left) * 3..(y * w + right) * 3]);
            out.push(Card {
                at: (w as f64 - 313.0 * unit, middle as f64),
                picture: Frame::new(right - left, high, rows.copied().collect()),
            });
        }
    }
    out
}

/// Where a card's name is, in units: from the left, and from the top to the bottom.
const NAME: (f64, f64, f64) = (86.0, 12.4, 35.2);

const ROOM: f64 = 3.0;

/// Only the name on a card, without the room behind it.
pub fn name(card: &Frame) -> Frame {
    let unit = card.height as f64 / HIGH;
    let [left, top, bottom] = [NAME.0, NAME.1, NAME.2].map(|at| (at * unit) as usize);
    let dark = |x: usize| {
        (top..bottom).any(|y| {
            card.pixels[(y * card.width + x) * 3..][..3]
                .iter()
                .any(|p| *p < 160)
        })
    };
    let right = (left..card.width).rev().find(|x| dark(*x));
    // With some room, or the last letter is cut where it's shown smaller.
    let right = (right.unwrap_or(left) + 1 + (ROOM * unit).ceil() as usize).min(card.width);
    let rows = (top..bottom)
        .flat_map(|y| &card.pixels[(y * card.width + left) * 3..(y * card.width + right) * 3]);
    Frame::new(right - left, bottom - top, rows.copied().collect())
}

/// Which of the cards is the one in the picture. `None` if none is, or if it
/// isn't clear which one.
pub fn find(cards: &[Card], picture: &Frame) -> Option<usize> {
    let mut all: Vec<(f32, usize)> = cards
        .iter()
        .enumerate()
        .map(|(i, card)| (differ(&card.picture, picture), i))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (best, at) = *all.first()?;
    let clear = all.get(1).is_none_or(|(next, _)| next - best > CLEAR);
    (best < SAME && clear).then_some(at)
}

/// Whether two pictures are of the same account.
pub fn same(a: &Frame, b: &Frame) -> bool {
    differ(a, b) < SAME
}

/// Whether they're probably of the same account, also if the screens have different sizes.
pub fn similar(a: &Frame, b: &Frame) -> bool {
    // The smaller one has less to compare.
    let (small, large) = if a.width <= b.width { (a, b) } else { (b, a) };
    let size = (small.width, small.height);
    let resized = shrink(large, (large.width, large.height), size);
    same(small, &Frame::new(size.0, size.1, resized))
}

/// How much two pictures differ where either has something on its card: 0 is
/// the same, 1 is nothing in common.
pub fn differ(a: &Frame, b: &Frame) -> f32 {
    if a.width != b.width || a.height.abs_diff(b.height) > 2 {
        return 1.0;
    }
    let unit = a.height as f64 / HIGH;
    let rows = (NAMES.0 * unit) as i32..(NAMES.1 * unit) as i32;
    let ink = |frame: &Frame, x: i32, y: i32| {
        let at = ((y * frame.width as i32 + x) * 3) as usize;
        [0, 1, 2].map(|i| 255.0 - f32::from(frame.pixels[at + i]))
    };
    let shifted = |dx: i32, dy: i32| {
        let (mut off, mut all) = (0.0, 0.0);
        for y in rows.clone() {
            for x in 2..a.width as i32 - 2 {
                let (one, other) = (ink(a, x, y), ink(b, x + dx, y + dy));
                for i in 0..3 {
                    off += (one[i] - other[i]).abs();
                    all += one[i] + other[i];
                }
            }
        }
        off / all.max(1.0)
    };
    let shifts = (-2..=2).flat_map(|dx| (-2..=2).map(move |dy| (dx, dy)));
    shifts.map(|(dx, dy)| shifted(dx, dy)).fold(1.0, f32::min)
}
