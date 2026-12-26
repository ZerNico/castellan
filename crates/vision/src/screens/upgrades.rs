//! The list of upgrades on the right of the screen, the window that asks to
//! confirm one, and the buttons over a new building.

use coc_game::Frame;

use crate::scene::{Area, Number, Place, Scene, Text, color, left, middle, right, share};
use crate::screens::bubbles::Resource;
use crate::screens::obstacles::{free_and_all, free_of_all};
use crate::text::lettering::{Lettering, UNITS};
use crate::text::numbers::spaced;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// How much worse a longer name may fit than a shorter one.
const NEARLY: f32 = 0.06;
/// Where things are in a row of the list. It's at the screen's right, so everything counts from
/// there, and from the row's top down.
struct Row {
    /// A column that only has the row's color, and how high that is there. Cut off rows are
    /// lower.
    column: f64,
    high: f64,
    /// How much further up the row itself begins.
    above: f64,
    /// Where the name starts, and the line it stands on.
    name: (f64, f64),
    /// The line of the price.
    price: f64,
}

const USUAL: Row = Row {
    column: 255.0,
    high: ROW,
    above: 0.0,
    name: (252.9, 16.2),
    price: 31.6,
};
/// The Town Hall's is taller.
const TOWN_HALL: Row = Row {
    column: 7.1,
    high: 60.0,
    above: 2.7,
    name: (227.6, 27.6),
    price: 44.4,
};
const ROW: f64 = 43.5;
const TEXT: f64 = 10.1;
/// Where prices end, the middle of what they're paid with, and of the whole row.
const PRICE: f64 = 25.1;
const RESOURCE: f64 = 15.7;
const MIDDLE: f64 = 150.0;

/// Equipment has rows of its own: the column, where names start and their sizes, because long
/// ones are smaller.
const WORN_COLUMN: f64 = 223.0;
const WORN_NAME: (f64, f64) = (220.4, 16.2);
const WORN_TEXT: [f64; 3] = [TEXT, 9.6, 9.1];
/// The first price if there are three, two or one: where it ends, its line and size.
const ORE: [((f64, f64), f64); 3] = [
    ((30.0, 10.6), 8.6),
    ((27.5, 15.2), 9.8),
    ((27.0, 31.8), 10.0),
];
/// All prices, and the hero who wears it: from where to where.
const PRICES: (f64, f64) = (70.1, 25.1);
const HERO: (f64, f64) = (290.0, 268.0);

/// Those that run already are above all others: where the first name starts and the first time
/// ends, how large they are, how far it is to the next one, and how many there can be.
const RUNNING: (Place, f64) = (right(290.9, 67.3), TEXT);
const LEFT: (Place, f64) = (right(28.9, 66.4), 8.3);
const NEXT: f64 = 34.7;
const MOST: usize = 7;
/// How well a time has to fit. Next to a 1 the game puts letters a bit closer.
const TIME: f32 = 0.72;
/// How well a name has to fit there. The end of its bar can go through it.
const CROSSED: f32 = 0.65;
/// How much worse a longer number may fit than a shorter one.
const WORSE: f32 = 0.04;

