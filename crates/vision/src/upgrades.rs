//! The list of upgrades on the right of the screen, the window that asks to
//! confirm one, and the buttons over a new building.

use coc_game::Frame;

use crate::bubbles::Resource;
use crate::lettering::{Lettering, UNITS, gray};
use crate::numbers::Field;
use crate::plane::Plane;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// Everything here is in units. The list is at the screen's right edge, so its
/// distances are from there: a column every row fills, where names start, where
/// prices end, and the middles of the resource and of the row.
const COLUMN: f64 = 255.0;
const NAME: f64 = 252.9;
const PRICE: f64 = 25.1;
const RESOURCE: f64 = 15.7;
const MIDDLE: f64 = 150.0;
/// A row's height. Cut off ones are lower.
const ROW: f64 = 43.5;
/// The lines a name and a price stand on, below the row's top.
const LINES: (f64, f64) = (16.2, 31.6);
const TEXT: f64 = 10.1;
/// The same for rows of equipment: the column, where names start and their sizes, because long
/// ones are smaller. Then the hero's picture: its left side and how wide it is.
const WORN_COLUMN: f64 = 223.0;
const WORN_TEXT: [f64; 3] = [TEXT, 9.6, 9.1];
const WORN_NAME: f64 = 220.4;
/// Where the first price ends, its line and size, if there are three, two or one.
const ORE: [(f64, f64, f64); 3] = [(30.0, 10.6, 8.6), (27.5, 15.2, 9.8), (27.0, 31.8, 10.0)];
const HERO: (f64, f64) = (290.0, 22.0);
/// The Town Hall's row is taller. A column that's free in it, how much lower it
/// starts there than the row, its height there, where the name starts and the
/// lines.
const TALL_COLUMN: f64 = 7.1;
const TALL: (f64, f64) = (2.7, 60.0);
const TALL_NAME: f64 = 227.6;
const TALL_LINES: (f64, f64) = (27.6, 44.4);
/// The button to upgrade what's selected: its text's size, and from the text's
/// middle to its resource and to the button's middle.
const BUTTON: f64 = 12.8;
const BUTTON_RESOURCE: (f64, f64) = (39.0, -68.4);
const BUTTON_MIDDLE: f64 = -34.0;
/// The line the numbers under the tabs stand on.
const FREE: f64 = 618.0;
/// The buttons over a new building: how far a square's middle is from where its
/// color can be seen on all sides, and from the other one's.
const SIDE: f64 = 7.1;
const APART: f64 = 31.6;
/// How much larger they get from one zoom to the next one that's tried, and how
/// many are, up to about four times.
const ZOOM: f64 = 1.06;
const ZOOMS: i32 = 24;
/// The confirmation's title: its line and size, and the price's middle, line
/// and size. The window is in the screen's middle, distances are from there.
const TITLE: (f64, f64) = (52.9, 21.2);
const COST: (f64, f64, f64) = (211.2, 574.7, 14.7);
const COST_RESOURCE: (f64, f64) = (296.0, 573.0);
/// The middle, line and size of what confirms equipment, and of a selected wall's name.
const WORN_CONFIRM: (f64, f64, f64) = (320.8, 541.3, 14.0);
const WALL: (f64, f64, f64) = (-153.8, 377.8, 22.0);

/// The Builder Base's windows to confirm an upgrade: for buildings, heroes and troops.
/// Middles are from the screen's, then follow lines and sizes.
struct Window {
    title: (f64, f64, f64),
    price: (f64, f64, f64),
    resource: (f64, f64),
}

