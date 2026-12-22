//! The troop cards at the bottom during an attack: where they are and how many
//! troops each still has.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::numbers::Field;

/// Where a row of pixels crosses the top of every card, below its edge, as a
/// part of the screen's height.
const ROW: f64 = 0.845;
/// Units from a card to the next.
const PITCH: f64 = 86.3;
/// Where the count ends, from the card's left edge, the line it stands on and
/// its size, in units: on a card, on the selected one, which is larger, on one
/// that's growing, and on one that bounces because a troop was just placed.
const COUNTS: [(f64, f64, f64); 4] = [
    (72.3, 545.7, 15.0),
    (74.7, 540.3, 16.35),
    (73.6, 542.8, 15.7),
    (77.4, 540.8, 17.15),
];

/// A card that still has troops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    /// Its left edge in pixels.
    pub left: usize,
    /// How many are left, if it can be read.
    pub count: Option<u32>,
}

impl Card {
    /// Where to tap it: left, top, width and height in pixels.
    pub fn area(&self, height: usize) -> (f64, f64, f64, f64) {
        let h = height as f64;
        (self.left as f64 + 0.02 * h, 0.875 * h, 0.08 * h, 0.08 * h)
    }
}

/// The cards with troops, from left to right. Their tops are blue, those of
/// used up ones gray.
pub fn read(frame: &Frame, lettering: &Lettering) -> Vec<Card> {
    let (w, h) = (frame.width, frame.height);
    let unit = h as f64 / UNITS;
    let top = (h as f64 * ROW) as usize;
    let rows = (h / 200).max(2);
    let blue = |x: usize| {
        let mut sum = [0.0_f32; 3];
        for y in top..top + rows {
            let at = (y * w + x) * 3;
            for (sum, v) in sum.iter_mut().zip(&frame.pixels[at..at + 3]) {
                *sum += f32::from(*v) / rows as f32;
            }
        }
        let [r, g, b] = sum;
        b > 120.0 && b - r > 0.47 * b && b > g && g - r > 0.35 * (b - r)
    };
    let gray = gray(frame);
    let mut out: Vec<Card> = Vec::new();
    let mut start = None;
    for x in 0..=w {
        match (x < w && blue(x), start) {
            (true, None) => start = Some(x),
            (false, Some(left)) => {
                start = None;
                // The count's outline cuts a top in pieces. The first one has
                // the card's edge.
                let same = |card: &Card| ((left - card.left) as f64) < 0.8 * PITCH * unit;
                if (x - left) as f64 > 0.03 * h as f64 && !out.last().is_some_and(same) {
                    let count = COUNTS.iter().find_map(|(end, baseline, size)| {
                        let field = Field {
                            x: left as f64 / unit + end,
                            baseline: *baseline,
                            size: *size,
                            from_right: true,
                        };
                        lettering.number(&gray, field)
                    });
                    out.push(Card { left, count });
                }
            }
            _ => {}
        }
    }
    out
}
