//! Walls that are selected while the list of upgrades is open: their level, how many there
//! are, and the buttons that select more.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::numbers::Field;
use crate::plane::Plane;

/// The name of what's selected: its middle from the screen's, its lines and size, in units.
/// It's lower if there are so few buttons that they fit into one row.
const NAME: (f64, [f64; 2], f64) = (-153.8, [377.8, 434.7], 22.0);
/// Where the buttons are: left, right (from the screen's right), top and bottom.
const BUTTONS: [f64; 4] = [10.0, 340.0, 400.0, 632.0];
/// The price on the button that upgrades them: its end from the button's middle, its line, and
/// its sizes, because long ones are smaller.
const PRICE: (f64, f64, [f64; 6]) = (27.5, -29.2, [11.25, 11.0, 10.5, 10.0, 9.75, 9.5]);
/// Around a new wall, in parts of the distance between the two buttons it's placed with: how
/// far below them it stands, half a tile, and an arrow's size. It's this many tiles away.
const BELOW: f64 = 0.8;
const TILE: (f64, f64) = (0.29, 0.2175);
const ARROW: f64 = 0.3;
const ARROW_AT: f64 = 2.7;
/// How many walls to add with one drag, and which part of the screen has nothing over the
/// village then: left, top, right and bottom.
const ADDS: f64 = 10.0;
const FREE: [f64; 4] = [0.15, 0.12, 0.8, 0.6];
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;

/// How large "+1" and "+10" are.
const PLUS: f64 = 18.25;

/// A button that selects more walls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    /// Lets one choose several, starting with the one that's selected.
    Several,
    One,
    Ten,
}

/// The level of the wall that's selected.
pub fn level(frame: &Frame, lettering: &Lettering) -> Option<u32> {
    named(frame, lettering, "Wall (Level ", ")")
}

/// How many are selected, once one can choose several. They all have the same level.
pub fn count(frame: &Frame, lettering: &Lettering, level: u32) -> Option<u32> {
    named(frame, lettering, &format!("Wall (Level {level})x "), "")
}

/// The number between these two in the name of what's selected. It's read digit by digit,
/// because as a whole 51 looks a lot like 91.
fn named(frame: &Frame, lettering: &Lettering, before: &str, after: &str) -> Option<u32> {
    let (gray, unit) = (gray(frame), frame.height as f64 / UNITS);
    let (x, lines, size) = NAME;
    let width = |text: &str| lettering.width(text) * size;
    let middle = gray.width as f64 / 2.0 + x * unit;
    let fit = |text: &str, line: f64| {
        let start = middle - width(text) / 2.0 * unit;
        let shape = lettering.draw(text, start, line * unit, size * unit, unit);
        shape.best(&gray, (-2, -2), (2, 2)).0
    };
    // It's centered, so where it starts depends on the number.
    let widths = [1, 10, 100].map(|number| width(&format!("{before}{number}{after}")));
    let start = middle - widths[1] / 2.0 * unit;
    let off = ((widths[2] - widths[0]) * unit) as i64;
    lines.into_iter().find_map(|line| {
        let shape = lettering.draw(before, start, line * unit, size * unit, unit);
        let (_, moved, _) = shape.best(&gray, (-off, -2), (off, 2));
        let field = Field {
            x: (start + moved as f64) / unit + width(before),
            baseline: line,
            size,
            from_right: false,
        };
        // What follows can look like a digit, but then the whole doesn't fit.
        (1..=3).rev().find_map(|digits| {
            let number = lettering.number_of(&gray, field, digits)?;
            (fit(&format!("{before}{number}{after}"), line) > FIT).then_some(number)
        })
    })
}

/// Where to tap to select more. The game writes it in gray if there are no more.
pub fn more(frame: &Frame, lettering: &Lettering, more: More) -> Option<(f64, f64)> {
    let (gray, unit) = (gray(frame), frame.height as f64 / UNITS);
    let find = |text, size, not| button(&gray, lettering, text, size, not);
    let ten = || find("+10", PLUS, None);
    let plus = match more {
        More::Several => return find("More", 12.75, None),
        More::Ten => ten(),
        // It's also in the other one.
        More::One => find("+1", PLUS, ten()),
    };
    plus.filter(|(x, y)| {
        let half = PLUS / 2.0 * unit;
        let rows = (y - half) as usize..(y + half) as usize;
        let all =
            rows.flat_map(|y| ((x - half) as usize..(x + half) as usize).map(move |x| (x, y)));
        let green = |[r, g, b]: [u8; 3]| g > 170 && b < 70 && g > r.saturating_add(40);
        let count = all.filter(|(x, y)| green(frame.pixel(*x, *y))).count();
        count as f64 > 0.1 * PLUS * PLUS * unit * unit
    })
}

