//! A stand-in for the game: renders the village through the true camera and
//! applies gestures the way the game would, including its limits and fling.

use crate::camera::Camera;
use crate::frame::{Frame, GRASS, HUD};
use crate::geom::{Iso, Vec2};
use crate::gesture::Gesture;
use crate::layout;
use crate::village::{Building, INSET, MAP};
use serde::Serialize;

/// How the game's camera behaves. The bot gets a copy too: these are things
/// it would measure once on the real game.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Rules {
    pub iso: Iso,
    /// Zoom limits as tile width per screen height.
    pub zoom_min: f64,
    pub zoom_max: f64,
    /// Extra travel of a fast drag, per screen height per second above 0.5.
    pub inertia: f64,
    /// How many tiles past the map edge the screen center may go.
    pub margin: f64,
}

impl Default for Rules {
    /// The tile ratio of 0.75 is measured from real village screenshots (tile
    /// edges at 36.8 degrees, and a fitted grid lines up with the walls). The
    /// zoom limits, fling and margin are still guesses.
    fn default() -> Self {
        Self {
            iso: Iso { ratio: 0.75 },
            zoom_min: 1.0 / 36.0,
            zoom_max: 1.0 / 8.0,
            inertia: 0.15,
            margin: 4.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "index", rename_all = "camelCase")]
pub enum TapHit {
    Building(usize),
    Ground,
    Hud,
}

pub struct Sim {
    pub rules: Rules,
    pub w: f64,
    pub h: f64,
    pub buildings: Vec<Building>,
    pub cam: Camera,
}

impl Sim {
    pub fn new(rules: Rules, w: f64, h: f64, buildings: Vec<Building>, cam: Camera) -> Self {
        let mut sim = Self {
            rules,
            w,
            h,
            buildings,
            cam,
        };
        let c = Vec2::new(w / 2.0, h / 2.0);
        sim.cam = sim
            .cam
            .pinched(c, sim.clamp_zoom(sim.cam.zoom) / sim.cam.zoom);
        sim.clamp_pan();
        sim
    }

    pub fn render(&self) -> Frame {
        let (w, h) = (self.w as usize, self.h as usize);
        let iso = self.rules.iso;
        let mut f = Frame::new(w, h, GRASS);
        for b in &self.buildings {
            let (i, s) = (INSET, b.size());
            let corners = [
                Vec2::new(i, i),
                Vec2::new(s - i, i),
                Vec2::new(s - i, s - i),
                Vec2::new(i, s - i),
            ]
            .map(|c| self.cam.to_screen(iso, b.tile + c));
            let x0 = corners
                .iter()
                .map(|c| c.x)
                .fold(f64::MAX, f64::min)
                .floor()
                .max(0.0) as usize;
            let y0 = corners
                .iter()
                .map(|c| c.y)
                .fold(f64::MAX, f64::min)
                .floor()
                .max(0.0) as usize;
            let x1 = (corners
                .iter()
                .map(|c| c.x)
                .fold(f64::MIN, f64::max)
                .ceil()
                .max(0.0) as usize)
                .min(w);
            let y1 = (corners
                .iter()
                .map(|c| c.y)
                .fold(f64::MIN, f64::max)
                .ceil()
                .max(0.0) as usize)
                .min(h);
            for y in y0..y1 {
                for x in x0..x1 {
                    if b.drawn(
                        self.cam
                            .to_tile(iso, Vec2::new(x as f64 + 0.5, y as f64 + 0.5)),
                    ) {
                        f.set(x, y, b.kind.color());
                    }
                }
            }
        }
        for r in layout::hud(self.w, self.h) {
            f.fill(r, HUD);
        }
        f
    }