const WINDOWS: [Window; 3] = [
    Window {
        title: (-28.9, 52.7, 25.4),
        price: (-23.6, 565.8, 18.8),
        resource: (79.1, 558.2),
    },
    Window {
        title: (-2.7, 45.9, 18.8),
        price: (280.0, 572.0, 16.1),
        resource: (367.1, 565.3),
    },
    Window {
        title: (-5.3, 51.9, 18.4),
        price: (259.6, 561.5, 16.4),
        resource: (344.0, 553.8),
    },
];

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
        }
    }

    pub fn is_army(self) -> bool {
        matches!(self, Self::Army | Self::BuilderArmy)
    }

    /// Whether it's the Builder Base's.
    pub fn is_builder(self) -> bool {
        matches!(self, Self::BuilderBuildings | Self::BuilderArmy)
    }

    /// Where to tap to open it, in pixels.
    pub fn tab(self, frame: &Frame) -> (f64, f64) {
        let unit = frame.height as f64 / UNITS;
        (frame.width as f64 - self.middle() * unit, 597.0 * unit)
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
    let (w, h) = (frame.width as f64, frame.height as f64);
    let unit = h / UNITS;
    let gray = gray(frame);
    let mut out = Vec::new();
    for Row { top, new, tall } in rows(frame) {
        let (start, lines) = if tall {
            (TALL_NAME, TALL_LINES)
        } else {
            (NAME, LINES)
        };
        let (x, y) = (w - start * unit, top + lines.0 * unit);
        let Some(name) = name(&gray, lettering, names, (x, y), TEXT) else {
            continue;
        };
        let line = top + lines.1 * unit;
        let field = Field {
            x: w / unit - PRICE,
            baseline: line / unit,
            size: TEXT,
            from_right: true,
        };
        // Walls that come with a Town Hall cost nothing, and have no picture there.
        let end = w - PRICE * unit;
        let word = lettering.draw(
            "FREE",
            end - lettering.width("FREE") * TEXT * unit,
            line,
            TEXT * unit,
            unit,
        );
        let free = word.best(&gray, (-3, -2), (3, 2)).0 > FIT;
        let middle = (line - 0.36 * TEXT * unit) as usize;
        let paid = resource(pixel(frame, (w - RESOURCE * unit) as usize, middle));
        let (price, resource) = if free {
            (0, Resource::Gold)
        } else if let (Some(price), Some(resource)) = (lettering.number(&gray, field), paid) {
            (price, resource)
        } else {
            continue;
        };
        // The digits are white or red.
        let left = (w - (PRICE + 20.0) * unit) as usize;
        let right = (w - PRICE * unit) as usize;
        let high = (0.8 * TEXT * unit) as usize;
        let white = (line as usize - high..line as usize)
            .flat_map(|y| (left..right).map(move |x| (x, y)))
            .filter(|(x, y)| pixel(frame, *x, *y).iter().all(|v| *v > 225))
            .count();
        out.push(Offer {
            name: name.clone(),
            price,
            resource,
            new,
            spare: false,
            affordable: free || white as f64 > 10.0 * unit * unit,
            at: (w - MIDDLE * unit, top + ROW / 2.0 * unit),
        });
    }
    out
}

/// The same for equipment. Its price is its first kind of ore, and the others only count for
/// whether there's enough.
pub fn read_equipment(frame: &Frame, lettering: &Lettering, names: &[String]) -> Vec<Offer> {
    let (w, unit) = (frame.width as f64, frame.height as f64 / UNITS);
    let gray = gray(frame);
    let offer = |(top, _): (f64, bool)| {
        let line = top + LINES.0 * unit;
        let x = w - WORN_NAME * unit;
        let mut sizes = WORN_TEXT.iter();
        let name = sizes.find_map(|size| name(&gray, lettering, names, (x, line), *size))?;
        let price = |(end, line, size): &(f64, f64, f64)| {
            let field = Field {
                x: w / unit - end,
                baseline: top / unit + line,
                size: *size,
                from_right: true,
            };
            lettering.number(&gray, field)
        };
        let price = ORE.iter().find_map(price)?;
        let area = |right: f64, wide: f64| {
            let (left, wide) = ((w - right * unit) as usize, (wide * unit) as usize);
            let (top, high) = (top as usize, (ROW * unit) as usize);
            (top..top + high)
                .flat_map(move |y| (left..left + wide).map(move |x| pixel(frame, x, y)))
        };
        let is_red = |[r, g, b]: &[u8; 3]| *r > 200 && *g < 130 && *b < 130;
        let red = area(PRICE + 45.0, 45.0).filter(is_red).count();
        // The hero beside it is gray.
        let colored = |[r, g, b]: &[u8; 3]| r.max(g).max(b) - r.min(g).min(b) > 40;
        let hero = area(HERO.0, HERO.1);
        let (all, colored) = hero.fold((0, 0), |(all, some), color| {
            (all + 1, some + usize::from(colored(&color)))
        });
        Some(Offer {
            name: name.clone(),
            price,
            resource: Resource::Ore,
            new: false,
            spare: colored * 2 < all,
            affordable: (red as f64) < 5.0 * unit * unit,
            at: (w - MIDDLE * unit, top + ROW / 2.0 * unit),
        })
    };
    runs(frame, WORN_COLUMN, ROW).filter_map(offer).collect()
}

