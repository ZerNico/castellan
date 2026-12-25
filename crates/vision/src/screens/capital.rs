//! The Clan Capital: the airship that goes there, the Forge at home, the map with its districts,
//! and what a district can be given Capital Gold for.

use coc_game::Frame;

use crate::scene::{Area, Number, Place, Scene, Text, color, left, middle, right};
use crate::screens::bubbles::Resource;
use crate::screens::builder;
use crate::text::lettering::{Lettering, UNITS};

/// From the bubble over the boat to the airship and to the Forge, with the village zoomed out.
/// They stand at the same shore in every scenery.
const AIRSHIP: (f64, f64) = (83.5, 124.0);
const FORGE: (f64, f64) = (161.0, 128.0);
/// Below this they're behind the menu.
const LOWEST: f64 = 550.0;

const FORGE_TITLE: Text<'static> = Text::at("Forge", middle(-0.6, 96.9), 21.0).in_front();
/// The first card has what's made every day.
const COLLECT: Text<'static> = Text::at("Collect", middle(-362.5, 366.2), 17.25).in_front();

/// A card where a builder can start to make some, and between where they are.
const CRAFT: (&str, f64) = ("Craft", 17.25);
const CRAFTS: Area = Area::new(middle(60.0, 376.0), middle(480.0, 387.0));
/// The window for that: its title, what it can be paid with, and its button.
const START: Text<'static> = Text::at("Start Crafting?", middle(-4.8, 161.8), 16.75).in_front();
const PAID: [(Resource, f64); 3] = [
    (Resource::Gold, -226.7),
    (Resource::Elixir, -116.4),
    (Resource::DarkElixir, -5.8),
];
const PAID_LINE: f64 = 247.0;
const START_BUTTON: Place = middle(4.4, 460.0);
/// The price is centered together with its picture, so where it ends depends on how long it is.
const PRICE: (f64, f64) = (353.8, 15.25);
const PRICE_ENDS: std::ops::RangeInclusive<i32> = -125..=-85;

const TITLE: Text<'static> = Text::at("Clan Capital", middle(24.6, 49.8), 14.25);
const RETURN: Text<'static> = Text::at("Return", left(76.4, 591.1), 17.0);
const RAID: Text<'static> = Text::at("Raid", right(73.6, 612.4), 17.25);
const MAP: Text<'static> = Text::at("Map", left(76.5, 601.8), 15.0);
/// Names of districts on the map: how large, and where they can be.
const NAME: f64 = 12.5;
const NAMES: Area = Area::new(left(200.0, 150.0), right(200.0, 560.0));
/// From a name down to its district.
const BELOW: f64 = 48.0;
const FIT: f32 = 0.7;
/// The Capital Gold the player has, on the map and in a district.
const GOLD: Number = Number::ending(right(68.5, 42.0), 14.0);

/// The name of a district at its top, which opens the list of upgrades.
const HEAD: Place = middle(30.0, 35.0);
/// Where the list's first heading is, and its color.
const HEADING: Area = Area::new(middle(-146.0, 100.0), middle(20.0, 118.0));
/// Its first row, the first one after another heading, and how far it is to the next.
const ROWS: [f64; 4] = [144.0, 213.0, 247.0, 281.0];
const ROW: f64 = -80.0;

/// The button for what's chosen. It's somewhere else if there's one more.
const UPGRADE: (&str, f64) = ("Upgrade", 14.25);
const UPGRADES: Area = Area::new(middle(-70.0, 578.0), middle(140.0, 592.0));

const CONTRIBUTE: Text<'static> = Text::at("Contribute", right(306.8, 562.7), 13.5).in_front();

/// The districts from the top of the mountain down. Not all are there yet in a new clan.
pub const DISTRICTS: [&str; 9] = [
    "Capital Peak",
    "Barbarian Camp",
    "Wizard Valley",
    "Balloon Lagoon",
    "Builder's Workshop",
    "Dragon Cliffs",
    "Golem Quarry",
    "Skeleton Park",
    "Goblin Mines",
];

/// Where to tap for the airship, at home and zoomed out. `None` if it isn't in view.
pub fn airship(frame: &Frame) -> Option<(f64, f64)> {
    beside_boat(frame, AIRSHIP)
}

/// The same for the Forge.
pub fn forge(frame: &Frame) -> Option<(f64, f64)> {
    beside_boat(frame, FORGE)
}

fn beside_boat(frame: &Frame, (right, down): (f64, f64)) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let (x, y) = builder::boat(frame)?;
    let (x, y) = (x + right * unit, y + down * unit);
    (y < LOWEST * unit).then_some((x, y))
}

/// Whether the Forge's window is open.
pub fn is_forge(frame: &Frame, lettering: &Lettering) -> bool {
    Scene::new(frame, lettering).shows(&FORGE_TITLE)
}