    /// Applies a gesture. Taps report what they hit.
    pub fn apply(&mut self, g: Gesture) -> Option<TapHit> {
        match g {
            Gesture::Tap { at } => return Some(self.hit(at)),
            Gesture::Drag { from, to, ms } => {
                let d = to - from;
                let speed = d.len() / self.h / (ms.max(1.0) / 1000.0);
                let fling = self.rules.inertia * (speed - 0.5).clamp(0.0, 1.5);
                self.cam = self.cam.dragged(d * (1.0 + fling));
            }
            Gesture::Pinch { center, scale, .. } => {
                let zoom = self.clamp_zoom(self.cam.zoom * scale);
                self.cam = self.cam.pinched(center, zoom / self.cam.zoom);
            }
        }
        self.clamp_pan();
        None
    }

    fn hit(&self, at: Vec2) -> TapHit {
        if layout::in_hud(self.w, self.h, at) {
            return TapHit::Hud;
        }
        let t = self.cam.to_tile(self.rules.iso, at);
        self.buildings
            .iter()
            .position(|b| b.contains(t))
            .map_or(TapHit::Ground, TapHit::Building)
    }

    fn clamp_zoom(&self, zoom: f64) -> f64 {
        zoom.clamp(self.rules.zoom_min * self.h, self.rules.zoom_max * self.h)
    }

    fn clamp_pan(&mut self) {
        let c = Vec2::new(self.w / 2.0, self.h / 2.0);
        let t = self.cam.to_tile(self.rules.iso, c);
        let (lo, hi) = (-self.rules.margin, MAP as f64 + self.rules.margin);
        let clamped = Vec2::new(t.x.clamp(lo, hi), t.y.clamp(lo, hi));
        if clamped != t {
            self.cam = Camera::looking_at(self.rules.iso, self.cam.zoom, clamped, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::village::{Kind, generate};

    fn sim(w: f64, h: f64) -> Sim {
        let rules = Rules::default();
        let buildings = generate(&mut Rng::new(1));
        let cam = Camera::looking_at(
            rules.iso,
            h / 20.0,
            buildings[0].center(),
            Vec2::new(w / 2.0, h / 2.0),
        );
        Sim::new(rules, w, h, buildings, cam)
    }

    #[test]
    fn tapping_a_building_center_hits_it() {
        let s = sim(1280.0, 720.0);
        let p = s.cam.to_screen(s.rules.iso, s.buildings[0].center());
        assert_eq!(s.hit(p), TapHit::Building(0));
        assert_eq!(s.hit(Vec2::new(10.0, 10.0)), TapHit::Hud);
    }

    #[test]
    fn rendered_town_hall_has_its_color_at_its_center() {
        let s = sim(1280.0, 720.0);
        let p = s.cam.to_screen(s.rules.iso, s.buildings[0].center());
        assert_eq!(
            s.render().get(p.x as usize, p.y as usize),
            Kind::TownHall.color()
        );
    }

    #[test]
    fn zoom_and_pan_are_limited() {
        let mut s = sim(1280.0, 720.0);
        s.apply(Gesture::Pinch {
            center: Vec2::new(640.0, 360.0),
            scale: 100.0,
            ms: 400.0,
        });
        assert!((s.cam.zoom - 720.0 / 8.0).abs() < 1e-9);
        for _ in 0..50 {
            s.apply(Gesture::Drag {
                from: Vec2::new(300.0, 360.0),
                to: Vec2::new(900.0, 360.0),
                ms: 1000.0,
            });
        }
        let t = s.cam.to_tile(s.rules.iso, Vec2::new(640.0, 360.0));
        assert!(t.x >= -4.0 - 1e-9 && t.y <= 48.0 + 1e-9, "{t:?}");
    }

    #[test]
    fn fast_drags_fling_further() {
        let mut slow = sim(1280.0, 720.0);
        let mut fast = sim(1280.0, 720.0);
        let (from, to) = (Vec2::new(500.0, 360.0), Vec2::new(700.0, 360.0));
        slow.apply(Gesture::Drag {
            from,
            to,
            ms: 1000.0,
        });
        fast.apply(Gesture::Drag {
            from,
            to,
            ms: 100.0,
        });
        assert!(fast.cam.offset.x > slow.cam.offset.x + 10.0);
    }
}
