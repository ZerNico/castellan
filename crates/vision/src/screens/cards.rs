//! The cards at the bottom during an attack: where they are, what kind of unit
//! they have and how many are left.

use coc_game::Frame;

use crate::pixels::plane::Plane;
use crate::text::lettering::{Lettering, UNITS, gray};
use crate::text::numbers::Field;

/// Where a row of pixels crosses the top of every card, below its edge, as a
/// part of the screen's height.
const ROW: f64 = 0.845;
/// The same for the rim at the bottom, and for the one of a selected card, whose frame is white
/// where the others' rim is. Then both for the Clan Castle's own card, which is a bit higher.
const RIMS: [f64; 4] = [0.984, 0.987, 0.9785, 0.981];
/// Where the frame of a selected card is white: on others, and on that one.
const FRAMES: [f64; 2] = [RIMS[0], 0.9775];
/// Units from a card to the next, and its own width.
pub const PITCH: f64 = 86.3;
pub const WIDTH: f64 = 78.0;
/// Something written on a card: how far it is from the card's left edge, the line it stands on
/// and its size.
struct Print {
    x: f64,
    line: f64,
    size: f64,
}

const fn print(x: f64, line: f64, size: f64) -> Print {
    Print { x, line, size }
}

/// Where the count ends: on a card, on the selected one, which is larger, on one that's growing,
/// and on one that bounces because a troop was just placed.
const COUNTS: [Print; 4] = [
    print(72.3, 545.7, 15.0),
    print(74.7, 540.3, 16.35),
    print(73.6, 542.8, 15.7),
    print(77.4, 540.8, 17.15),
];
/// The middle of the level, and the highest there could be.
const LEVEL: Print = print(14.6, 617.8, 15.1);
const HIGHEST: u32 = 130;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Troop,
    /// Sieges and heroes have no count.
    Siege,
    Hero,
    Spell,
}

/// A card that can still be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    /// Its left edge in pixels.
    pub left: usize,
    pub kind: Kind,
    /// How many are left, if it can be read.
    pub count: Option<u32>,
}

impl Card {
    /// Where to tap it: left, top, width and height in pixels.
    pub fn area(&self, height: usize) -> (f64, f64, f64, f64) {
        let h = height as f64;
        // Above the arrows that some have at the bottom.
        (self.left as f64 + 0.02 * h, 0.85 * h, 0.08 * h, 0.08 * h)
    }
}

/// What scripts call the troops from the clan on their own card.
pub const CASTLE: &str = "Clan Castle";
/// Places inside of the shield on that card, from its left edge and from the top, in units.
const SHIELD: [(f64, f64); 5] = [
    (32.0, 568.9),
    (39.1, 568.9),
    (46.2, 568.9),
    (39.1, 575.6),
    (39.1, 582.2),
];
/// The arrows to choose something else: from the card's left edge and from the top, in units.
const ARROWS: (f64, f64) = (53.3, 608.9);
/// The cards to choose from are so many units above those of the bar, and look the same.
const ABOVE: f64 = 138.0;

/// Whether the card with its left edge at `left` is the Clan Castle's own, so its troops come without
/// a siege machine.
pub fn is_castle(frame: &Frame, left: usize) -> bool {
    let unit = frame.height as f64 / UNITS;
    SHIELD.iter().all(|(x, y)| {
        let x = left + (x * unit) as usize;
        let [r, g, b] = pixel(frame, x.min(frame.width - 1), (y * unit) as usize);
        r < 60.0 && (80.0..170.0).contains(&b) && b > 1.5 * g
    })
}

