//! Windows that always look the same: a title, and the button they are opened for. A new
//! one needs a `Window` with what `examples/measure` says about its texts.

use coc_game::Frame;

use crate::label::Label;
use crate::lettering::{Lettering, UNITS, gray};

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

/// Asks whether to take a reward although not all of it fits, and to sell the rest.
pub const STORAGE_FULL: Window = Window {
    title: Label::at("Storage Full", 0.6, 116.4, 24.75),
    button: Label::at("Sell for", -0.6, 481.8, 14.0).aside(12.0),
};

/// The same for ore, but what doesn't fit would be lost, so its button is Cancel.
pub const ORE_FULL: Window = Window {
    title: Label::at("Ore Storage Full", 0.9, 208.0, 25.5),
    button: Label::at("Cancel", -126.1, 418.7, 22.0),
};

/// Asks whether to start the Clock Tower's free boost.
pub const FREE_BOOST: Window = Window {
    title: Label::at("Free Boost!", -6.2, 165.3, 22.2),
    button: Label::at("Boost", 2.7, 441.2, 25.5),
};

/// Asks whether to upgrade all walls that are selected.
pub const UPGRADE_WALLS: Window = Window {
    title: Label::at("Upgrade Walls", 0.8, 208.0, 25.5),
    button: Label::at("Okay", 122.6, 420.4, 22.25),
};

/// The text field of a request: where it starts, from the screen's middle, the first line and
/// the size, in units. Then how much of a text is surely on that line.
const TEXT: (f64, f64, f64) = (-231.0, 293.3, 20.75);
const LINE: usize = 24;
/// How well each word has to fit.
const WORD: f32 = 0.75;

/// Where to tap to change a request's text, from the screen's middle and from the top, in units.
pub const REQUEST_TEXT: (f64, f64) = (0.0, 325.0);

/// Whether a request has this text. `signs` is the font of signs.
pub fn request_says(frame: &Frame, signs: &Lettering, text: &str) -> bool {
    let unit = frame.height as f64 / UNITS;
    // It's dark on white, the other way round than all other texts.
    let pixels = frame.pixels.iter().map(|v| 255 - v).collect();
    let gray = gray(&Frame::new(frame.width, frame.height, pixels));
    let (x, line, size) = TEXT;
    let mut x = frame.width as f64 / 2.0 + x * unit;
    let start: String = text.chars().take(LINE).collect();
    // The game spaces some letters differently, so it's word by word, each from where the last
    // one was.
    start.split_inclusive(' ').all(|word| {
        let shape = signs.draw(word.trim_end(), x, line * unit, size * unit, unit);
        let (fit, off, _) = shape.best(&gray, (-5, -4), (5, 4));
        x += off as f64 + signs.width(word) * size * unit;
        word == " " || fit > WORD
    })
}

impl Window {
    /// Where to tap its button, if it's open.
    pub fn button(&self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        let gray = gray(frame);
        self.title.find(&gray, lettering)?;
        self.button.find(&gray, lettering)
    }
}