/// The button to upgrade what's selected, and where it can be left of the list. From its text
/// to what it's paid with, and to its own middle.
const BUTTON: (&str, f64) = ("Upgrade", 12.8);
const BUTTONS: Area = Area::new(left(40.0, 400.0), right(370.0, 632.0));
const BUTTON_RESOURCE: (f64, f64) = (39.0, -63.8);
const BUTTON_MIDDLE: f64 = -29.4;
/// What's written over something that stands nowhere, and where it's shown.
const UNPLACED: Text<'static> = Text::at("Unplaced Items", middle(0.0, 434.7), 22.25);
const UNPLACED_ITEM: Place = middle(0.0, 500.0);
/// The numbers under the tabs, like 1/2.
const FREE: f64 = 618.0;
/// The buttons over a new building: how far a square's middle is from where its
/// color can be seen on all sides, and from the other one's.
const SIDE: f64 = 7.1;
const APART: f64 = 31.6;
/// How much larger they get from one zoom to the next one that's tried, and how
/// many are, up to about four times.
const ZOOM: f64 = 1.06;
const ZOOMS: i32 = 24;
/// Of these, the ones to try while the village is zoomed out.
const OUT: i32 = 4;
/// The window that asks to confirm an upgrade. Its title is centered, so where it starts depends
/// on how long it is.
const TITLE: Text<'static> = Text::at("", middle(0.0, 52.9), 21.2);
const COST: Cost = Cost {
    price: (middle(211.2, 574.7), 14.7),
    paid: middle(296.0, 573.0),
};
/// While upgrades are cheaper the usual price is crossed out below the real one.
const SALE: Cost = Cost {
    price: (middle(211.2, 563.6), 14.7),
    ..COST
};
/// The Crafting Station's window has a part for each thing that can be better, one below the other,
/// and each with its own button. Only the one that was tapped in the list says Confirm.
pub const CRAFTING: &str = "Crafting Station";
const PART: Text<'static> = Text::at("Confirm", middle(375.8, 158.2), 10.0);
const PART_COST: Cost = Cost {
    price: (middle(363.2, 174.2), 10.0),
    paid: middle(424.0, 172.0),
};
const PARTS: usize = 4;
const PART_NEXT: f64 = 109.3;
/// What the goblin says who works for gems.
const GOBLIN: Text<'static> = Text::at("Hey Chief!", middle(215.3, 149.3), 17.75).off(40.0, 20.0);
/// The picture on a tab, above its number. While a goblin offers to help it's his face.
const FACE: f64 = 590.0;
/// How much of it is green then. Others have next to nothing of that green.
const GREEN: f64 = 0.15;
/// What the game says over everything once equipment is upgraded, and its line.
const CELEBRATED: (&str, Place, f64) = (" upgraded to level ", middle(0.0, 453.0), 25.5);
/// What's asked before the Town Hall is upgraded if other things could be first.
const BEFORE: Text<'static> = Text::at("Before you upgrade...", middle(0.0, 43.6), 21.75);
const ANYWAY: Text<'static> = Text::at("Continue", middle(98.7, 554.7), 17.25);
/// What confirms equipment.
const WORN_CONFIRM: Text<'static> = Text::at("Confirm", middle(320.8, 541.3), 14.0).off(4.0, 3.0);

/// A centered price, with its line and size, and the picture of what it's paid with.
#[derive(Clone, Copy)]
struct Cost {
    price: (Place, f64),
    paid: Place,
}

/// The Builder Base's windows to confirm an upgrade: for buildings, heroes and troops.
struct Window {
    title: Text<'static>,
    cost: Cost,
}

const fn window(title: (f64, f64, f64), price: (f64, f64, f64), paid: (f64, f64)) -> Window {
    Window {
        title: Text::at("", middle(title.0, title.1), title.2).off(5.0, 3.0),
        cost: Cost {
            price: (middle(price.0, price.1), price.2),
            paid: middle(paid.0, paid.1),
        },
    }
}

const WINDOWS: [Window; 3] = [
    window((-28.9, 52.7, 25.4), (-23.6, 565.8, 18.8), (79.1, 558.2)),
    window((-2.7, 45.9, 18.8), (280.0, 572.0, 16.1), (367.1, 565.3)),
    window((-5.3, 51.9, 18.4), (259.6, 561.5, 16.4), (344.0, 553.8)),
];

impl Cost {
    /// Whether it's just what this one costs. The price is read, not compared, because 300
    /// looks a lot like 800.
    fn is_for(&self, scene: &Scene<'_>, offer: &Offer) -> bool {
        let (place, size) = self.price;
        let text = spaced(offer.price);
        let half = scene.wide(&Text::at(&text, place, size)) / 2.0;
        let price = scene.number(&Number::starting(place.plus(-half, 0.0), size));
        let paid = Resource::paid(scene.frame, self.paid);
        price == Some(offer.price) && paid == Some(offer.resource)
    }

