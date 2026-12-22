//! The camera: where the village sits on screen.
//!
//! `screen = zoom * world + offset`, with `world` from [`Iso::world`]. So
//! `zoom` is the width of one tile in pixels.

use crate::geom::{Iso, Vec2};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Camera {
    pub zoom: f64,
    pub offset: Vec2,
}

impl Camera {
    /// A camera that shows `tile` at the screen point `at`.
    pub fn looking_at(iso: Iso, zoom: f64, tile: Vec2, at: Vec2) -> Camera {
        Camera {
            zoom,
            offset: at - iso.world(tile) * zoom,
        }
    }

    pub fn to_screen(&self, iso: Iso, tile: Vec2) -> Vec2 {
        iso.world(tile) * self.zoom + self.offset
    }

    pub fn to_tile(&self, iso: Iso, p: Vec2) -> Vec2 {
        iso.tile((p - self.offset) * (1.0 / self.zoom))
    }

    /// The camera after the world was dragged by `delta` pixels.
    pub fn dragged(self, delta: Vec2) -> Camera {
        Camera {
            zoom: self.zoom,
            offset: self.offset + delta,
        }
    }

    /// The camera after zooming by `scale` around the screen point `center`,
    /// which keeps showing the same spot of the village.
    pub fn pinched(self, center: Vec2, scale: f64) -> Camera {
        Camera {
            zoom: self.zoom * scale,
            offset: center - (center - self.offset) * scale,
        }
    }

    /// The camera that best explains where known tiles were seen on screen
    /// (least squares over `(tile, screen)` pairs). Needs two distinct tiles.
    pub fn fit(iso: Iso, pairs: &[(Vec2, Vec2)]) -> Option<Camera> {
        if pairs.len() < 2 {
            return None;
        }
        let n = pairs.len() as f64;
        let world: Vec<Vec2> = pairs.iter().map(|(t, _)| iso.world(*t)).collect();
        let w_mean = world.iter().fold(Vec2::default(), |a, w| a + *w) * (1.0 / n);
        let p_mean = pairs.iter().fold(Vec2::default(), |a, (_, p)| a + *p) * (1.0 / n);
        let (mut num, mut den) = (0.0, 0.0);
        for (w, (_, p)) in world.iter().zip(pairs) {
            let dw = *w - w_mean;
            num += dw.dot(*p - p_mean);
            den += dw.dot(dw);
        }
        if den < 1e-9 || num <= 0.0 {
            return None;
        }
        let zoom = num / den;
        Some(Camera {
            zoom,
            offset: p_mean - w_mean * zoom,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    const ISO: Iso = Iso { ratio: 0.75 };

    fn random_camera(rng: &mut Rng) -> Camera {
        Camera {
            zoom: rng.range(15.0, 120.0),
            offset: Vec2::new(rng.range(-2000.0, 2000.0), rng.range(-2000.0, 2000.0)),
        }
    }

    #[test]
    fn screen_and_tile_round_trip() {
        let mut rng = Rng::new(1);
        for _ in 0..1000 {
            let cam = random_camera(&mut rng);
            let t = Vec2::new(rng.range(0.0, 44.0), rng.range(0.0, 44.0));
            assert!((cam.to_tile(ISO, cam.to_screen(ISO, t)) - t).len() < 1e-9);
        }
    }

    #[test]
    fn pinch_keeps_the_spot_under_the_fingers() {
        let mut rng = Rng::new(2);
        for _ in 0..1000 {
            let cam = random_camera(&mut rng);
            let c = Vec2::new(rng.range(0.0, 2400.0), rng.range(0.0, 1080.0));
            let before = cam.to_tile(ISO, c);
            let after = cam.pinched(c, rng.range(0.3, 3.0)).to_tile(ISO, c);
            assert!((after - before).len() < 1e-9);
        }
    }

    #[test]
    fn fit_recovers_an_exact_camera() {
        let mut rng = Rng::new(3);
        for _ in 0..1000 {
            let cam = random_camera(&mut rng);
            let pairs: Vec<_> = (0..2 + rng.below(10))
                .map(|_| {
                    let t = Vec2::new(rng.range(0.0, 44.0), rng.range(0.0, 44.0));
                    (t, cam.to_screen(ISO, t))
                })
                .collect();
            let fit = Camera::fit(ISO, &pairs).unwrap();
            assert!((fit.zoom - cam.zoom).abs() / cam.zoom < 1e-9);
            assert!((fit.offset - cam.offset).len() < 1e-6);
        }
    }

    #[test]
    fn fit_with_pixel_noise_still_hits_the_right_tile() {
        let mut rng = Rng::new(4);
        let mut worst: f64 = 0.0;
        for _ in 0..2000 {
            let zoom = rng.range(20.0, 90.0);
            let cam = Camera::looking_at(
                ISO,
                zoom,
                Vec2::new(rng.range(0.0, 44.0), rng.range(0.0, 44.0)),
                Vec2::new(640.0, 360.0),
            );
            // Four buildings spread over the view, one per quadrant, each
            // center seen within 1.5 px.
            let pairs: Vec<_> = [
                (100.0, 150.0),
                (640.0, 150.0),
                (100.0, 360.0),
                (640.0, 360.0),
            ]
            .into_iter()
            .map(|(x, y)| {
                let p = Vec2::new(x + rng.range(0.0, 540.0), y + rng.range(0.0, 210.0));
                let t = cam.to_tile(ISO, p);
                (t, p + Vec2::new(rng.range(-1.5, 1.5), rng.range(-1.5, 1.5)))
            })
            .collect();
            let Some(fit) = Camera::fit(ISO, &pairs) else {
                continue;
            };
            // Anywhere on screen, the fitted camera must be well within a tile.
            for (x, y) in [
                (0.0, 0.0),
                (1280.0, 0.0),
                (0.0, 720.0),
                (1280.0, 720.0),
                (640.0, 360.0),
            ] {
                let p = Vec2::new(x, y);
                worst = worst.max((fit.to_tile(ISO, p) - cam.to_tile(ISO, p)).len());
            }
        }
        assert!(worst < 0.35, "worst tile error {worst}");
    }

    #[test]
    fn fit_needs_two_distinct_tiles() {
        let t = Vec2::new(3.0, 4.0);
        assert!(Camera::fit(ISO, &[(t, Vec2::new(1.0, 1.0))]).is_none());
        assert!(Camera::fit(ISO, &[(t, Vec2::new(1.0, 1.0)), (t, Vec2::new(1.0, 1.0))]).is_none());
    }
}
