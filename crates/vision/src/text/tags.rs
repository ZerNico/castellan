//! Where a hero is, from the tag above it: its level in white on a dark plate and
//! its health bar to the right. It's there in Rage and, faint, over one that's
//! invisible, when the model takes the hero for something else.

use crate::pixels::plane::Plane;
use crate::text::lettering::{Lettering, UNITS};

/// The size of the level's letters in units, and how much larger a tag is in Rage.
const SIZE: f64 = 8.1;
const LARGER: [f64; 2] = [1.0, 1.25];
/// Letters this small look different between two pixels.
const BETWEEN: [f64; 3] = [0.0, 0.33, 0.66];
/// Units from the middle of the level to the bar's left end, and how long the bar is.
const BAR: (f64, f64) = (8.0, 32.0);
/// The least a level has to look like this one.
const LEAST: f32 = 0.8;
/// How much of the bar has to be there. Effects can cover some.
const SMOOTH: f64 = 0.75;
/// Neighbors on a bar differ at most this much in brightness.
const STEP: f32 = 14.0;
/// How much brighter its start is at least than the plate in front of it.
const BRIGHTER: f32 = 12.0;

/// Where a tag is, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag {
    /// The middle of the bar, which is above the middle of the hero.
    pub x: f64,
    pub y: f64,
    /// How well the level fits, 1 is perfect.
    pub fit: f32,
}

impl Lettering {
    /// The tags with a level, in the font of signs, whose bars have their middle between two corners.
    pub fn tags(&self, gray: &Plane, level: u32, from: (f64, f64), to: (f64, f64)) -> Vec<Tag> {
        let unit = gray.height as f64 / UNITS;
        let text = level.to_string();
        let bars = Bars::new(gray);
        let mut all: Vec<Tag> = Vec::new();
        for (larger, off) in LARGER.iter().flat_map(|l| BETWEEN.map(|off| (l, off))) {
            let size = SIZE * unit * larger;
            let wide: f64 = text.chars().map(|c| self.advance(c)).sum::<f64>() * size;
            // Drawn around the origin, on the line through the middle of the bar.
            let shape = self.draw(&text, off - wide / 2.0, size * 0.38, size, unit);
            let along = (BAR.0 + BAR.1 / 2.0) * unit * larger;
            let corner = |(x, y): (f64, f64)| ((x - along) as i64, y as i64);
            // Looking for the bar first is much faster than comparing letters everywhere.
            let start = (BAR.0 * unit * larger) as i64;
            let long = (BAR.1 * unit * larger) as i64;
            let bar = |u, v| bars.at(gray, u + start, v, long);
            for (fit, u, v) in shape.places(gray, corner(from), corner(to), LEAST, bar) {
                let tag = Tag {
                    x: u as f64 + along,
                    y: v as f64,
                    fit,
                };
                let near = |o: &Tag| (o.x - tag.x).hypot(o.y - tag.y) < size;
                match all.iter_mut().find(|o| near(o)) {
                    Some(other) if other.fit < fit => *other = tag,
                    Some(_) => {}
                    None => all.push(tag),
                }
            }
        }
        all.sort_by(|a, b| b.fit.total_cmp(&a.fit));
        all
    }
}

/// Finds health bars: lines that hardly change.
struct Bars {
    /// How many pixels of its row up to each one are as bright as their neighbor.
    same: Vec<u16>,
}

impl Bars {
    fn new(gray: &Plane) -> Self {
        let rows = gray.values.chunks_exact(gray.width);
        let same = rows.flat_map(|row| {
            let next = row.iter().skip(1).chain(row.last());
            row.iter().zip(next).scan(0, |sum, (a, b)| {
                *sum += u16::from((a - b).abs() < STEP);
                Some(*sum)
            })
        });
        Self {
            same: same.collect(),
        }
    }

    /// Whether a bar can start at a place.
    fn at(&self, gray: &Plane, x: i64, y: i64, long: i64) -> bool {
        let (w, h) = (gray.width as i64, gray.height as i64);
        if x < 3 || y < 0 || y >= h || x + long >= w {
            return false;
        }
        let at = (y * w + x) as usize;
        let same = f64::from(self.same[at + long as usize] - self.same[at]);
        let plate = gray.values[at - 3].min(gray.values[at - 2]);
        same >= SMOOTH * long as f64 && gray.values[at + 3] - plate > BRIGHTER
    }
}