    const fn down(self, y: f64) -> Self {
        let (place, size) = self.price;
        Self {
            price: (place.plus(0.0, y), size),
            paid: self.paid.plus(0.0, y),
        }
    }

    /// Where to tap to pay it, so far above the price.
    fn button(&self, frame: &Frame, above: f64) -> (f64, f64) {
        self.price.0.plus(0.0, -above).on(frame)
    }
}

/// Levels that are written as wide as any other one, or nearly. A 1 is half as wide as a 4.
const LEVELS: [u32; 5] = [1, 4, 11, 14, 44];

/// Whether a part of a centered title is there. The title goes on with a level, and how wide
/// that is tells where the title starts.
fn titled(scene: &Scene<'_>, title: Text<'static>, before: &str, part: &str, after: &str) -> bool {
    LEVELS.iter().any(|level| {
        let whole = format!("{before}{part}{after}{level}?");
        let start = scene.wide(&title.says(before)) - scene.wide(&title.says(&whole)) / 2.0;
        scene.shows(&title.says(part).starts().plus(start, 0.0))
    })
}

/// The two lists, each behind a tab at the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// Buildings, traps and heroes, by builders.
    Buildings,
    /// Troops, spells and sieges, in the laboratory.
    Army,
    /// The same two in the Builder Base.
    BuilderBuildings,
    BuilderArmy,
    /// What heroes wear, by the Blacksmith.
    Equipment,
    /// Heroes' pets, in the Pet House.
    Pets,
}

impl List {
    /// The tab's middle, from the right.
    fn middle(self) -> f64 {
        match self {
            Self::Buildings => 268.4,
            Self::Army => 191.1,
            Self::BuilderBuildings => 229.3,
            Self::BuilderArmy => 75.6,
            Self::Equipment => 115.6,
            Self::Pets => 39.2,
        }
    }

    /// Whether it's the Builder Base's.
    pub fn is_builder(self) -> bool {
        matches!(self, Self::BuilderBuildings | Self::BuilderArmy)
    }

    /// Where to tap to open it.
    pub fn tab(self) -> Place {
        right(self.middle(), 597.0)
    }
}

/// Something in the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub name: String,
    pub price: u32,
    pub resource: Resource,
    /// A building that isn't there yet and has to be placed.
    pub new: bool,
    /// Equipment that no hero wears.
    pub spare: bool,
    /// Whether there's enough to pay it. The game writes others in red.
    pub affordable: bool,
    /// Where to tap it, in pixels.
    pub at: (f64, f64),
}

/// The complete rows, from top to bottom, whose names are known and that cost
/// something. Upgrades that already run have no price.
pub fn read(frame: &Frame, lettering: &Lettering, names: &[String]) -> Vec<Offer> {
    let scene = Scene::new(frame, lettering);
    let rows = [USUAL, TOWN_HALL].into_iter().flat_map(|row| {
        let offer = |(top, new): (f64, bool)| read_row(&scene, names, &row, top - row.above, new);
        let tops = runs(frame, row.column, row.high).into_iter();
        tops.filter_map(offer).collect::<Vec<_>>()
    });
    rows.collect()
}