/// Where to tap to collect what the Forge made.
pub fn collect(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let found = scene.find(&COLLECT)?;
    scene.shows(&FORGE_TITLE).then_some(found.at)
}

/// Where to tap to have a builder make some.
pub fn craft(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    if !scene.shows(&FORGE_TITLE) {
        return None;
    }
    let mut all = scene.all(CRAFT.0, CRAFT.1, CRAFTS, FIT);
    all.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    all.first().map(|found| found.at)
}

/// What the window for that shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crafting {
    /// What it's paid with now.
    pub resource: Resource,
    /// `None` if it can't be read.
    pub price: Option<u32>,
    /// Where to tap to start.
    pub start: (f64, f64),
}

/// `None` if the window isn't open.
pub fn crafting(frame: &Frame, lettering: &Lettering) -> Option<Crafting> {
    let scene = Scene::new(frame, lettering);
    if !scene.shows(&START) {
        return None;
    }
    // The chosen one is on green.
    let green = |x: f64| {
        let [r, g, b] = color(frame, middle(x - 35.0, PAID_LINE + 30.0));
        g > 170 && g > r.saturating_add(40) && g > b.saturating_add(80)
    };
    let (resource, _) = PAID.into_iter().find(|(_, x)| green(*x))?;
    let ends = PRICE_ENDS.map(|x| Number::ending(middle(f64::from(x), PRICE.0), PRICE.1));
    let mut read: Vec<u32> = ends.filter_map(|number| scene.number(&number)).collect();
    // From a place too far to the left only the front of it is read, and from the right a bit of
    // the picture beside it can look like a digit. Most agree on what it really is.
    read.sort_unstable();
    let longest = read.last().map(|price| price.max(&1).ilog10());
    let whole = read.chunk_by(|a, b| a == b);
    let whole = whole.filter(|same| Some(same[0].max(1).ilog10()) == longest);
    let price = whole.max_by_key(|same| same.len()).map(|same| same[0]);
    Some(Crafting {
        resource,
        price,
        start: START_BUTTON.on(frame),
    })
}

/// Where to tap to pay with something else.
pub fn pay_with(frame: &Frame, resource: Resource) -> Option<(f64, f64)> {
    let mut all = PAID.into_iter();
    let (_, x) = all.find(|(one, _)| *one == resource)?;
    Some(middle(x, PAID_LINE).on(frame))
}

/// Where in the Capital the screen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// All districts.
    Map,
    District,
}

pub fn shown(frame: &Frame, lettering: &Lettering) -> Option<Shown> {
    let scene = Scene::new(frame, lettering);
    if scene.shows(&MAP) {
        return Some(Shown::District);
    }
    (scene.shows(&RETURN) && (scene.shows(&TITLE) || scene.shows(&RAID))).then_some(Shown::Map)
}

/// Where to tap to leave: from a district to the map, from the map home.
pub fn leave(frame: &Frame) -> (f64, f64) {
    MAP.place().on(frame)
}

/// Where a district is on the map.
pub fn district(frame: &Frame, lettering: &Lettering, name: &str) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let (x, y) = scene.search(name, NAME, NAMES, FIT)?.at;
    Some((x, y + BELOW * scene.unit))
}

/// The middle of a district's name on the map, and the line it stands on.
pub(crate) fn name_of(scene: &Scene<'_>, name: &str) -> Option<Place> {
    let found = scene.search(name, NAME, NAMES, FIT)?;
    let half = scene.wide(&Text::at(name, HEAD, NAME)) / 2.0;
    Some(
        scene
            .origin(&Text::at(name, HEAD, NAME), found)
            .plus(half, 0.0),
    )
}

pub fn gold(frame: &Frame, lettering: &Lettering) -> Option<u32> {
    Scene::new(frame, lettering).number(&GOLD)
}

/// Where to tap for the list of upgrades.
pub fn list(frame: &Frame) -> (f64, f64) {
    HEAD.on(frame)
}

/// The middles of its rows, those that are paid for already first. `None` while it's closed.
pub fn rows(frame: &Frame, lettering: &Lettering) -> Option<Vec<(f64, f64)>> {
    let scene = Scene::new(frame, lettering);
    let heading = |[r, g, b]: [u8; 3]| r > 190 && g > 215 && b < 170 && g - b > 60;
    let open = scene.count(HEADING, heading) > 40.0;
    open.then(|| ROWS.map(|y| middle(ROW, y).on(frame)).to_vec())
}

/// Where to tap to see what the chosen upgrade costs.
pub fn upgrade(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let (x, y) = scene.search(UPGRADE.0, UPGRADE.1, UPGRADES, FIT)?.at;
    Some((x, y - 25.0 * scene.unit))
}

/// Where to tap to give as much as there is for what's chosen.
pub fn contribute(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let (x, y) = scene.find(&CONTRIBUTE)?.at;
    Some((x, y + 8.0 * scene.unit))
}
