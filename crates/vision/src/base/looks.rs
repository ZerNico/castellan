//! Which level a building has, how full a collector is, and where an Air Sweeper blows, by
//! comparing it with the game's own pictures.

use coc_game::{Building, Frame, Grid};

use crate::screens::units::Image;

/// A tile is this many pixels wide in the game's pictures.
const TILE: f64 = 55.4;
/// More than this is left over if it's none of the pictures: 0 is a perfect
/// match, 1 is no better than one flat color.
const WORST: f32 = 0.7;

/// One look of a building. The picture's origin is the top corner of its tiles.
pub struct Look {
    pub level: u32,
    /// How full collectors are in percent, the game only shows a few steps. For Air Sweepers where
    /// they blow, in degrees from the first side of the map to the second.
    pub state: u32,
    pub image: Image,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The corner of the building on the map.
    pub at: (i32, i32),
    pub level: u32,
    pub state: u32,
    /// What's left over, see `WORST`.
    pub rest: f32,
}

/// All looks of one building.
pub struct Looks {
    building: String,
    looks: Vec<Look>,
    /// How many pixels off a building may be.
    around: i32,
}

/// A picture in the base's size, only what's solid of it.
struct Small {
    /// Places from the top corner, and colors.
    pixels: Vec<(i32, i32, [f32; 3])>,
    /// How different its colors are.
    varied: f32,
}

impl Looks {
    pub fn new(building: &str, looks: Vec<Look>) -> Self {
        Self {
            building: building.into(),
            looks,
            around: 2,
        }
    }

    /// Looks for the buildings further around, which takes longer.
    pub fn around(self, pixels: i32) -> Self {
        Self {
            around: pixels,
            ..self
        }
    }

    /// Reads all of this building in a base. Those that can't be read,
    /// because something covers them, are left out.
    pub fn read(&self, frame: &Frame, grid: &Grid, buildings: &[Building]) -> Vec<Reading> {
        let own = buildings.iter().filter(|b| b.name == self.building);
        let corners: Vec<(i32, i32)> = own.map(|b| (b.a, b.b)).collect();
        let places = corners.iter();
        let places: Vec<(f64, f64)> = places
            .map(|(a, b)| grid.screen(f64::from(*a), f64::from(*b)))
            .collect();
        if places.is_empty() {
            return Vec::new();
        }
        let mut best: Vec<Option<Reading>> = vec![None; places.len()];
        for look in &self.looks {
            let small = shrink(&look.image, grid.tile / TILE);
            for ((place, at), best) in places.iter().zip(&corners).zip(&mut best) {
                let Some(rest) = compare(frame, &small, *place, self.around) else {
                    continue;
                };
                if best.is_none_or(|b| rest < b.rest) {
                    *best = Some(Reading {
                        at: *at,
                        level: look.level,
                        state: look.state,
                        rest,
                    });
                }
            }
        }
        let sure = |reading: &Reading| reading.rest < WORST;
        best.into_iter().flatten().filter(sure).collect()
    }
}

/// The least difference around a place, for how varied the picture is.
fn compare(frame: &Frame, small: &Small, (x, y): (f64, f64), around: i32) -> Option<f32> {
    let (x, y) = (x.round() as i32, y.round() as i32);
    let (w, h) = (frame.width as i32, frame.height as i32);
    let inside = |&(dx, dy, _): &(i32, i32, _)| {
        (around..w - around).contains(&(x + dx)) && (around..h - around).contains(&(y + dy))
    };
    if small.pixels.len() < 25 || !small.pixels.iter().all(inside) {
        return None;
    }
    let differ = |u: i32, v: i32| {
        let one = |(dx, dy, color): &(i32, i32, [f32; 3])| {
            let at = (((y + dy + v) * w + x + dx + u) * 3) as usize;
            let seen = &frame.pixels[at..at + 3];
            let pairs = color.iter().zip(seen);
            pairs.map(|(a, b)| (a - f32::from(*b)).powi(2)).sum::<f32>()
        };
        small.pixels.iter().map(one).sum::<f32>()
    };
    let around = (-around..=around).flat_map(|u| (-around..=around).map(move |v| (u, v)));
    let least = around.map(|(u, v)| differ(u, v)).fold(f32::MAX, f32::min);
    Some(least / (3 * small.pixels.len()) as f32 / (small.varied + 150.0))
}

fn shrink(image: &Image, scale: f64) -> Small {
    let size = |v: usize| ((v as f64 * scale).round() as usize).max(4);
    let (w, h) = (size(image.width), size(image.height));
    let columns = shares(image.width, w);
    let rows = shares(image.height, h);
    let corner = image.origin;
    let mut pixels = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, column) in columns.iter().enumerate() {
            let mut sum = [0.0_f32; 4];
            for (py, high) in row {
                for (px, wide) in column {
                    let at = (py * image.width + px) * 4;
                    let alpha = f32::from(image.rgba[at + 3]) / 255.0 * high * wide;
                    sum[3] += alpha;
                    for (sum, v) in sum.iter_mut().zip(&image.rgba[at..at + 3]) {
                        *sum += f32::from(*v) * alpha;
                    }
                }
            }
            if sum[3] > 0.92 {
                let color = [0, 1, 2].map(|i| sum[i] / sum[3]);
                let at = |v: usize, origin: f64| (v as f64 - origin * scale).round() as i32;
                pixels.push((at(x, corner.0), at(y, corner.1), color));
            }
        }
    }
    let n = pixels.len().max(1) as f32;
    let mean = [0, 1, 2].map(|i| pixels.iter().map(|p| p.2[i]).sum::<f32>() / n);
    let off = |p: &(i32, i32, [f32; 3])| (0..3).map(|i| (p.2[i] - mean[i]).powi(2)).sum::<f32>();
    let varied = pixels.iter().map(off).sum::<f32>() / (3.0 * n);
    Small { pixels, varied }
}

/// Which pixels each smaller one covers, and how much of it each of them is.
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f64 / to as f64;
    let one = |i: usize| {
        let (start, end) = (i as f64 * step, (i as f64 + 1.0) * step);
        let covered = start as usize..(end.ceil() as usize).min(from);
        covered
            .map(|p| {
                let part = end.min(p as f64 + 1.0) - start.max(p as f64);
                (p, (part / step) as f32)
            })
            .collect()
    };
    (0..to).map(one).collect()
}