fn read_row(scene: &Scene<'_>, names: &[String], row: &Row, top: f64, new: bool) -> Option<Offer> {
    let (start, line) = row.name;
    let name = name(scene, names, right(start, top + line), TEXT, FIT)?;
    let end = right(PRICE, top + row.price);
    // Walls that come with a Town Hall cost nothing, and have no picture there.
    let free = scene.shows(&Text::at("FREE", end, TEXT).ends().off(3.0, 1.8));
    let (price, resource) = if free {
        (0, Resource::Gold)
    } else {
        let paid = right(RESOURCE, top + row.price - 0.36 * TEXT);
        let price = scene.number(&Number::ending(end, TEXT))?;
        (price, Resource::paid(scene.frame, paid)?)
    };
    // The digits are white or red.
    let digits = Text::at("", end.plus(-10.0, 0.0), TEXT);
    Some(Offer {
        name: name.clone(),
        price,
        resource,
        new,
        spare: false,
        affordable: free || scene.count_white(&digits, 10.0) > 10.0,
        at: right(MIDDLE, top + ROW / 2.0).on(scene.frame),
    })
}

/// The same for equipment. Its price is its first kind of ore, and the others only count for
/// whether there's enough.
pub fn read_equipment(frame: &Frame, lettering: &Lettering, names: &[String]) -> Vec<Offer> {
    let scene = Scene::new(frame, lettering);
    let offer = |(top, _): (f64, bool)| {
        let (start, line) = WORN_NAME;
        let mut sizes = WORN_TEXT.iter();
        let name =
            sizes.find_map(|size| name(&scene, names, right(start, top + line), *size, FIT))?;
        let price = |((end, line), size): &((f64, f64), f64)| {
            scene.number(&Number::ending(right(*end, top + line), *size))
        };
        let price = ORE.iter().find_map(price)?;
        let count = |(from, to): (f64, f64), is: fn([u8; 3]) -> bool| {
            scene.count(Area::new(right(from, top), right(to, top + ROW)), is)
        };
        let is_red = |[r, g, b]: [u8; 3]| r > 200 && g < 130 && b < 130;
        // The hero beside it is gray if nobody wears it.
        let is_colored = |[r, g, b]: [u8; 3]| r.max(g).max(b) - r.min(g).min(b) > 40;
        let all = (HERO.0 - HERO.1) * ROW;
        Some(Offer {
            name: name.clone(),
            price,
            resource: Resource::Ore,
            new: false,
            spare: count(HERO, is_colored) * 2.0 < all,
            affordable: count(PRICES, is_red) < 5.0,
            at: right(MIDDLE, top + ROW / 2.0).on(frame),
        })
    };
    let tops = runs(frame, WORN_COLUMN, ROW).into_iter();
    tops.filter_map(offer).collect()
}

/// How many builders or laboratories are free, while the lists are open.
pub fn free(frame: &Frame, lettering: &Lettering, list: List) -> Option<u32> {
    let place = Text::at("", right(list.middle(), FREE), TEXT).off(2.0, 2.0);
    Scene::new(frame, lettering).which(place, free_of_all())
}

/// Whether the lists are open with no window over them.
pub fn is_open(frame: &Frame, lettering: &Lettering, list: List) -> bool {
    let place = Text::at("", right(list.middle(), FREE), TEXT).off(2.0, 2.0);
    let scene = Scene::new(frame, lettering);
    scene.which(place.in_front(), free_of_all()).is_some()
}

/// How many are free and how many there are.
pub fn free_and_total(frame: &Frame, lettering: &Lettering, list: List) -> Option<(u32, u32)> {
    let place = Text::at("", right(list.middle(), FREE), TEXT).off(2.0, 2.0);
    Scene::new(frame, lettering).which(place, free_and_all())
}

/// An upgrade that runs, and how many seconds it still takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub name: String,
    pub seconds: u32,
}

/// What builders do besides upgrades, as the list calls it.
const FORGE: &str = "Forge";
/// Something with a name nobody knows. It still keeps someone busy.
const SOMETHING: &str = "Upgrade";