/// How many builders or laboratories are free, while the lists are open.
pub fn free(frame: &Frame, lettering: &Lettering, list: List) -> Option<u32> {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    let middle = frame.width as f64 - list.middle() * unit;
    let mut best = (FIT, None);
    for all in 1..=7 {
        for free in 0..=all {
            let text = format!("{free}/{all}");
            let x = middle - lettering.width(&text) * TEXT * unit / 2.0;
            let shape = lettering.draw(&text, x, FREE * unit, TEXT * unit, unit);
            let fit = shape.best(&gray, (-2, -2), (2, 2)).0;
            if fit > best.0 {
                best = (fit, Some(free));
            }
        }
    }
    best.1
}

/// Where to tap to confirm an upgrade. `None` unless the window asks for just
/// this one, for the same price.
pub fn confirm(frame: &Frame, lettering: &Lettering, offer: &Offer) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let middle = frame.width as f64 / 2.0;
    let gray = gray(frame);
    let fits = |text: &str, x: f64, line: f64, size: f64| {
        let shape = lettering.draw(text, x, line * unit, size * unit, unit);
        shape.best(&gray, (-3, -3), (3, 3)).0 > FIT
    };
    let (line, size) = TITLE;
    // The title is centered, so where it starts depends on how long it is.
    let start = format!("Upgrade {} to ", offer.name);
    let title = [2, 10].iter().any(|level| {
        let whole = lettering.width(&format!("{start}Level {level}?"));
        let x = middle - whole * size * unit / 2.0;
        let name = x + lettering.width("Upgrade ") * size * unit;
        fits("Upgrade", x, line, size) && fits(&offer.name, name, line, size)
    });
    let (x, line, size) = COST;
    let price = spaced(offer.price);
    // Read, not compared, because 300 looks a lot like 800.
    let field = Field {
        x: middle / unit + x - lettering.width(&price) * size / 2.0,
        baseline: line,
        size,
        from_right: false,
    };
    let price = lettering.number(&gray, field) == Some(offer.price);
    let paid = (middle + COST_RESOURCE.0 * unit, COST_RESOURCE.1 * unit);
    let same = resource(pixel(frame, paid.0 as usize, paid.1 as usize)) == Some(offer.resource);
    (title && same && price).then_some((middle + x * unit, (line - 15.0) * unit))
}

/// The same for equipment, which costs up to three kinds of ore. So it's only the name that
/// has to be right, and this window never takes anything else.
pub fn confirm_equipment(
    frame: &Frame,
    lettering: &Lettering,
    offer: &Offer,
) -> Option<(f64, f64)> {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let middle = frame.width as f64 / 2.0;
    let fits = |text: &str, x: f64, (line, size): (f64, f64)| {
        let shape = lettering.draw(text, x, line * unit, size * unit, unit);
        shape.best(&gray, (-4, -3), (4, 3)).0 > FIT
    };
    let start = format!("Upgrade {} to ", offer.name);
    let title = [2, 10].iter().any(|level| {
        let whole = lettering.width(&format!("{start}Level {level}?"));
        let x = middle - whole * TITLE.1 * unit / 2.0;
        fits(start.trim_end(), x, TITLE)
    });
    let (x, line, size) = WORN_CONFIRM;
    let half = lettering.width("Confirm") * size / 2.0;
    let confirm = fits("Confirm", middle + (x - half) * unit, (line, size));
    (title && confirm).then_some((middle + x * unit, (line + 12.0) * unit))
}

