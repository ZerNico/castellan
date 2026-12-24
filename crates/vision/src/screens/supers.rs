//! Super troops: the sign over their building, the list of them, and a troop's page.

use coc_game::Frame;

use crate::Resource;
use crate::scene::{Area, Place, Scene, Text, color, left, middle};
use crate::text::lettering::Lettering;
use crate::text::numbers::spaced;
use crate::text::signs;

/// Where its sign can be: left, top, right and bottom, in units. The building stands in the
/// same place in every village, but the map may have moved.
const AROUND: [f64; 4] = [100.0, 20.0, 400.0, 260.0];
/// Where the building usually is. With a super troop it has a timer and no sign.
const USUAL: Place = left(238.0, 171.0);
/// How well everything else has to fit.
const FIT: f32 = 0.8;
/// How many are active, over the list. The text is centered, and a 1 is narrow.
const COUNT: Text<'static> = text(middle(-401.0, 70.2), 25.5).off(11.5, 3.0);
/// The size of names in the list, and how wide one can be before it takes two lines.
const NAME: f64 = 14.0;
const WIDEST: f64 = 178.0;
/// Where the names can be.
const LIST: Area = Area {
    from: middle(-400.0, 140.0),
    to: middle(400.0, 560.0),
};
/// From a name to the middle of its card.
const CARD: f64 = 110.0;
/// A page's title, which can start anywhere left of the middle.
const TITLE: Text<'static> = text(middle(-150.0, 53.3), 21.25).off(150.0, 3.0);
/// The button that takes dark elixir. A potion has one of its own, further to the left.
const ACTIVATE: Text<'static> = text(middle(186.7, 540.4), 13.75).off(6.0, 3.0);
const PRICE: Paid = Paid {
    price: text(middle(176.0, 574.2), 14.5).off(6.0, 3.0),
    drop: middle(297.0, 569.0),
};
/// The same for the window that asks once more: its title, and its only button.
const ASKS: Text<'static> = text(middle(-64.0, 126.2), 22.25).off(6.0, 3.0);
const ASKED: Paid = Paid {
    price: text(middle(-97.8, 488.0), 25.75).off(6.0, 3.0),
    drop: middle(48.0, 480.0),
};

/// A price with the picture of what it's paid with.
struct Paid {
    price: Text<'static>,
    drop: Place,
}

/// Where a text starts that has to be just this one.
const fn text(place: Place, size: f64) -> Text<'static> {
    Text::at("", place, size).starts().fit(FIT)
}

/// Where to tap to open the list, if there's room for a super troop. `signs` is the font
/// of signs over buildings.
pub fn sign(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    signs::find(frame, lettering, "Boost", AROUND)
}

/// Where to tap without a sign, with the village zoomed out.
pub fn usual(frame: &Frame) -> (f64, f64) {
    USUAL.on(frame)
}

/// How many are active, up to two. `None` if the list isn't open.
pub fn active(frame: &Frame, lettering: &Lettering) -> Option<usize> {
    let counts = (0..=2).map(|count| (count, format!("{count}/2")));
    Scene::new(frame, lettering).which(COUNT, counts)
}

/// Where to tap a troop in the open list, if it's in view.
pub fn card(frame: &Frame, lettering: &Lettering, name: &str) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    // The first line tells enough.
    let mut line = name;
    while lettering.width(line) * NAME > WIDEST {
        line = line.rsplit_once(' ')?.0;
    }
    let (x, y) = scene.search(line, NAME, LIST, FIT)?.at;
    Some((x, y + CARD * scene.unit))
}

/// Where to tap to activate a troop for dark elixir, on its page. `all` are the names
/// there are, because some are alike.
pub fn activate(
    frame: &Frame,
    lettering: &Lettering,
    all: &[String],
    name: &str,
    price: u32,
) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let names = all.iter().map(|name| (name.as_str(), name.clone()));
    if scene.which(TITLE, names) != Some(name) || !scene.shows(&ACTIVATE.says("Activate")) {
        return None;
    }
    paid(&scene, &spaced(price), &PRICE)
}

/// Where to tap to confirm it, in the window that asks once more.
pub fn confirm(frame: &Frame, lettering: &Lettering, price: u32) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    scene.find(&ASKS.says("Boost?"))?;
    paid(&scene, &price.to_string(), &ASKED)
}

/// The middle of a button with a price in dark elixir, if it's just this one.
fn paid(scene: &Scene<'_>, price: &str, place: &Paid) -> Option<(f64, f64)> {
    let text = place.price.says(price);
    let found = scene.find(&text)?;
    let moved = scene.moved(&text, found);
    let near = place.price.plus(moved, 0.0).off(2.0, 2.0);
    let fit = |text: &str| scene.look(&near.says(text)).fit;
    // No other digit may fit better, because 25 000 looks a lot like 28 000, and none
    // may follow, which would fit better, too.
    let own = fit(price);
    let digits = || '0'..='9';
    let is_other = price.char_indices().any(|(at, now)| {
        let others = digits().filter(|digit| now.is_ascii_digit() && *digit != now);
        let mut others = others.map(|digit| format!("{}{digit}{}", &price[..at], &price[at + 1..]));
        others.any(|other| fit(&other) >= own)
    });
    if is_other || digits().any(|digit| fit(&format!("{price}{digit}")) >= own) {
        return None;
    }
    let dark = Resource::of(color(scene.frame, place.drop)) == Some(Resource::DarkElixir);
    dark.then_some(found.at)
}