/// The upgrades that run, while their list is open at its top.
pub fn running(frame: &Frame, lettering: &Lettering, names: &[String]) -> Vec<Running> {
    let scene = Scene::new(frame, lettering);
    let row = |i: usize| {
        let down = i as f64 * NEXT;
        let seconds = time(&scene, LEFT.0.plus(0.0, down), LEFT.1)?;
        let place = RUNNING.0.plus(0.0, down);
        let forge = Text::at(FORGE, place, RUNNING.1).starts();
        let name = match name(&scene, names, place, RUNNING.1, CROSSED) {
            Some(name) => name,
            None if scene.shows(&forge) => FORGE,
            None => SOMETHING,
        };
        let name = name.into();
        Some(Running { name, seconds })
    };
    (0..MOST).map_while(row).collect()
}

/// A time like `2d 3h`, `13m 24s` or `5s` by where it ends, in seconds.
fn time(scene: &Scene<'_>, end: Place, size: f64) -> Option<u32> {
    const UNITS: [(&str, u32); 4] = [("s", 1), ("m", 60), ("h", 60 * 60), ("d", 24 * 60 * 60)];
    let place = Text::at("", end, size).ends().off(1.8, 1.8);
    // The number that fits best before some text, and how well.
    let before = |from: u32, after: &str| {
        let best = |counts: std::ops::Range<u32>| {
            let fits = counts.map(|n| (scene.look(&place.says(&format!("{n}{after}"))).fit, n));
            fits.max_by(|a, b| a.0.total_cmp(&b.0))
        };
        let (short, long) = (best(from..10)?, best(10..60)?);
        // The end of a longer one also fits a shorter one, but one digit too many is worse.
        let found = if long.0 > short.0 - WORSE {
            long
        } else {
            short
        };
        (found.0 > TIME).then_some(found)
    };
    let units = UNITS.iter().enumerate();
    let tails = units.filter_map(|(i, (unit, _))| Some((before(0, unit)?, i)));
    let ((_, count), i) = tails.max_by(|a, b| a.0.0.total_cmp(&b.0.0))?;
    let (unit, length) = UNITS[i];
    let larger = UNITS.get(i + 1).and_then(|(larger, length)| {
        let (_, more) = before(1, &format!("{larger} {count}{unit}"))?;
        Some(more * length)
    });
    Some(count * length + larger.unwrap_or(0))
}

/// Where to tap to confirm an upgrade. `None` unless the window asks for just
/// this one, for the same price.
pub fn confirm(frame: &Frame, lettering: &Lettering, offer: &Offer) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    if offer.name == CRAFTING {
        // The title only names what's crafted.
        let mut parts = (0..PARTS).map(|i| i as f64 * PART_NEXT);
        let part = parts.find(|down| {
            scene.shows(&PART.plus(0.0, *down)) && PART_COST.down(*down).is_for(&scene, offer)
        })?;
        return Some(PART_COST.down(part).button(frame, 8.0));
    }
    let after = format!("{} to Level ", offer.name);
    let title = titled(&scene, TITLE, "", "Upgrade", &format!(" {after}"))
        && titled(&scene, TITLE, "Upgrade ", &offer.name, " to Level ");
    let mut costs = [COST, SALE].into_iter().filter(|_| title);
    let cost = costs.find(|cost| cost.is_for(&scene, offer))?;
    Some(cost.button(frame, 15.0))
}

/// Whether a goblin is among those who are free. He wants gems. Also with a window over the list.
pub fn has_goblin(frame: &Frame, list: List) -> bool {
    // Darker with a window over it, so only how the colors compare counts. It's more yellow than
    // the green of buttons and badges.
    let is_green = |[r, g, b]: [u8; 3]| {
        let [r, g, b] = [r, g, b].map(f64::from);
        g > 60.0 && g > r * 1.03 && r > g * 0.75 && b < g * 0.55
    };
    share(frame, right(list.middle(), FACE), 11.0, is_green) > GREEN
}

/// Whether the game celebrates that this equipment was upgraded.
pub fn is_celebrated(frame: &Frame, lettering: &Lettering, offer: &Offer) -> bool {
    let (text, place, size) = CELEBRATED;
    let text = format!("{}{}", offer.name, text.trim_end());
    let title = Text::at("", place, size).off(6.0, 3.0);
    titled(&Scene::new(frame, lettering), title, "", &text, " ")
}

