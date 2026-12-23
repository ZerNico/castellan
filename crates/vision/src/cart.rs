//! The loot cart, which comes after someone attacked the village. It stands in the
//! same place in every village, with a sign over it.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::upgrades::width;

/// Where the sign's text starts, its line and size, in units, with the village
/// zoomed out. And how far it can be off.
const SIGN: (f64, f64, f64) = (120.0, 201.8, 11.0);
const OFF: f64 = 10.0;
/// How well it has to fit, from -1 to 1.
const FIT: f32 = 0.68;
/// From the sign's start to the cart.
const CART: (f64, f64) = (22.0, 22.0);
/// Below the village once it's selected, in units: the lines and sizes of its name
/// and of "Collect", the middle of that button, and how far it can be to a side.
const NAME: (f64, f64) = (434.7, 22.0);
const COLLECT: (f64, f64) = (535.1, 14.1);
const BUTTON: f64 = 500.0;
const ASIDE: f64 = 130.0;
/// How well those fit.
const CLEAR: f32 = 0.75;

/// Where to tap the cart. `signs` is the font of signs over buildings.
pub fn cart(frame: &Frame, signs: &Lettering) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let (x, line, size) = SIGN;
    let text = signs.draw("Collect", x * unit, line * unit, size * unit, unit);
    let off = (OFF * unit) as i64;
    let (fit, u, v) = text.best(&gray(frame), (-off, -off), (off, off));
    let at = |start: f64, by: f64, moved: i64| (start + by) * unit + moved as f64;
    (fit > FIT).then(|| (at(x, CART.0, u), at(line, CART.1, v)))
}

/// Where to tap to collect from the cart, once it's selected.
pub fn collect(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let middle = frame.width as f64 / 2.0;
    let gray = gray(frame);
    let find = |text: &str, (line, size): (f64, f64), aside: f64| {
        let x = middle - width(lettering, text) * size * unit / 2.0;
        let shape = lettering.draw(text, x, line * unit, size * unit, unit);
        let aside = (aside * unit) as i64;
        let (fit, u, _) = shape.best(&gray, (-aside, -3), (aside, 3));
        (fit > CLEAR).then_some(u as f64)
    };
    find("Loot Cart", NAME, 3.0)?;
    let u = find("Collect", COLLECT, ASIDE)?;
    Some((middle + u, BUTTON * unit))
}
