//! Windows that always look the same: a title, and the button they are opened for. A new
//! one needs a `Window` with what `examples/measure` says about its texts.

use coc_game::Frame;

use crate::scene::{Area, Place, Scene, Text, middle};
use crate::text::lettering::Lettering;

pub struct Window {
    title: Text<'static>,
    button: Text<'static>,
}

/// How well texts have to fit.
const FIT: f32 = 0.78;
/// How far an update may move them, to both sides and up and down.
const AROUND: (f64, f64) = (130.0, 90.0);

/// What a title or a button says, from the screen's middle, its line and size.
const fn text(text: &'static str, x: f64, line: f64, size: f64) -> Text<'static> {
    Text::at(text, middle(x, line), size).fit(FIT).in_front()
}

/// What the Clan Castle keeps, with Collect.
pub const TREASURY: Window = Window {
    title: text("Treasury", 15.7, 109.3, 20.5),
    button: text("Collect", 10.3, 471.1, 17.75),
};
/// Asks the clan for troops, the ones that were wished for last.
pub const REQUEST: Window = Window {
    title: text("Request Reinforcements", 0.4, 78.2, 23.75),
    button: text("Send", 127.1, 450.7, 21.0),
};
/// Asks whether a saved army should really go.
pub const DELETE_RECIPE: Window = Window {
    title: text("Delete recipe?", 0.4, 207.1, 25.75),
    button: text("Okay", 122.6, 420.4, 22.25),
};
/// Asks whether to use one of the few ranked attacks.
pub const CONFIRM_ATTACK: Window = Window {
    title: text("Confirm Attack", 1.8, 176.0, 25.25),
    button: text("Attack!", 110.2, 432.0, 19.5),
};
/// Asks whether to start the clan's raid.
pub const START_RAID: Window = Window {
    title: text("Raid Weekend", 0.4, 258.7, 22.75),
    button: text("Start Raid", 25.3, 550.2, 18.0),
};
/// Says that there's a new enemy.
pub const NEW_RAID: Window = Window {
    title: text("New Raid", -1.3, 400.9, 25.25),
    button: text("Go", -0.9, 489.8, 19.5),
};
/// Asks whether to join the next ranked tournament.
pub const JOIN_TOURNAMENT: Window = Window {
    title: text("Join a Tournament", -2.6, 104.9, 20.5),
    button: text("Tournament", 207.8, 526.2, 20.5),
};
/// Helpers who can start to work, with the first thing they can do.
pub const LAB_ASSISTANT: Window = Window {
    title: text("Lab Assistant", -58.6, 53.3, 21.25).off(11.0, 3.0),
    button: text("Assign", 389.7, 269.3, 15.0),
};
pub const APPRENTICE: Window = Window {
    title: text("Builder's Apprentice", -54.1, 52.4, 21.25).off(11.0, 3.0),
    button: text("Assign", 389.7, 269.3, 15.0),
};
/// Asks whether a helper should do that. The upgrade's name follows in the title.
pub const SPEED_UP: Window = Window {
    title: text("Speed up the", -108.0, 112.9, 21.25).off(123.0, 3.0),
    button: text("Confirm", 29.9, 513.8, 21.25),
};

/// Asks whether to take a reward although not all of it fits, and to sell the rest.
pub const STORAGE_FULL: Window = Window {
    title: text("Storage Full", 0.6, 116.4, 24.75),
    button: text("Sell for", -0.6, 481.8, 14.0).off(15.0, 3.0),
};

/// The same for ore, but what doesn't fit would be lost, so its button is Cancel.
pub const ORE_FULL: Window = Window {
    title: text("Ore Storage Full", 0.9, 208.0, 25.5),
    button: text("Cancel", -126.1, 418.7, 22.0),
};

/// Asks whether to start the Clock Tower's free boost.
pub const FREE_BOOST: Window = Window {
    title: text("Free Boost!", -6.2, 165.3, 22.2),
    button: text("Boost", 2.7, 441.2, 25.5),
};

/// Asks whether to upgrade all walls that are selected.
pub const UPGRADE_WALLS: Window = Window {
    title: text("Upgrade Walls", 0.8, 208.0, 25.5),
    button: text("Okay", 122.6, 420.4, 22.25),
};

/// The text field of a request, where to tap to change it.
pub const REQUEST_FIELD: Place = middle(0.0, 325.0);
/// The first word in it.
const REQUEST_TEXT: Text<'static> = Text::at("", middle(-231.0, 293.3), 20.75).starts();
/// How much of a text is surely on the first line.
const LINE: usize = 24;

/// Whether a request has this text. `signs` is the font of signs.
pub fn request_says(frame: &Frame, signs: &Lettering, text: &str) -> bool {
    // It's dark on white, the other way round than all other texts.
    let pixels = frame.pixels.iter().map(|v| 255 - v).collect();
    let frame = Frame::new(frame.width, frame.height, pixels).with_inset(frame.inset);
    let scene = Scene::new(&frame, signs);
    let start: String = text.chars().take(LINE).collect();
    // The game spaces some letters differently, so it's word by word, each from where the last
    // one was.
    let mut field = REQUEST_TEXT.off(4.5, 3.6);
    start.split_inclusive(' ').all(|word| {
        let place = field.says(word.trim_end());
        let found = scene.look(&place);
        field = field.plus(
            scene.moved(&place, found) + scene.wide(&field.says(word)),
            0.0,
        );
        word == " " || scene.shows(&place)
    })
}

/// All of them with a name, for `examples/see`.
pub const ALL: [(&str, Window); 10] = [
    ("Delete recipe", DELETE_RECIPE),
    ("Treasury", TREASURY),
    ("Request", REQUEST),
    ("Lab Assistant", LAB_ASSISTANT),
    ("Builder's Apprentice", APPRENTICE),
    ("Speed up", SPEED_UP),
    ("Storage full", STORAGE_FULL),
    ("Ore storage full", ORE_FULL),
    ("Free boost", FREE_BOOST),
    ("Upgrade walls", UPGRADE_WALLS),
];

impl Window {
    /// What its title says, or how that begins.
    pub fn name(&self) -> &'static str {
        self.title.text()
    }

    /// Whether it's open, also if it has no button now.
    pub fn is_open(&self, frame: &Frame, lettering: &Lettering) -> bool {
        Scene::new(frame, lettering).shows(&self.title)
    }

    /// The same if an update moved its title, its button, or both by different ways. Texts are
    /// looked for all around, so it takes a moment. Another window can't be taken for it, because
    /// both have to be there.
    pub fn search(&self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        let scene = Scene::new(frame, lettering);
        let find = |text: &Text<'static>| {
            // Not by its start: some are looked for along a whole line already.
            let (place, (x, y)) = (text.place(), AROUND);
            let area = Area::new(place.plus(-x, -y), place.plus(x, y));
            let found = scene.search(text.text(), text.size(), area, FIT)?;
            scene
                .is_white(text.text(), text.size(), found)
                .then_some(found)
        };
        find(&self.title)?;
        find(&self.button).map(|found| found.at)
    }

    /// Where to tap its button, if it's open.
    pub fn button(&self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        let scene = Scene::new(frame, lettering);
        scene.find(&self.title)?;
        scene.find(&self.button).map(|found| found.at)
    }
}