/// Whether the window shows that this upgrade runs now. The laboratory's stays open for a while.
pub fn is_started(frame: &Frame, lettering: &Lettering, offer: &Offer) -> bool {
    let title = format!("Upgrading {}", offer.name);
    titled(
        &Scene::new(frame, lettering),
        TITLE.off(4.0, 3.0),
        "",
        &title,
        " to Level ",
    )
}

/// Whether a goblin offers to do an upgrade for gems, because nobody else is free. The list counts
/// it as free, too.
pub fn wants_gems(frame: &Frame, lettering: &Lettering) -> bool {
    Scene::new(frame, lettering).shows(&GOBLIN)
}

/// Where to tap to upgrade the Town Hall anyway, if the game recommends other upgrades first.
pub fn anyway(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let button = scene.find(&ANYWAY)?;
    scene.shows(&BEFORE).then_some(button.at)
}

/// The same for equipment, which costs up to three kinds of ore. So it's only the name that
/// has to be right, and this window never takes anything else.
pub fn confirm_equipment(
    frame: &Frame,
    lettering: &Lettering,
    offer: &Offer,
) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let start = format!("Upgrade {} to", offer.name);
    let title = titled(&scene, TITLE.off(4.0, 3.0), "", &start, " Level ");
    let (x, y) = scene.find(&WORN_CONFIRM)?.at;
    title.then_some((x, y + 17.0 * scene.unit))
}

/// The same for the Builder Base. Its windows only name some things, so there it's
/// the title and the price, which is the one that was tapped.
pub fn confirm_builder(frame: &Frame, lettering: &Lettering, offer: &Offer) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let window = WINDOWS.iter().find(|window| {
        titled(&scene, window.title, "", "Upgrade to level", " ")
            && window.cost.is_for(&scene, offer)
    })?;
    Some(window.cost.button(frame, 6.0))
}

/// Where to tap to upgrade what's selected, while the list is open. Walls need
/// it, for everything else the window comes by itself.
pub fn button(frame: &Frame, lettering: &Lettering, paid: Resource) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let (text, size) = BUTTON;
    // There can be one for gold and one for elixir, and one for more walls.
    let mut all = scene.all(text, size, BUTTONS, FIT).into_iter();
    all.find_map(|found| {
        let text = scene.place(found.at);
        let resource = color(frame, text.plus(BUTTON_RESOURCE.0, BUTTON_RESOURCE.1));
        let same = Resource::of(resource) == Some(paid);
        same.then(|| text.plus(0.0, BUTTON_MIDDLE).on(frame))
    })
}

/// Where to tap to take something out that's owned already but stands nowhere, like a building
/// that didn't fit into a new layout. The game shows it at home.
pub fn unplaced(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    scene.shows(&UNPLACED).then(|| UNPLACED_ITEM.on(frame))
}

/// Where to tap to place a new building, or to give up on it. The game looks
/// for a free place itself. `None` if there's no new building, or no place.
pub fn place(frame: &Frame) -> Option<((f64, f64), (f64, f64))> {
    // The buttons grow with the zoom.
    let zooms = (0..ZOOMS).map(|i| ZOOM.powi(i));
    let found = zooms.filter_map(|zoom| place_at(frame, zoom, is_green));
    let (_, place) = found.max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(place)
}

/// The same with the village zoomed out, for something that stands where it can't stay: then the
/// button to place it is gray.
pub fn misplaced(frame: &Frame) -> Option<((f64, f64), (f64, f64))> {
    let gray = |[r, g, b]: [i32; 3]| r > 130 && (r - g).abs() < 12 && (g - b).abs() < 12;
    let zooms = (0..OUT).map(|i| ZOOM.powi(i));
    let found = zooms.filter_map(|zoom| place_at(frame, zoom, gray));
    let (_, place) = found.max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(place)
}