/// Where to tap to choose what brings the clan's troops, if a card has the arrows for that.
pub fn arrows(frame: &Frame, left: usize) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let (x, y) = (left as f64 + ARROWS.0 * unit, ARROWS.1 * unit);
    let reach = (10.0 * unit) as usize;
    let (left, top) = (x as usize - reach, y as usize - reach);
    let points = (0..2 * reach).flat_map(|dy| (0..2 * reach).map(move |dx| (left + dx, top + dy)));
    let green = |(x, y): &(usize, usize)| {
        let [r, g, b] = pixel(frame, (*x).min(frame.width - 1), *y);
        g > r + 30.0 && g > b + 60.0
    };
    let part = points.filter(green).count() as f64 / (4 * reach * reach) as f64;
    (part > 0.2).then_some((x, y))
}

/// The cards to choose from once those arrows were tapped, on a picture that has them where the bar
/// is, so everything else reads them, too. How much further up they really are, in pixels.
pub fn choice(frame: &Frame) -> (Frame, usize) {
    let up = (ABOVE * frame.height as f64 / UNITS) as usize;
    let mut moved = frame.clone();
    let row = frame.width * 3;
    moved.pixels[up * row..].copy_from_slice(&frame.pixels[..(frame.height - up) * row]);
    (moved, up)
}

/// The cards that can be used, from left to right. Those of used up units are
/// gray. One that's cut off by the screen's edge can be missing or misread.
pub fn read(frame: &Frame, lettering: &Lettering) -> Vec<Card> {
    let (w, h) = (frame.width, frame.height);
    let unit = h as f64 / UNITS;
    let top = (h as f64 * ROW) as usize;
    let rows = (h / 200).max(2);
    // Troops and spells have a colored top with their count.
    let header = |x: usize| {
        let mut sum = [0.0_f32; 3];
        for y in top..top + rows {
            for (sum, v) in sum.iter_mut().zip(pixel(frame, x, y)) {
                *sum += v / rows as f32;
            }
        }
        let [r, g, b] = sum;
        if b < 120.0 || b - r < 0.47 * b || g > 0.8 * b {
            None
        } else if g - r > 0.35 * (b - r) {
            Some(Kind::Troop)
        } else if r > g && r > 0.4 * b {
            Some(Kind::Spell)
        } else {
            None
        }
    };
    let gray = gray(frame);
    let mut out: Vec<Card> = Vec::new();
    for (left, right, kind) in runs(w, header) {
        // The count's outline cuts a top in pieces. The first one has the
        // card's edge, the others end where the card does, at most.
        let same = |card: &Card| ((right - card.left) as f64) < 1.12 * WIDTH * unit;
        if (right - left) as f64 <= 0.03 * h as f64 || out.last().is_some_and(same) {
            continue;
        }
        let count = COUNTS.iter().find_map(|count| {
            let field = Field {
                x: left as f64 / unit + count.x,
                baseline: count.line,
                size: count.size,
                from_right: true,
            };
            lettering.number(&gray, field)
        });
        out.push(Card { left, kind, count });
    }
    // The others are all picture, only their rim always looks the same.
    for (left, right, kind) in runs(w, |x| rim(frame, x)) {
        let near = |card: &Card| (card.left.abs_diff(left) as f64) < 0.6 * PITCH * unit;
        let over = |card: &Card| near(card) && card.count.is_some();
        if (right - left) as f64 > 0.8 * WIDTH * unit && !out.iter().any(over) {
            // What has a troop's color but no count next to it is just ground.
            out.retain(|card| !near(card));
            // It's round, so it starts a little after the card does.
            let left = left.saturating_sub((2.0 * unit) as usize);
            out.push(Card {
                left,
                kind,
                count: None,
            });
        }
    }
    out.sort_by_key(|card| card.left);
    out
}

