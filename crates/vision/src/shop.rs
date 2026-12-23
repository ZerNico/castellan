//! What the shop gives away for free.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::upgrades::width;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.8;
/// "Free!" on the shop's button at home, in units: its middle from the right, its
/// line and size.
const BUTTON: (f64, f64, f64) = (60.2, 350.2, 15.0);
/// Where a card's price is: the lines it can stand on, and its sizes.
const PRICE: (f64, f64) = (550.0, 604.0);
const SIZES: [f64; 2] = [21.0, 22.0];
/// From the price up to the card's picture.
const PICTURE: f64 = 130.0;

/// Where to tap to open the shop, if its button says that something is free.
pub fn gift(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let (right, line, size) = BUTTON;
    let middle = frame.width as f64 - right * unit;
    let x = middle - width(lettering, "Free!") * size * unit / 2.0;
    let shape = lettering.draw("Free!", x, line * unit, size * unit, unit);
    let (fit, _, _) = shape.best(&gray(frame), (-3, -3), (3, 3));
    (fit > FIT).then_some((middle, (line - 28.0) * unit))
}

/// Where to tap to take something in the open shop. Only what says "FREE" where
/// everything else has its price.
pub fn free(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    let found = SIZES.map(|size| {
        let wide = width(lettering, "FREE") * size * unit;
        let shape = lettering.draw("FREE", 0.0, 0.0, size * unit, unit);
        let (top, bottom) = ((PRICE.0 * unit) as i64, (PRICE.1 * unit) as i64);
        let right = (frame.width as f64 - wide) as i64;
        let (fit, u, v) = shape.best(&gray, (0, top), (right, bottom));
        (fit, u as f64 + wide / 2.0, v as f64 - PICTURE * unit)
    });
    let best = found.into_iter().max_by(|a, b| a.0.total_cmp(&b.0));
    best.filter(|best| best.0 > FIT).map(|(_, x, y)| (x, y))
}
