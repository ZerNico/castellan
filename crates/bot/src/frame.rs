//! Screen frames and the normalization every frame goes through.

use crate::geom::Rect;

pub type Rgb = [u8; 3];

pub const GRASS: Rgb = [76, 140, 64];
pub const HUD: Rgb = [36, 36, 44];

/// Frames are scaled down to at most this many rows before the bot sees them.
pub const NORMAL_H: usize = 720;

#[derive(Clone)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Rgb>,
}

impl Frame {
    pub fn new(w: usize, h: usize, fill: Rgb) -> Self {
        Self {
            w,
            h,
            px: vec![fill; w * h],
        }
    }

    pub fn get(&self, x: usize, y: usize) -> Rgb {
        self.px[y * self.w + x]
    }

    pub fn set(&mut self, x: usize, y: usize, c: Rgb) {
        self.px[y * self.w + x] = c;
    }

    pub fn fill(&mut self, r: Rect, c: Rgb) {
        let x0 = r.min.x.max(0.0).round() as usize;
        let y0 = r.min.y.max(0.0).round() as usize;
        let x1 = (r.max.x.round().max(0.0) as usize).min(self.w);
        let y1 = (r.max.y.round().max(0.0) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                self.set(x, y, c);
            }
        }
    }

    /// The frame scaled down to at most `max_h` rows, keeping the aspect
    /// ratio. Nearest pixel sampling, so colors stay exact. Also returns the
    /// factor that turns its coordinates back into the original's.
    pub fn normalized(&self, max_h: usize) -> (Frame, f64) {
        if self.h <= max_h {
            return (self.clone(), 1.0);
        }
        let s = self.h as f64 / max_h as f64;
        let w = (self.w as f64 / s).round() as usize;
        let mut out = Frame::new(w, max_h, GRASS);
        for y in 0..max_h {
            let sy = (((y as f64 + 0.5) * s) as usize).min(self.h - 1);
            for x in 0..w {
                let sx = (((x as f64 + 0.5) * s) as usize).min(self.w - 1);
                out.set(x, y, self.get(sx, sy));
            }
        }
        (out, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizing_keeps_the_aspect_ratio_and_maps_back() {
        let mut f = Frame::new(2400, 1080, GRASS);
        f.fill(Rect::new(1200.0, 540.0, 1260.0, 600.0), HUD);
        let (n, s) = f.normalized(NORMAL_H);
        assert_eq!((n.w, n.h), (1600, 720));
        assert_eq!(s, 1.5);
        // The marked square lands where it should after scaling back.
        assert_eq!(n.get(810, 370), HUD);
        assert_eq!(n.get(790, 370), GRASS);
    }

    #[test]
    fn small_frames_are_left_alone() {
        let f = Frame::new(800, 480, GRASS);
        let (n, s) = f.normalized(NORMAL_H);
        assert_eq!((n.w, n.h, s), (800, 480, 1.0));
    }
}