/// The level of the wall that's selected, while the list is open.
pub fn wall_level(frame: &Frame, lettering: &Lettering) -> Option<u32> {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let (x, line, size) = WALL;
    let middle = frame.width as f64 / 2.0 + x * unit;
    let fits = (1..=30).map(|level| {
        let text = format!("Wall (Level {level})");
        let x = middle - lettering.width(&text) * size * unit / 2.0;
        let shape = lettering.draw(&text, x, line * unit, size * unit, unit);
        (shape.best(&gray, (-3, -3), (3, 3)).0, level)
    });
    let (fit, level) = fits.max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > FIT).then_some(level)
}

/// The same for the Builder Base. Its windows only name some things, so there it's
/// the title and the price, which is the one that was tapped.
pub fn confirm_builder(frame: &Frame, lettering: &Lettering, offer: &Offer) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let middle = frame.width as f64 / 2.0;
    let gray = gray(frame);
    WINDOWS.iter().find_map(|window| {
        let (x, line, size) = window.title;
        let start = "Upgrade to level ";
        let title = [1, 2, 10].iter().any(|level| {
            let whole = lettering.width(&format!("{start}{level}?"));
            let left = middle + (x - whole * size / 2.0) * unit;
            let shape = lettering.draw(start.trim(), left, line * unit, size * unit, unit);
            shape.best(&gray, (-5, -3), (5, 3)).0 > FIT
        });
        let (x, line, size) = window.price;
        let field = Field {
            x: middle / unit + x - lettering.width(&spaced(offer.price)) * size / 2.0,
            baseline: line,
            size,
            from_right: false,
        };
        let price = lettering.number(&gray, field) == Some(offer.price);
        let paid = pixel(
            frame,
            (middle + window.resource.0 * unit) as usize,
            (window.resource.1 * unit) as usize,
        );
        let same = resource(paid) == Some(offer.resource);
        (title && price && same).then_some((middle + x * unit, (line - 6.0) * unit))
    })
}

/// Where to tap to upgrade what's selected, while the list is open. Walls need
/// it, for everything else the window comes by itself.
pub fn button(frame: &Frame, lettering: &Lettering, offer: &Offer) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    let text = lettering.draw("Upgrade", 0.0, 0.0, BUTTON * unit, unit);
    let half = lettering.width("Upgrade") * BUTTON * unit / 2.0;
    // There can be one for gold and one for elixir, and one for more walls, so
    // the lower part of the village is searched bit by bit.
    let step = (40.0 * unit) as i64;
    let right = (frame.width as f64 - 340.0 * unit - 2.0 * half) as i64;
    let (top, bottom) = ((400.0 * unit) as i64, (632.0 * unit) as i64);
    let left = (10.0 * unit) as i64;
    for y in (top..bottom).step_by(step as usize) {
        for x in (left..right).step_by(step as usize) {
            let to = ((x + step).min(right), (y + step).min(bottom));
            let (fit, u, v) = text.best(&gray, (x, y), to);
            if fit < FIT {
                continue;
            }
            let (middle, line) = (u as f64 + half, v as f64);
            let paid = (
                (middle + BUTTON_RESOURCE.0 * unit) as usize,
                (line + BUTTON_RESOURCE.1 * unit) as usize,
            );
            if resource(pixel(frame, paid.0, paid.1)) == Some(offer.resource) {
                return Some((middle, line + BUTTON_MIDDLE * unit));
            }
        }
    }
    None
}

/// Where to tap to place a new building, or to give up on it. The game looks
/// for a free place itself. `None` if there's no new building, or no place.
pub fn place(frame: &Frame) -> Option<((f64, f64), (f64, f64))> {
    // The buttons grow with the zoom.
    let zooms = (0..ZOOMS).map(|i| ZOOM.powi(i));
    let found = zooms.filter_map(|zoom| place_at(frame, zoom));
    let (_, place) = found.max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(place)
}

type Buttons = ((f64, f64), (f64, f64));