fn is_green([r, g, b]: [i32; 3]) -> bool {
    g > 150 && g > b + 80 && g > r
}

type Buttons = ((f64, f64), (f64, f64));

/// The same for one zoom, and how much of the buttons fits.
fn place_at(frame: &Frame, zoom: f64, yes: fn([i32; 3]) -> bool) -> Option<(f64, Buttons)> {
    let scale = frame.height as f64 / UNITS * zoom;
    let (side, apart) = (SIDE * scale, APART * scale);
    let (side, apart) = (side.round() as usize, apart.round() as usize);
    let around = |x: usize, y: usize, is: fn([i32; 3]) -> bool| {
        let near = side * 3 / 4;
        [y - near, y, y + near]
            .into_iter()
            .flat_map(|y| [(x - side, y), (x + side, y)])
            .chain([(x, y - side), (x, y + side)])
            .all(|(x, y)| is(frame.pixel(x, y).map(i32::from)))
    };
    let red = |[r, g, b]: [i32; 3]| r > 150 && r > g + 80 && r > b + 80;
    let mut found = Vec::new();
    for y in side..frame.height - side {
        for x in side..frame.width - side - apart {
            let white = frame.pixel(x, y).iter().all(|v| *v > 220);
            if white && around(x, y, red) && around(x + apart, y, yes) {
                found.push((x as f64, y as f64));
            }
        }
    }
    // A few places around the middle all match.
    let n = found.len() as f64;
    let (x, y) = found.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    let place = ((x / n + apart as f64, y / n), (x / n, y / n));
    (n > 0.0).then_some((n / (scale * scale), place))
}

/// Where a column has a row's color for a row's height, and whether it's blue, which is for new
/// buildings.
fn runs(frame: &Frame, column: f64, high: f64) -> Vec<(f64, bool)> {
    let unit = frame.height as f64 / UNITS;
    let (x, _) = right(column, 0.0).on(frame);
    let kind = |y: usize| {
        let [r, g, b] = frame.pixel(x as usize, y).map(i32::from);
        if b > r + 60 && g > r {
            Some(true)
        } else if r > 95 && r > b + 25 {
            Some(false)
        } else {
            None
        }
    };
    let mut out = Vec::new();
    let mut run: Option<(usize, bool)> = None;
    for y in (40.0 * unit) as usize..=(575.0 * unit) as usize {
        let now = kind(y);
        if let Some((top, new)) = run
            && now != Some(new)
        {
            if ((y - top) as f64 / unit - high).abs() < 2.0 {
                out.push((top as f64 / unit, new));
            }
            run = None;
        }
        if run.is_none() {
            run = now.map(|new| (y, new));
        }
    }
    out
}

/// The longest name that fits, because "Wall" also fits a "Wall Breaker". Its last word has to
/// fit by itself, because most of a "Wall Breaker Squad" is there, too. And it has to fit about as
/// well as the best one, because a "Golem" is most of a "Golemite".
fn name<'a>(
    scene: &Scene<'_>,
    names: &'a [String],
    start: Place,
    size: f64,
    fit: f32,
) -> Option<&'a String> {
    let place = Text::at("", start, size).starts().off(1.8, 1.8).fit(fit);
    let fit = |name: &'a String| {
        let last = name.rfind(' ').map_or(0, |space| space + 1);
        let before = scene.wide(&place.says(&name[..last]));
        let end = place.says(&name[last..]).plus(before, 0.0);
        let whole = scene.find(&place.says(name))?;
        (last == 0 || scene.shows(&end)).then_some((whole.fit, name))
    };
    let all: Vec<(f32, &String)> = names.iter().filter_map(fit).collect();
    let best = all.iter().map(|(fit, _)| *fit).fold(0.0, f32::max);
    let good = all.into_iter().filter(|(fit, _)| *fit > best - NEARLY);
    good.map(|(_, name)| name).max_by_key(|name| name.len())
}
