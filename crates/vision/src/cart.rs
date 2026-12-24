//! The loot cart, which comes after someone attacked the village. It stands in the
//! same place in every village, with a sign over it.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};

/// Where the sign's text starts, its line and size, in units, with the village
/// zoomed out. And how far it can be off.
const SIGN: (f64, f64, f64) = (120.0, 201.8, 11.0);
const OFF: f64 = 10.0;
/// How well it has to fit, from -1 to 1.
const FIT: f32 = 0.68;
/// From the sign's start to the cart.
const CART: (f64, f64) = (22.0, 22.0);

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