/// The same for one zoom, and how much of the buttons fits.
fn place_at(frame: &Frame, zoom: f64) -> Option<(f64, Buttons)> {
    let scale = frame.height as f64 / UNITS * zoom;
    let (side, apart) = (SIDE * scale, APART * scale);
    let (side, apart) = (side.round() as usize, apart.round() as usize);
    let around = |x: usize, y: usize, is: fn([i32; 3]) -> bool| {
        let near = side * 3 / 4;
        [y - near, y, y + near]
            .into_iter()
            .flat_map(|y| [(x - side, y), (x + side, y)])
            .chain([(x, y - side), (x, y + side)])
            .all(|(x, y)| is(pixel(frame, x, y).map(i32::from)))
    };
    let red = |[r, g, b]: [i32; 3]| r > 150 && r > g + 80 && r > b + 80;
    let green = |[r, g, b]: [i32; 3]| g > 150 && g > b + 80 && g > r;
    let mut found = Vec::new();
    for y in side..frame.height - side {
        for x in side..frame.width - side - apart {
            let white = pixel(frame, x, y).iter().all(|v| *v > 220);
            if white && around(x, y, red) && around(x + apart, y, green) {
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

/// The game's way to write numbers.
pub(crate) fn spaced(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

pub(crate) fn pixel(frame: &Frame, x: usize, y: usize) -> [u8; 3] {
    let at = (y * frame.width + x) * 3;
    [0, 1, 2].map(|i| frame.pixels[at + i])
}

pub(crate) fn resource(color: [u8; 3]) -> Option<Resource> {
    let [r, g, b] = color.map(i32::from);
    // Also where light falls on the drop, which is violet in the Builder Base.
    if r > 130 && b > 200 && b > g + 60 {
        Some(Resource::Elixir)
    } else if r > 200 && g > 150 && b < 100 {
        Some(Resource::Gold)
    } else if g > 200 && g > r && b < 180 {
        Some(Resource::Gems)
    } else if r < 100 && g < 90 && b < 110 && b >= g {
        Some(Resource::DarkElixir)
    } else {
        None
    }
}

/// A complete row in the list.
struct Row {
    /// In pixels.
    top: f64,
    /// Whether it's blue, which is for new buildings.
    new: bool,
    /// The Town Hall's.
    tall: bool,
}

fn rows(frame: &Frame) -> Vec<Row> {
    let row = |tall, lower| {
        move |(top, new)| Row {
            top: top - lower,
            new,
            tall,
        }
    };
    let lower = TALL.0 * frame.height as f64 / UNITS;
    let mut out: Vec<Row> = runs(frame, COLUMN, ROW).map(row(false, 0.0)).collect();
    out.extend(runs(frame, TALL_COLUMN, TALL.1).map(row(true, lower)));
    out
}

/// Where a column has a row's color for a row's height, and whether it's blue.
fn runs(frame: &Frame, column: f64, high: f64) -> impl Iterator<Item = (f64, bool)> {
    let unit = frame.height as f64 / UNITS;
    let x = (frame.width as f64 - column * unit) as usize;
    let kind = |y: usize| {
        let [r, g, b] = pixel(frame, x, y).map(i32::from);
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
            let height = (y - top) as f64 / unit;
            if (height - high).abs() < 2.0 {
                out.push((top as f64, new));
            }
            run = None;
        }
        if run.is_none() {
            run = now.map(|new| (y, new));
        }
    }
    out.into_iter()
}

/// The longest name that fits, because "Wall" also fits a "Wall Breaker".
fn name<'a>(
    gray: &Plane,
    lettering: &Lettering,
    names: &'a [String],
    (x, y): (f64, f64),
    size: f64,
) -> Option<&'a String> {
    let unit = gray.height as f64 / UNITS;
    let fits = |name: &&String| {
        let shape = lettering.draw(name, x, y, size * unit, unit);
        shape.best(gray, (-2, -2), (2, 2)).0 > FIT
    };
    names.iter().filter(fits).max_by_key(|name| name.len())
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_have_gaps_between_thousands() {
        assert_eq!(super::spaced(300), "300");
        assert_eq!(super::spaced(2000), "2 000");
        assert_eq!(super::spaced(12_345_678), "12 345 678");
    }
}