/// From where to where to drag to add more walls to a new one, the longest way there is. It
/// was placed with the buttons `yes` and `no`, and has arrows where there's room.
pub fn extend(frame: &Frame, yes: (f64, f64), no: (f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    let (w, h) = (frame.width as f64, frame.height as f64);
    let apart = (yes.0 - no.0).abs();
    let wall = (f64::midpoint(yes.0, no.0), yes.1 + BELOW * apart);
    let half = ARROW * apart / 2.0;
    let is_arrow = |(x, y): (f64, f64)| {
        let rows = (y - half).max(0.0) as usize..(y + half).min(h) as usize;
        let all = rows.flat_map(|y| {
            ((x - half).max(0.0) as usize..(x + half).min(w) as usize).map(move |x| (x, y))
        });
        let pale = |[r, g, b]: [u8; 3]| {
            r > 150 && g > 235 && g - r.min(g) > 15 && g > b.saturating_add(60)
        };
        let count = all.filter(|(x, y)| pale(frame.pixel(*x, *y))).count();
        count as f64 > 0.5 * half * half
    };
    let [left, top, right, bottom] = [FREE[0] * w, FREE[1] * h, FREE[2] * w, FREE[3] * h];
    let ways = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let ways = ways.into_iter().filter_map(|(right_or_left, down_or_up)| {
        let step = (right_or_left * TILE.0 * apart, down_or_up * TILE.1 * apart);
        let at = |tiles: f64| (wall.0 + step.0 * tiles, wall.1 + step.1 * tiles);
        let across = if step.0 > 0.0 { right } else { left };
        let down = if step.1 > 0.0 { bottom } else { top };
        let room = ((across - wall.0) / step.0).min((down - wall.1) / step.1);
        let tiles = room.min(ADDS);
        (tiles > ARROW_AT && is_arrow(at(ARROW_AT))).then(|| (tiles, at(1.0), at(tiles)))
    });
    let (_, from, to) = ways.max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((from, to))
}

/// Whether a button at this place says this price.
pub fn costs(frame: &Frame, lettering: &Lettering, button: (f64, f64), price: u32) -> bool {
    let (gray, unit) = (gray(frame), frame.height as f64 / UNITS);
    let (end, line, sizes) = PRICE;
    let (x, baseline) = (button.0 / unit + end, button.1 / unit + line);
    if price < 10_000 {
        return says(&gray, lettering, (x, baseline), sizes[0], price);
    }
    sizes.iter().any(|size| {
        let field = Field {
            x,
            baseline,
            size: *size,
            from_right: true,
        };
        lettering.number(&gray, field) == Some(price)
    })
}

/// Whether a number up to four digits ends at a place, in units, and not one that looks alike.
/// They have no gap there.
fn says(
    gray: &Plane,
    lettering: &Lettering,
    (end, line): (f64, f64),
    size: f64,
    number: u32,
) -> bool {
    let unit = gray.height as f64 / UNITS;
    let fit = |number: u32| {
        let text = number.to_string();
        let start = (end - lettering.width(&text) * size) * unit;
        let shape = lettering.draw(&text, start, line * unit, size * unit, unit);
        shape.best(gray, (-4, -4), (4, 4)).0
    };
    // Those with another first or second digit are the ones that would matter.
    let high = 10u32.pow(number.max(1).ilog10());
    let places = [high, high / 10].into_iter().filter(|place| *place > 0);
    let alike = places.flat_map(|place| {
        let without = number - number / place % 10 * place;
        (0..10).map(move |digit| without + digit * place)
    });
    let mut alike = alike.filter(|other| *other >= high && *other != number);
    let own = fit(number);
    own > FIT && alike.all(|other| fit(other) < own)
}

/// Where a button is that says this, but not close to another one.
fn button(
    gray: &Plane,
    lettering: &Lettering,
    text: &str,
    size: f64,
    not: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    let unit = gray.height as f64 / UNITS;
    let size = size * unit;
    let shape = lettering.draw(text, 0.0, 0.0, size, unit);
    let half = lettering.width(text) * size / 2.0;
    let [left, right, top, bottom] = BUTTONS.map(|v| v * unit);
    let to = (gray.width as f64 - right - 2.0 * half) as i64;
    let middle = |u: i64, v: i64| (u as f64 + half, v as f64 - size / 2.0);
    let apart = |u, v| {
        let (x, y) = middle(u, v);
        not.is_none_or(|(a, b)| (x - a).abs().max((y - b).abs()) > 2.0 * size)
    };
    let places = shape.places(
        gray,
        (left as i64, top as i64),
        (to, bottom as i64),
        FIT,
        apart,
    );
    let best = places.into_iter().max_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|(_, u, v)| middle(u, v))
}
