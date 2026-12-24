//! The Clan Games: the way to them, their challenges, and what one of them is about.

use coc_game::Frame;

use crate::label::Label;
use crate::lettering::{Lettering, UNITS, gray};
use crate::numbers::Field;

/// Their title in the list of events: its middle from the screen's, and its size. Then their
/// button, from there.
const ENTRY: (&str, f64, f64) = ("Clan Games", -315.0, 14.75);
const OPEN: (&str, f64, f64, f64) = ("Open", 587.7, 129.8, 12.75);

/// One of the window's tabs.
const TAB: Label = Label::at("Rewards", 174.9, 45.3, 12.75);
/// The button of what was tapped: its size, and how far up from there the title is.
const START: (&str, f64, f64) = ("Start", 15.75, 179.5);
const TRASH: (&str, f64, f64) = ("Trash", 16.0, 199.1);
const FIT: f32 = 0.78;

/// The middles of the four columns, from the screen's middle, and how far down they go.
const COLUMNS: [f64; 4] = [-81.8, 55.6, 192.9, 330.2];
const ROWS: (f64, f64) = (100.0, 480.0);
/// From a column's middle to a place in its tiles that's only green, and how high that is.
const EDGE: f64 = -44.4;
const BAR: (f64, f64) = (18.0, 32.0);
/// From the bar's middle up to the tile's, and to the edge that shows which village it is.
const TILE: f64 = 55.0;
const SIDE: (f64, f64) = (-54.2, 64.0);
/// Where the points end, from the column's middle, their line below the bar's, their size.
const POINTS: (f64, f64, f64) = (29.0, 5.3, 15.25);
/// From the middle of the button to the title's, and its size.
const TITLE: (f64, f64) = (-72.6, 14.0);
/// How well a title has to fit. The best one counts.
const TITLE_FIT: f32 = 0.6;

const GREEN: [u8; 3] = [83, 224, 82];
const HOME: [u8; 3] = [92, 145, 209];
const RUNNING: [u8; 3] = [238, 204, 68];
/// How much every part of a color can be off.
const SHADE: u8 = 12;

/// A challenge that can be started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    /// Its middle, in pixels.
    pub at: (f64, f64),
    pub points: u32,
    /// Whether it's for the home village, not for the Builder Base.
    pub home: bool,
}

fn is(color: [u8; 3], other: [u8; 3]) -> bool {
    color.iter().zip(other).all(|(a, b)| a.abs_diff(b) < SHADE)
}

/// Where to tap in the list of events to open them, if they run and are in view.
pub fn entry(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let find = |text: &str, size: f64, middle: f64, from: f64, to: f64| {
        let left = middle - lettering.width(text) * size * unit / 2.0;
        let shape = lettering.draw(text, left, 0.0, size * unit, unit);
        let (fit, _, line) = shape.best(&gray, (-3, from as i64), (3, to as i64));
        (fit > FIT).then_some(line as f64)
    };
    let (text, middle, size) = ENTRY;
    let middle = frame.width as f64 / 2.0 + middle * unit;
    let line = find(text, size, middle, ROWS.0 * unit, ROWS.1 * unit)?;
    let (text, aside, below, size) = OPEN;
    let (x, line) = (middle + aside * unit, line + below * unit);
    let line = find(text, size, x, line - 3.0, line + 3.0)?;
    Some((x, line - size * unit / 3.0))
}

/// Whether their window is open.
pub fn is_open(frame: &Frame, lettering: &Lettering) -> bool {
    TAB.find(&gray(frame), lettering).is_some()
}

/// Where the challenge is that's running. It's always the first one, and golden.
pub fn running(frame: &Frame) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let middle = frame.width as f64 / 2.0 + COLUMNS[0] * unit;
    let edge = (middle + SIDE.0 * unit) as usize;
    let rows = (ROWS.0 * unit) as usize..(ROWS.1 * unit) as usize;
    let golden: Vec<usize> = rows
        .filter(|y| is(frame.pixel(edge, *y), RUNNING))
        .collect();
    let y = golden.get(golden.len() / 2)?;
    (golden.len() as f64 > 40.0 * unit).then_some((middle, *y as f64))
}

/// The challenges in view that can be started. While one is running there are none.
pub fn tiles(frame: &Frame, lettering: &Lettering) -> Vec<Tile> {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let mut out = Vec::new();
    for column in COLUMNS {
        let middle = frame.width as f64 / 2.0 + column * unit;
        let edge = (middle + EDGE * unit) as usize;
        let rows = (ROWS.0 * unit) as usize..(ROWS.1 * unit) as usize;
        let mut top = None;
        for y in rows {
            let green = is(frame.pixel(edge, y), GREEN);
            let Some(start) = top else {
                top = green.then_some(y);
                continue;
            };
            if green {
                continue;
            }
            top = None;
            let high = (y - start) as f64 / unit;
            if high < BAR.0 || high > BAR.1 {
                continue;
            }
            let bar = (start + y) as f64 / 2.0;
            let (right, below, size) = POINTS;
            let field = Field {
                x: middle / unit + right,
                baseline: bar / unit + below,
                size,
                from_right: true,
            };
            let side = (middle + SIDE.0 * unit) as usize;
            let up = (bar - SIDE.1 * unit).max(0.0) as usize;
            if let Some(points) = lettering.number(&gray, field) {
                out.push(Tile {
                    at: (middle, bar - TILE * unit),
                    points,
                    home: is(frame.pixel(side, up), HOME),
                });
            }
        }
    }
    out
}

/// What the challenge that was tapped is called, one of `titles`, and its Start.
pub fn chosen<'a>(
    frame: &Frame,
    lettering: &Lettering,
    titles: impl Iterator<Item = &'a str>,
) -> Option<(&'a str, (f64, f64))> {
    about(frame, lettering, START, titles)
}

/// What the running challenge is called after it was tapped, one of `titles`.
pub fn run<'a>(
    frame: &Frame,
    lettering: &Lettering,
    titles: impl Iterator<Item = &'a str>,
) -> Option<&'a str> {
    about(frame, lettering, TRASH, titles).map(|(title, _)| title)
}

/// The title over a button, and where that is.
fn about<'a>(
    frame: &Frame,
    lettering: &Lettering,
    (button, high, up): (&str, f64, f64),
    titles: impl Iterator<Item = &'a str>,
) -> Option<(&'a str, (f64, f64))> {
    let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
    let half = lettering.width(button) * high * unit / 2.0;
    let shape = lettering.draw(button, 0.0, 0.0, high * unit, unit);
    let to = (
        (frame.width as f64 - 2.0 * half) as i64,
        (ROWS.1 * unit) as i64,
    );
    let (fit, left, line) = shape.best(&gray, (0, (ROWS.0 * unit) as i64), to);
    if fit < FIT {
        return None;
    }
    let (x, y) = (left as f64 + half, line as f64);
    let (aside, size) = TITLE;
    let fits = titles.map(|title| {
        let start = x + aside * unit - lettering.width(title) * size * unit / 2.0;
        let shape = lettering.draw(title, start, y - up * unit, size * unit, unit);
        (shape.best(&gray, (-5, -4), (5, 4)).0, title)
    });
    let (fit, title) = fits.max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > TITLE_FIT).then_some((title, (x, y - high * unit / 3.0)))
}