/// The level on the card with its left edge at `left`. It's in the font of signs.
pub fn level(gray: &Plane, signs: &Lettering, left: usize) -> Option<u32> {
    let unit = gray.height as f64 / UNITS;
    let Print { x, line, size } = LEVEL;
    let fit = |level: u32| {
        let text = level.to_string();
        let wide: f64 = text.chars().map(|c| signs.advance(c)).sum::<f64>() * size;
        let x = left as f64 + (x - wide / 2.0) * unit;
        // Letters this small look different between two pixels.
        let ways = [0.0, 0.33, 0.66].into_iter().flat_map(|right| {
            [0.0, 0.5].map(|down| (x.floor() + right, (line * unit).floor() + down))
        });
        let fits = ways.map(|(x, y)| {
            let shape = signs.draw(&text, x, y, size * unit, unit);
            shape.best(gray, (-2, -1), (2, 1)).0
        });
        fits.fold(0.0, f32::max)
    };
    let fits = (1..=HIGHEST).map(|level| (fit(level), level));
    let best = fits.max_by(|a, b| a.0.total_cmp(&b.0));
    best.filter(|(fit, _)| *fit > 0.9).map(|(_, level)| level)
}

fn pixel(frame: &Frame, x: usize, y: usize) -> [f32; 3] {
    let at = (y * frame.width + x) * 3;
    [0, 1, 2].map(|i| f32::from(frame.pixels[at + i]))
}

/// Stretches of the same kind: from, to and what.
fn runs(w: usize, kind: impl Fn(usize) -> Option<Kind>) -> Vec<(usize, usize, Kind)> {
    let mut out: Vec<(usize, usize, Kind)> = Vec::new();
    for x in 0..w {
        let Some(kind) = kind(x) else { continue };
        match out.last_mut() {
            Some((_, to, last)) if *to == x && *last == kind => *to += 1,
            _ => out.push((x, x + 1, kind)),
        }
    }
    out
}

/// Whether a siege machine's or hero's rim is at `x`.
fn rim(frame: &Frame, x: usize) -> Option<Kind> {
    RIMS.iter().find_map(|row| {
        let [r, g, b] = pixel(frame, x, (frame.height as f64 * row) as usize);
        if !(110.0..190.0).contains(&b) {
            None
        } else if g > 0.75 * b && r < 0.55 * b {
            Some(Kind::Siege)
        } else if r >= g && r < 0.52 * b && r > 0.35 * b {
            Some(Kind::Hero)
        } else {
            None
        }
    })
}

/// A hero's health bar while fighting: its line, where it can start from the card's left edge,
/// and how long it is if it's full.
const HEALTH: f64 = 512.0;
/// A siege machine's is a bit lower.
const SIEGE_HEALTH: f64 = 516.0;
const STARTS: std::ops::Range<f64> = 0.0..14.0;
const FULL: f64 = 64.0;
/// The card of a hero that's fighting is raised, so its own rim is left of the bar. Where that
/// is, from the bar's start and between which lines, and how much of the lines has to show it.
const RAISED: (std::ops::Range<f64>, std::ops::Range<f64>) = (-8.0..-0.9, 510.3..524.4);
const RIM: f64 = 0.55;

/// A hero that's fighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Health {
    /// What's left of it, from 0 to 1.
    pub left: f64,
    /// Whether the ability can still be used. The card is gray afterwards.
    pub ready: bool,
}

/// The health of the hero or the siege machine whose card has its left edge at `left`. `None` if the
/// hero isn't fighting, or not any more.
pub fn health(frame: &Frame, left: usize, kind: Kind) -> Option<Health> {
    let line = if kind == Kind::Siege {
        SIEGE_HEALTH
    } else {
        HEALTH
    };
    let unit = frame.height as f64 / UNITS;
    let y = (line * unit) as usize;
    let at = |units: f64| left + (units * unit) as usize;
    if at(STARTS.end + FULL) >= frame.width {
        return None;
    }
    // Green, orange or red, and always strong.
    let filled = |x: &usize| {
        let [r, g, b] = pixel(frame, *x, y);
        b < 50.0 && r.max(g) > 150.0
    };
    let first = (at(STARTS.start)..at(STARTS.end)).find(filled)?;
    if !is_raised(frame, first) {
        return None;
    }
    // A pixel or two can be off.
    let goes_on = |x: &usize| (*x..(*x + 3).min(frame.width)).any(|x| filled(&x));
    let length = (first..frame.width).take_while(goes_on).count();
    // The picture below it, without the level.
    let (mut color, mut n) = (0.0, 0.0);
    for y in ((line + 12.0) * unit) as usize..((line + 60.0) * unit) as usize {
        for x in (at(8.0)..at(66.0)).step_by(3) {
            let [r, g, b] = pixel(frame, x, y);
            color += r.max(g).max(b) - r.min(g).min(b);
            n += 1.0;
        }
    }
    Some(Health {
        left: (length as f64 / (FULL * unit)).min(1.0),
        ready: color / n > 40.0,
    })
}

