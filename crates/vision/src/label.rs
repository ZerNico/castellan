//! Texts that are always in the same place, like a window's title and what its buttons say.

use crate::lettering::{Lettering, UNITS};
use crate::plane::Plane;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;
/// How far it can be off, in units.
const OFF: f64 = 3.0;
/// Letters darker than this are behind another window.
const LIT: f32 = 170.0;

/// A text where it always is, in units.
pub struct Label {
    text: &'static str,
    /// From the screen's middle to the text's.
    middle: f64,
    line: f64,
    size: f64,
    /// How far it can be to a side, if what's next to it changes.
    aside: f64,
    /// The same up and down.
    off: f64,
}

impl Label {
    pub const fn at(text: &'static str, middle: f64, line: f64, size: f64) -> Self {
        Self {
            text,
            middle,
            line,
            size,
            aside: 0.0,
            off: OFF,
        }
    }

    pub const fn aside(self, aside: f64) -> Self {
        Self { aside, ..self }
    }

    pub const fn off(self, off: f64) -> Self {
        Self { off, ..self }
    }

    /// Where its middle is, in pixels.
    pub fn find(&self, gray: &Plane, lettering: &Lettering) -> Option<(f64, f64)> {
        let unit = gray.height as f64 / UNITS;
        let middle = gray.width as f64 / 2.0 + self.middle * unit;
        let x = middle - lettering.width(self.text) * self.size * unit / 2.0;
        let y = self.line * unit;
        let shape = lettering.draw(self.text, x, y, self.size * unit, unit);
        let (aside, off) = (((self.aside + OFF) * unit) as i64, (self.off * unit) as i64);
        let (fit, u, v) = shape.best(gray, (-aside, -off), (aside, off));
        let rise = 0.36 * self.size * unit;
        (fit > FIT && shape.brightness(gray, u, v) > LIT)
            .then_some((middle + u as f64, y - rise + v as f64))
    }
}
