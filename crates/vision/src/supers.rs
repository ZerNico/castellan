//! Super troops: the sign over their building, the list of them, and a troop's page.

use coc_game::Frame;

use crate::Resource;
use crate::lettering::{Lettering, UNITS, gray};
use crate::plane::Plane;
use crate::upgrades::{pixel, resource, spaced, width};

/// The sign's size, and where it can be: left, top, right and bottom, in units. The
/// building stands in the same place in every village, but the map may have moved.
const SIGN: f64 = 11.0;
const AROUND: [f64; 4] = [100.0, 20.0, 400.0, 260.0];
/// How well it has to fit, from -1 to 1.
const SEEN: f32 = 0.78;
/// From the sign's start and line to where to tap.
const BUILDING: (f64, f64) = (15.0, 17.0);
/// Where the building usually is. With a super troop it has a timer and no sign.
const USUAL: (f64, f64) = (238.0, 171.0);
/// How well everything else has to fit.
const FIT: f32 = 0.8;
/// How many are active, over the list: where it starts from the screen's middle, its
/// line and size.
const COUNT: (f64, f64, f64) = (-403.6, 70.2, 25.5);
/// The size of names in the list, and how wide one can be before it takes two lines.
const NAME: f64 = 14.0;
const WIDEST: f64 = 178.0;
/// Where names can be in the list, from the screen's middle and from the top.
const LIST: [f64; 4] = [-430.0, 140.0, 430.0, 560.0];
/// From a name's line to the middle of its card.
const CARD: f64 = 105.0;
/// A page's title: its line and size, and how far from the middle it can start.
const TITLE: (f64, f64) = (53.3, 21.25);
const ASIDE: f64 = 300.0;
/// The button that takes dark elixir. "Activate", its price and the drop: where they
/// start from the screen's middle, their lines and sizes. A potion has one of its own,
/// further to the left.
const ACTIVATE: (f64, f64, f64) = (186.7, 540.4, 13.75);
const PRICE: (f64, f64, f64) = (176.0, 574.2, 14.5);
const DROP: (f64, f64) = (297.0, 569.0);
/// The same for the window that asks once more: its title, and its only button.
const ASKS: (f64, f64, f64) = (-64.0, 126.2, 22.25);
const ASKED: (f64, f64, f64) = (-97.8, 488.0, 25.75);
const ASKED_DROP: (f64, f64) = (48.0, 480.0);

/// Where to tap to open the list, if there's room for a super troop. `signs` is the font
/// of signs over buildings.
pub fn sign(frame: &Frame, signs: &Lettering) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let text = signs.draw("Boost", 0.0, 0.0, SIGN * unit, unit);
    let [left, top, right, bottom] = AROUND.map(|v| (v * unit) as i64);
    let (fit, u, v) = text.best(&gray(frame), (left, top), (right, bottom));
    let at = |start: i64, by: f64| start as f64 + by * unit;
    (fit > SEEN).then(|| (at(u, BUILDING.0), at(v, BUILDING.1)))
}

/// Where to tap without a sign, with the village zoomed out.
pub fn usual(frame: &Frame) -> (f64, f64) {
    let unit = frame.height as f64 / UNITS;
    (USUAL.0 * unit, USUAL.1 * unit)
}

/// How many are active, up to two. `None` if the list isn't open.
pub fn active(frame: &Frame, lettering: &Lettering) -> Option<usize> {
    let gray = gray(frame);
    let unit = frame.height as f64 / UNITS;
    let (x, line, size) = COUNT;
    let x = frame.width as f64 / 2.0 + x * unit;
    let fit = |count: usize| {
        let text = format!("{count}/2");
        let shape = lettering.draw(&text, x, line * unit, size * unit, unit);
        // The text is centered, and a 1 is narrow.
        shape.best(&gray, (-10, -3), (16, 3)).0
    };
    let best = (0..=2).map(|count| (fit(count), count));
    let (fit, count) = best.max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > FIT).then_some(count)
}

