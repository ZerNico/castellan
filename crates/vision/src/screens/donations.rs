//! What clan mates ask for in the chat, and the window to give it to them. Both are at the
//! screen's left, whatever its width.

use coc_game::Frame;

use crate::scene::{Area, Color, Place, Scene, Text, left, share};
use crate::screens::cards::Kind;
use crate::screens::units::Units;
use crate::text::lettering::{Lettering, UNITS};

/// The button of a request in the chat, and where it can be.
const DONATE: (&str, f64) = ("Donate", 12.0);
const CHAT: Area = Area {
    from: left(336.0, 60.0),
    to: left(343.0, 575.0),
};
/// What's written above the units someone asks for, in the font of signs, and how far above
/// Donate that is.
const REQUESTED: (&str, f64) = ("Requested:", 14.25);
const ABOVE: std::ops::Range<f64> = 90.0..160.0;
/// The window's title.
const TITLE: Text<'static> = Text::at("Donation Resource", left(595.5, 84.4), 17.75)
    .fit(FIT)
    .in_front();
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;

/// Where the window's cards start, from the left and from the top, and where they end.
const CARDS: (f64, f64) = (455.0, 130.0);
const BOTTOM: f64 = 510.0;
/// How wide a card is inside its rim.
const WIDE: std::ops::Range<f64> = 56.0..72.0;
/// The foot of a card has its price, and its color says what it is and how it's paid. If it
/// costs gems it's green, and gray if it can't be given.
const FOOT: f64 = 17.0;
const TROOP: Color = Color::new([64, 121, 184], 12);
const SPELL: Color = Color::new([111, 71, 193], 12);
/// How much of the foot is the price's white. It's red if there isn't enough.
const WHITE: f64 = 0.05;
/// From the foot's end up to the middle of the unit's picture, and its size compared to the
/// one on a card in a battle.
const PICTURE: (f64, f64) = (64.0, 0.94);

/// Someone who asks for something, and can get it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    /// The middle of Donate, in pixels.
    pub at: (f64, f64),
    /// Whether it says what they want. Otherwise anything is fine.
    pub particular: bool,
}

/// A unit that can be given for elixir or dark elixir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gift<'a> {
    /// Its middle, in pixels.
    pub at: (f64, f64),
    /// `None` if it has no known picture.
    pub name: Option<&'a str>,
}

/// The requests in view, the newest first. `signs` is the font of signs.
pub fn requests(frame: &Frame, lettering: &Lettering, signs: &Lettering) -> Vec<Request> {
    let (scene, small) = (Scene::new(frame, lettering), Scene::new(frame, signs));
    let mut buttons = scene.all(DONATE.0, DONATE.1, CHAT, FIT);
    buttons.sort_by(|a, b| b.at.1.total_cmp(&a.at.1));
    let request = |at: (f64, f64)| {
        let line = at.1 / scene.unit;
        let above = Area {
            from: left(75.0, line - ABOVE.end),
            to: left(82.0, line - ABOVE.start),
        };
        let particular = small.search(REQUESTED.0, REQUESTED.1, above, FIT).is_some();
        Request { at, particular }
    };
    buttons.iter().map(|button| request(button.at)).collect()
}

/// Whether the window is open, and nothing is over it.
pub fn is_open(frame: &Frame, lettering: &Lettering) -> bool {
    Scene::new(frame, lettering).shows(&TITLE)
}

/// What can be given and paid for without gems, row by row.
pub fn gifts<'a>(frame: &Frame, units: &'a Units) -> Vec<Gift<'a>> {
    let mut out = Vec::new();
    for (color, spell) in [(TROOP, false), (SPELL, true)] {
        for foot in feet(frame, color)
            .into_iter()
            .filter(|foot| can_pay(frame, *foot))
        {
            let (up, scale) = PICTURE;
            let at = foot.plus(0.0, -up).on(frame);
            let name = units.at(frame, at, scale, |kind| match kind {
                Kind::Spell => spell,
                Kind::Troop | Kind::Siege => !spell,
                Kind::Hero => false,
            });
            out.push(Gift { at, name });
        }
    }
    out
}

/// Where the feet of a color end: the middle of the last line of each, row by row.
fn feet(frame: &Frame, color: Color) -> Vec<Place> {
    let unit = frame.height as f64 / UNITS;
    let mut out: Vec<(f64, f64)> = Vec::new();
    // From below, so a foot's last line comes first. The price covers some of the others.
    for y in ((CARDS.1 * unit) as usize..(BOTTOM * unit) as usize).rev() {
        let mut x = (CARDS.0 * unit) as usize;
        while x < frame.width {
            let start = x;
            while x < frame.width && color.is(frame.pixel(x, y)) {
                x += 1;
            }
            let wide = (x - start) as f64 / unit;
            let (middle, end) = ((start + x) as f64 / 2.0 / unit, y as f64 / unit);
            let same = |(other, last): &(f64, f64)| {
                (middle - other).abs() < WIDE.start / 2.0 && last - end < FOOT
            };
            if WIDE.contains(&wide) && !out.iter().any(same) {
                out.push((middle, end));
            }
            x += 1;
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    out.into_iter().map(|(x, y)| left(x, y)).collect()
}

/// Whether the price in a foot is white.
fn can_pay(frame: &Frame, foot: Place) -> bool {
    let white = |pixel: [u8; 3]| pixel.iter().all(|v| *v > 230);
    share(frame, foot.plus(0.0, -FOOT / 2.0), FOOT / 2.0, white) > WHITE
}
