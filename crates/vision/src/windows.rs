//! Windows that always look the same: a title, and the button they are opened for. A new
//! one needs a `Window` with what `examples/measure` says about its texts.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::plane::Plane;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;
/// How far it can be off, in units.
const OFF: f64 = 3.0;
/// Letters darker than this are behind another window.
const LIT: f32 = 170.0;

/// A text where it always is, in units.
struct Label {
    text: &'static str,
    /// From the screen's middle to the text's.
    middle: f64,
    line: f64,
    size: f64,
    /// How far it can be to a side, if what's next to it changes.
    aside: f64,
}

pub struct Window {
    title: Label,
    button: Label,
}

/// What the Clan Castle keeps, with Collect.
pub const TREASURY: Window = Window {
    title: Label::at("Treasury", 15.7, 109.3, 20.5),
    button: Label::at("Collect", 10.3, 471.1, 17.75),
};
/// Asks the clan for troops, the ones that were wished for last.
pub const REQUEST: Window = Window {
    title: Label::at("Request Reinforcements", 0.4, 78.2, 23.75),
    button: Label::at("Send", 127.1, 450.7, 21.0),
};
/// Helpers who can start to work, with the first thing they can do.
pub const LAB_ASSISTANT: Window = Window {
    title: Label::at("Lab Assistant", -58.6, 53.3, 21.25).aside(8.0),
    button: Label::at("Assign", 389.7, 269.3, 15.0),
};
pub const APPRENTICE: Window = Window {
    title: Label::at("Builder's Apprentice", -54.1, 52.4, 21.25).aside(8.0),
    button: Label::at("Assign", 389.7, 269.3, 15.0),
};
/// Asks whether a helper should do that. The upgrade's name follows in the title.
pub const SPEED_UP: Window = Window {
    title: Label::at("Speed up the", -108.0, 112.9, 21.25).aside(120.0),
    button: Label::at("Confirm", 29.9, 513.8, 21.25),
};

/// Asks whether to upgrade all walls that are selected.
pub const UPGRADE_WALLS: Window = Window {
    title: Label::at("Upgrade Walls", 0.8, 208.0, 25.5),
    button: Label::at("Okay", 122.6, 420.4, 22.25),
};

impl Label {
    const fn at(text: &'static str, middle: f64, line: f64, size: f64) -> Self {
        Self {
            text,
            middle,
            line,
            size,
            aside: 0.0,
        }
    }

    const fn aside(self, aside: f64) -> Self {
        Self { aside, ..self }
    }

    /// Where its middle is, in pixels.
    fn find(&self, gray: &Plane, lettering: &Lettering) -> Option<(f64, f64)> {
        let unit = gray.height as f64 / UNITS;
        let middle = gray.width as f64 / 2.0 + self.middle * unit;
        let x = middle - lettering.width(self.text) * self.size * unit / 2.0;
        let y = self.line * unit;
        let shape = lettering.draw(self.text, x, y, self.size * unit, unit);
        let (aside, off) = (((self.aside + OFF) * unit) as i64, (OFF * unit) as i64);
        let (fit, u, v) = shape.best(gray, (-aside, -off), (aside, off));
        let rise = 0.36 * self.size * unit;
        (fit > FIT && shape.brightness(gray, u, v) > LIT)
            .then_some((middle + u as f64, y - rise + v as f64))
    }
}

impl Window {
    /// Where to tap its button, if it's open.
    pub fn button(&self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        let gray = gray(frame);
        self.title.find(&gray, lettering)?;
        self.button.find(&gray, lettering)
    }
}
