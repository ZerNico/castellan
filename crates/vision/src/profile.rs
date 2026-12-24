//! The player's profile: whether there are rewards for achievements, and where to claim them.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::upgrades::pixel;

/// The red badge on the village's picture: left, top, right and bottom, in units.
const BADGE: [f64; 4] = [80.0, 27.0, 104.0, 51.0];
/// Everything in the window is from the screen's middle: the first tab, and the buttons, which
/// grow and shrink a bit. Then where their lines can be.
const TAB: (f64, f64, f64) = (-376.0, 58.7, 13.5);
const CLAIM: (f64, [f64; 3]) = (347.5, [11.9, 12.25, 12.6]);
const LINES: (f64, f64) = (100.0, 595.0);
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;

/// Whether the village's picture has a badge, at home.
pub fn has_news(frame: &Frame) -> bool {
    let unit = frame.height as f64 / UNITS;
    let [left, top, right, bottom] = BADGE.map(|v| (v * unit) as usize);
    let red = |[r, g, b]: [u8; 3]| r > 190 && g < 60 && b < 80;
    let all = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
    let count = all.filter(|(x, y)| red(pixel(frame, *x, *y))).count();
    count as f64 > 60.0 * unit * unit
}

/// Where to tap the first tab, if the window is open.
pub fn tab(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let (x, line, size) = TAB;
    let middle = frame.width as f64 / 2.0 + x * unit;
    let start = middle - lettering.width("My Profile") * size * unit / 2.0;
    let shape = lettering.draw("My Profile", start, line * unit, size * unit, unit);
    let (fit, _, v) = shape.best(&gray(frame), (-3, -8), (3, 8));
    (fit > FIT).then(|| (middle, (line - size / 3.0) * unit + v as f64))
}

/// Where to tap to claim rewards, from top to bottom.
pub fn claims(frame: &Frame, lettering: &Lettering) -> Vec<(f64, f64)> {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let (x, sizes) = CLAIM;
    let middle = frame.width as f64 / 2.0 + x * unit;
    let (from, to) = ((LINES.0 * unit) as i64, (LINES.1 * unit) as i64);
    let lines = sizes.iter().flat_map(|size| {
        let start = middle - lettering.width("Claim Reward") * size * unit / 2.0;
        let shape = lettering.draw("Claim Reward", start, 0.0, size * unit, unit);
        shape.places(&gray, (-3, from), (3, to), FIT, |_, _| true)
    });
    let mut lines: Vec<i64> = lines.map(|(_, _, line)| line).collect();
    lines.sort_unstable();
    // Several fit at every button.
    let mut out: Vec<(f64, f64)> = Vec::new();
    for line in lines {
        let y = line as f64 - sizes[0] / 3.0 * unit;
        if out
            .last()
            .is_none_or(|(_, last)| y - last > sizes[0] * unit)
        {
            out.push((middle, y));
        }
    }
    out
}
