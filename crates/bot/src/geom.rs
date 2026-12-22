//! Plain 2D math and the isometric tile projection.

use serde::Serialize;
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub fn dot(self, o: Vec2) -> f64 {
        self.x * o.x + self.y * o.y
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f64> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f64) -> Vec2 {
        Vec2::new(self.x * k, self.y * k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub const fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            min: Vec2::new(x0, y0),
            max: Vec2::new(x1, y1),
        }
    }

    pub fn w(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn h(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x < self.max.x && p.y >= self.min.y && p.y < self.max.y
    }

    pub fn clamp(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            p.x.clamp(self.min.x, self.max.x),
            p.y.clamp(self.min.y, self.max.y),
        )
    }

    /// The rect shrunk (or grown) around its center to `f` of its size.
    pub fn scaled(&self, f: f64) -> Rect {
        let c = self.center();
        let half = Vec2::new(self.w(), self.h()) * (f / 2.0);
        Rect {
            min: c - half,
            max: c + half,
        }
    }
}

/// Tile grid to flat world and back. A tile is one world unit wide and
/// `ratio` units tall, the x tile axis runs down-right and y runs down-left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Iso {
    pub ratio: f64,
}

impl Iso {
    pub fn world(self, t: Vec2) -> Vec2 {
        Vec2::new((t.x - t.y) * 0.5, (t.x + t.y) * 0.5 * self.ratio)
    }

    pub fn tile(self, w: Vec2) -> Vec2 {
        let a = 2.0 * w.x;
        let b = 2.0 * w.y / self.ratio;
        Vec2::new((a + b) / 2.0, (b - a) / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn iso_round_trips() {
        let mut rng = Rng::new(7);
        for _ in 0..1000 {
            let iso = Iso {
                ratio: rng.range(0.5, 1.0),
            };
            let t = Vec2::new(rng.range(-10.0, 60.0), rng.range(-10.0, 60.0));
            let back = iso.tile(iso.world(t));
            assert!((back - t).len() < 1e-9);
        }
    }

    #[test]
    fn a_tile_is_a_diamond() {
        let iso = Iso { ratio: 0.75 };
        // One tile spans one world unit across and `ratio` down.
        let right = iso.world(Vec2::new(1.0, 0.0)) - iso.world(Vec2::new(0.0, 1.0));
        let down = iso.world(Vec2::new(1.0, 1.0)) - iso.world(Vec2::new(0.0, 0.0));
        assert_eq!(right, Vec2::new(1.0, 0.0));
        assert_eq!(down, Vec2::new(0.0, 0.75));
    }
}
