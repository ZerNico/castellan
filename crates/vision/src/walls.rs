//! Walls that are selected while the list of upgrades is open: their level, how many there
//! are, and the buttons that select more.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::numbers::Field;
use crate::plane::Plane;

/// The name of what's selected: its middle from the screen's, its line and size, in units.
const NAME: (f64, f64, f64) = (-153.8, 377.8, 22.0);
/// Where the buttons are: left, right (from the screen's right), top and bottom.
const BUTTONS: [f64; 4] = [10.0, 340.0, 400.0, 632.0];
/// The price on the button that upgrades them: its end from the button's middle, its line, and
/// its sizes, because long ones are smaller.
const PRICE: (f64, f64, [f64; 6]) = (27.5, -29.2, [11.5, 11.0, 10.5, 10.0, 9.75, 9.5]);
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;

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
    let (x, line, size) = NAME;
    // It's centered, so where it starts depends on the number.
    let widths = [1, 10, 100].map(|number| lettering.width(&format!("{before}{number}{after}")));
    let start = gray.width as f64 / 2.0 + (x - widths[1] * size / 2.0) * unit;
    let shape = lettering.draw(before, start, line * unit, size * unit, unit);
    let off = ((widths[2] - widths[0]) * size * unit) as i64;
    let (_, moved, _) = shape.best(&gray, (-off, -2), (off, 2));
    let field = Field {
        x: (start + moved as f64) / unit + lettering.width(before) * size,
        baseline: line,
        size,
        from_right: false,
    };
    // What follows can look like a digit, but then the whole doesn't fit.
    (1..=3).rev().find_map(|digits| {
        let number = lettering.number_of(&gray, field, digits)?;
        let whole = format!("{before}{number}{after}");
        (fit(&gray, lettering, &whole) > FIT).then_some(number)
    })
}

fn fit(gray: &Plane, lettering: &Lettering, text: &str) -> f32 {
    let unit = gray.height as f64 / UNITS;
    let (x, line, size) = NAME;
    let x = gray.width as f64 / 2.0 + (x - lettering.width(text) * size / 2.0) * unit;
    let shape = lettering.draw(text, x, line * unit, size * unit, unit);
    shape.best(gray, (-2, -2), (2, 2)).0
}

/// Where to tap to select more.
pub fn more(frame: &Frame, lettering: &Lettering, more: More) -> Option<(f64, f64)> {
    let gray = gray(frame);
    let find = |text, size, not| button(&gray, lettering, text, size, not);
    let ten = || find("+10", 18.25, None);
    match more {
        More::Several => find("More", 12.75, None),
        More::Ten => ten(),
        // It's also in the other one.
        More::One => find("+1", 18.25, ten()),
    }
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
