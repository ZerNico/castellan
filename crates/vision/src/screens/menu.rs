//! What's below the village once a building is selected: its name and its buttons.

use coc_game::Frame;

use crate::text::lettering::{Lettering, UNITS, gray};

/// The lines of the name and of what buttons say, in units, and how far they can be off.
const NAME: f64 = 434.7;
const BUTTON: f64 = 536.0;
const OFF: (f64, f64) = (3.0, 7.0);
/// The size of names, and those of buttons, where long words are smaller.
const NAMED: f64 = 22.0;
const SIZES: [f64; 6] = [14.1, 13.2, 12.4, 11.6, 10.8, 10.0];
/// From a button's words up to its middle.
const MIDDLE: f64 = 34.0;
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;

/// Whether a building of this name is selected. Most say their level, too.
pub fn is_selected(frame: &Frame, lettering: &Lettering, name: &str) -> bool {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    // The level isn't known, so the name can start anywhere left of the middle.
    let half = lettering.width(name) * NAMED * unit / 2.0;
    let start = frame.width as f64 / 2.0 - half;
    let level = lettering.width(" (Level 88)") * NAMED * unit / 2.0;
    let off = (OFF.0 * unit) as i64;
    let shape = lettering.draw(name, start, NAME * unit, NAMED * unit, unit);
    shape
        .best(&gray, (-(level as i64) - off, -off), (off, off))
        .0
        > FIT
}

/// Where to tap a button of the building that's selected, by what it says.
pub fn button(frame: &Frame, lettering: &Lettering, text: &str) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    let off = (OFF.1 * unit) as i64;
    let fits = SIZES.iter().map(|size| {
        let wide = lettering.width(text) * size * unit;
        let shape = lettering.draw(text, 0.0, BUTTON * unit, size * unit, unit);
        let (fit, u, _) = shape.best(&gray, (0, -off), ((frame.width as f64 - wide) as i64, off));
        (fit, u as f64 + wide / 2.0)
    });
    let (fit, x) = fits.max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > FIT).then_some((x, (BUTTON - MIDDLE) * unit))
}
