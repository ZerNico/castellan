//! Points and target areas in screen pixels.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dist(self, o: Point) -> f64 {
        (o.x - self.x).hypot(o.y - self.y)
    }
}

/// Something to hit, like a button. Taps aim at its center and spread with its size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// A square of side `size` around `p`.
    pub fn around(p: Point, size: f64) -> Self {
        Self {
            x: p.x - size / 2.0,
            y: p.y - size / 2.0,
            w: size,
            h: size,
        }
    }

    pub fn center(&self) -> Point {
        Point::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }
}

impl From<Point> for Rect {
    /// A point is a small target, about a fingertip wide.
    fn from(p: Point) -> Self {
        Rect::around(p, 12.0)
    }
}