/// Whether there's a card's rim left of what looks like a health bar. In front of a card that
/// isn't raised there's the ground, which can have the bar's colors, too.
fn is_raised(frame: &Frame, bar: usize) -> bool {
    let unit = frame.height as f64 / UNITS;
    let (columns, lines) = RAISED;
    let x = |units: f64| (bar as f64 + units * unit).max(0.0) as usize;
    let (from, to) = (x(columns.start), x(columns.end));
    let lines = (lines.start * unit) as usize..(lines.end * unit) as usize;
    let shows = |is: fn([f32; 3]) -> bool| {
        let has = |y: &usize| (from..to).any(|x| is(pixel(frame, x, *y)));
        lines.clone().filter(has).count() as f64 > RIM * lines.len() as f64
    };
    let blue = |[r, g, b]: [f32; 3]| b > 90.0 && b > 1.35 * r && b > 1.35 * g;
    // A siege machine's.
    let cyan = |[r, g, b]: [f32; 3]| b > 110.0 && g > 0.75 * b && r < 0.55 * b;
    // Once the ability is used.
    let gray = |[r, g, b]: [f32; 3]| r < 110.0 && (b - r).abs() < 14.0 && (g - r).abs() < 14.0;
    shows(blue) || shows(cyan) || shows(gray)
}

/// Whether the card with its left edge at `left` is the selected one, which has
/// a white frame.
pub fn selected(frame: &Frame, left: usize) -> bool {
    let unit = frame.height as f64 / UNITS;
    // Some have a button to swap them over the right half.
    let (from, to) = (left + (12.0 * unit) as usize, left + (32.0 * unit) as usize);
    let is_white = |row: &f64| {
        let y = (frame.height as f64 * row) as usize;
        let white = |x: &usize| pixel(frame, *x, y).iter().all(|v| *v > 230.0);
        (from..to).filter(white).count() > (to - from) * 3 / 4
    };
    to < frame.width && FRAMES.iter().any(is_white)
}

/// How many pixels the bar was pushed to the left between two frames, or
/// `None` if they don't fit together.
pub fn pushed(before: &Frame, after: &Frame) -> Option<i32> {
    let (w, h) = (before.width as i32, before.height);
    if (after.width, after.height) != (before.width, h) {
        return None;
    }
    // Where the pictures are, without the arrows and shadows at the ends.
    let rows: Vec<usize> = (h * 88 / 100..h * 96 / 100)
        .step_by((h / 180).max(1))
        .collect();
    let end = h as i32 / 16;
    let differ = |push: i32, step: usize| {
        let (from, to) = (end.max(end - push), (w - end).min(w - end - push));
        let (mut sum, mut n) = (0.0, 0.0);
        for &y in &rows {
            for x in (from..to).step_by(step) {
                let a = pixel(after, x as usize, y);
                let b = pixel(before, (x + push) as usize, y);
                // A card that changed shouldn't count more than others.
                sum += (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>().min(120.0);
                n += 1.0;
            }
        }
        sum / n
    };
    let most = w * 8 / 10;
    let (least, push) = (-most..=most)
        .map(|push| (differ(push, 7), push))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    (least < 40.0).then_some(push)
}