/// Where to tap a troop in the open list, if it's in view.
pub fn card(frame: &Frame, lettering: &Lettering, name: &str) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    // The first line tells enough.
    let mut line = name;
    while width(lettering, line) * NAME > WIDEST {
        line = line.rsplit_once(' ')?.0;
    }
    let text = lettering.draw(line, 0.0, 0.0, NAME * unit, unit);
    let middle = frame.width as f64 / 2.0;
    let half = width(lettering, line) * NAME * unit / 2.0;
    let [left, top, right, bottom] = LIST.map(|v| v * unit);
    let from = ((middle + left) as i64, top as i64);
    let to = ((middle + right - 2.0 * half) as i64, bottom as i64);
    let (fit, u, v) = text.best(&gray(frame), from, to);
    (fit > FIT).then_some((u as f64 + half, v as f64 + CARD * unit))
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
    let unit = frame.height as f64 / UNITS;
    let middle = frame.width as f64 / 2.0;
    let gray = gray(frame);
    let title = |name: &str| {
        let shape = lettering.draw(name, 0.0, TITLE.0 * unit, TITLE.1 * unit, unit);
        let from = middle - ASIDE * unit;
        shape.best(&gray, (from as i64, -3), (middle as i64, 3)).0
    };
    let fit = title(name);
    let others = all.iter().filter(|other| *other != name);
    if fit < FIT || others.into_iter().any(|other| title(other) > fit) {
        return None;
    }
    starts(&gray, lettering, "Activate", ACTIVATE)?;
    paid(frame, lettering, &spaced(price), PRICE, DROP)
}

/// Where to tap to confirm it, in the window that asks once more.
pub fn confirm(frame: &Frame, lettering: &Lettering, price: u32) -> Option<(f64, f64)> {
    starts(&gray(frame), lettering, "Boost?", ASKS)?;
    paid(frame, lettering, &price.to_string(), ASKED, ASKED_DROP)
}

/// Where a text starts, in pixels, if it's in its place: from the screen's middle, its
/// line and size.
fn starts(
    gray: &Plane,
    lettering: &Lettering,
    text: &str,
    (x, line, size): (f64, f64, f64),
) -> Option<f64> {
    let unit = gray.height as f64 / UNITS;
    let x = gray.width as f64 / 2.0 + x * unit;
    let shape = lettering.draw(text, x, line * unit, size * unit, unit);
    let (fit, u, _) = shape.best(gray, (-6, -3), (6, 3));
    (fit > FIT).then_some(x + u as f64)
}

/// The middle of a button with a price in dark elixir, if it's just this one.
fn paid(
    frame: &Frame,
    lettering: &Lettering,
    text: &str,
    place: (f64, f64, f64),
    drop: (f64, f64),
) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let middle = frame.width as f64 / 2.0;
    let gray = gray(frame);
    let (_, line, size) = place;
    let start = starts(&gray, lettering, text, place)?;
    let wide = width(lettering, text) * size;
    let fit = |text: &str| {
        let shape = lettering.draw(text, start, line * unit, size * unit, unit);
        shape.best(&gray, (-2, -2), (2, 2)).0
    };
    // No other digit may fit better, because 25 000 looks a lot like 28 000, and none
    // may follow, which would fit better, too.
    let own = fit(text);
    let digits = || '0'..='9';
    let is_other = text.char_indices().any(|(at, now)| {
        let others = digits().filter(|digit| now.is_ascii_digit() && *digit != now);
        let mut others = others.map(|digit| format!("{}{digit}{}", &text[..at], &text[at + 1..]));
        others.any(|other| fit(&other) >= own)
    });
    if is_other || digits().any(|digit| fit(&format!("{text}{digit}")) >= own) {
        return None;
    }
    let at = (middle + drop.0 * unit, drop.1 * unit);
    let dark = resource(pixel(frame, at.0 as usize, at.1 as usize)) == Some(Resource::DarkElixir);
    dark.then_some((start + wide / 2.0 * unit, (line - 5.0) * unit))
}
