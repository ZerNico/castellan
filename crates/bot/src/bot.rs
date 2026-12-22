//! The bot: tracks the camera from what it sees and plans gestures toward a goal.
//!
//! Everything here is in normalized frame pixels. The caller scales gestures
//! back to the device.

use crate::camera::Camera;
use crate::geom::Vec2;
use crate::gesture::Gesture;
use crate::layout;
use crate::rng::Rng;
use crate::sim::Rules;
use crate::village::{INSET, Kind};
use crate::vision::Detection;

/// Tile width (per screen height) the bot wants before tapping a building.
const TAP_ZOOM: f64 = 1.0 / 22.0;
/// How fast the bot drags, in screen heights per second.
const DRAG_SPEED: f64 = 0.6;

/// A building the bot knows about, by its center tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub kind: Kind,
    pub center: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub enum Goal {
    /// Tap the building at this index of the bot's map.
    Tap(usize),
    /// Bring this tile into the middle of the screen.
    Look(Vec2),
}

#[derive(Clone, Copy, Debug)]
pub enum Act {
    Do(Gesture),
    Done,
}

pub struct Bot {
    pub rules: Rules,
    pub map: Vec<Known>,
    pub cam: Option<Camera>,
    last: Option<Gesture>,
    lost: u32,
    rng: Rng,
}

impl Bot {
    pub fn new(rules: Rules, map: Vec<Known>, seed: u64) -> Self {
        Self {
            rules,
            map,
            cam: None,
            last: None,
            lost: 0,
            rng: Rng::new(seed),
        }
    }

    /// Updates the camera from a frame's detections. With `learn`, buildings
    /// not on the map yet are added to it.
    pub fn observe(&mut self, dets: &[Detection], h: f64, learn: bool) {
        let dets: Vec<&Detection> = dets.iter().filter(|d| !d.clipped).collect();
        let predicted = self.cam.map(|c| self.predict(c, h));
        self.last = None;
        let found = predicted
            .and_then(|p| self.refine(p, &dets, h))
            .or_else(|| self.anchor(&dets).and_then(|a| self.refine(a, &dets, h)));
        self.cam = found.as_ref().map(|f| f.0);
        if let Some((cam, pairs)) = found {
            self.lost = 0;
            if learn {
                self.learn(cam, &pairs, &dets);
            }
        }
    }

    /// The next gesture toward `goal`, or `Done` once a `Look` goal is met.
    pub fn act(&mut self, goal: &Goal, w: f64, h: f64) -> Act {
        let Some(cam) = self.cam else {
            return self.search(w, h);
        };
        let iso = self.rules.iso;
        let comfort = layout::comfort(w, h);
        let (target, size) = match *goal {
            Goal::Tap(i) => (self.map[i].center, self.map[i].kind.size() as f64),
            Goal::Look(t) => (t, 0.0),
        };
        let p = cam.to_screen(iso, target);
        if size > 0.0 && cam.zoom < TAP_ZOOM * h {
            let want = self.rng.range(1.0 / 19.0, 1.0 / 15.0) * h;
            let ms = self.rng.range(350.0, 600.0);
            return self.send(Gesture::Pinch {
                center: comfort.clamp(p),
                scale: (want / cam.zoom).min(1.8),
                ms,
            });
        }
        if comfort.contains(p) {
            if size == 0.0 {
                return Act::Done;
            }
            let j = size * 0.25;
            let t = target + Vec2::new(self.rng.range(-j, j), self.rng.range(-j, j));
            return self.send(Gesture::Tap {
                at: cam.to_screen(iso, t),
            });
        }
        self.pan(p, w, h)
    }

    /// Where the camera should be after the last gesture, as far as the bot can
    /// tell without looking. Fling isn't predicted, the next frame corrects it.
    fn predict(&self, cam: Camera, h: f64) -> Camera {
        match self.last {
            Some(Gesture::Pinch { center, scale, .. }) => {
                let zoom =
                    (cam.zoom * scale).clamp(self.rules.zoom_min * h, self.rules.zoom_max * h);
                cam.pinched(center, zoom / cam.zoom)
            }
            Some(g) => g.moved(cam),
            None => cam,
        }
    }

    /// Matches detections to the map around a predicted camera and fits the
    /// camera to them. Returns it with the `(tile, screen)` pairs it used.
    fn refine(
        &self,
        p: Camera,
        dets: &[&Detection],
        h: f64,
    ) -> Option<(Camera, Vec<(Vec2, Vec2)>)> {
        let iso = self.rules.iso;
        let projected: Vec<Vec2> = self
            .map
            .iter()
            .map(|k| p.to_screen(iso, k.center))
            .collect();
        // The prediction can be off by a fling, so try shifting it so that one
        // detection lines up with a known building, and keep the shift that
        // lines up the most.
        let mut shifts = vec![Vec2::default()];
        for d in dets {
            for (k, s) in self.map.iter().zip(&projected) {
                if k.kind == d.kind && (d.center - *s).len() < 0.25 * h {
                    shifts.push(d.center - *s);
                }
            }
        }
        let assign = |shift: Vec2| -> Vec<(Vec2, Vec2)> {
            dets.iter()
                .filter_map(|d| {
                    self.map
                        .iter()
                        .zip(&projected)
                        .filter(|(k, _)| k.kind == d.kind)
                        .map(|(k, s)| (k, (*s + shift - d.center).len()))
                        .filter(|(k, dist)| *dist < 0.3 * k.kind.size() as f64 * p.zoom)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(k, _)| (k.center, d.center))
                })
                .collect()
        };
        let mut pairs = Vec::new();
        for s in shifts {
            let a = assign(s);
            if a.len() > pairs.len() {
                pairs = a;
            }
        }
        let cam = match pairs.len() {
            0 => return None,
            1 => Camera::looking_at(iso, p.zoom, pairs[0].0, pairs[0].1),
            _ => Camera::fit(iso, &pairs)?,
        };
        let sane =
            cam.zoom > 0.7 * self.rules.zoom_min * h && cam.zoom < 1.3 * self.rules.zoom_max * h;
        sane.then_some((cam, pairs))
    }

    /// A rough camera from the town hall alone: its drawn width gives the zoom.
    fn anchor(&self, dets: &[&Detection]) -> Option<Camera> {
        let th = self.map.iter().find(|k| k.kind == Kind::TownHall)?;
        let d = dets.iter().find(|d| d.kind == Kind::TownHall)?;
        let zoom = d.width / (Kind::TownHall.size() as f64 - 2.0 * INSET);
        Some(Camera::looking_at(
            self.rules.iso,
            zoom,
            th.center,
            d.center,
        ))
    }

    fn learn(&mut self, cam: Camera, pairs: &[(Vec2, Vec2)], dets: &[&Detection]) {
        let iso = self.rules.iso;
        // A camera fitted to few buildings is only trusted near them.
        let reach = if pairs.len() >= 3 { f64::INFINITY } else { 8.0 };
        for d in dets {
            let t = cam.to_tile(iso, d.center);
            let n = d.kind.size() as f64;
            if self
                .map
                .iter()
                .any(|k| k.kind == d.kind && (k.center - t).len() < n * 0.5)
            {
                continue;
            }
            if pairs.iter().all(|(pt, _)| (*pt - t).len() > reach) {
                continue;
            }
            // Buildings sit on whole tiles, so snap the corner.
            let corner = Vec2::new((t.x - n / 2.0).round(), (t.y - n / 2.0).round());
            self.map.push(Known {
                kind: d.kind,
                center: corner + Vec2::new(n / 2.0, n / 2.0),
            });
        }
    }

    /// A drag that brings screen point `p` toward the middle of the screen.
    fn pan(&mut self, p: Vec2, w: f64, h: f64) -> Act {
        let area = layout::drag_area(w, h);
        let inner = layout::comfort(w, h).scaled(0.5);
        let dest = Vec2::new(
            self.rng.range(inner.min.x, inner.max.x),
            self.rng.range(inner.min.y, inner.max.y),
        );
        let mut d = dest - p;
        // One drag can't be longer than the drag area, longer pans take several.
        let k = (0.95 * area.w() / d.x.abs().max(1e-9))
            .min(0.95 * area.h() / d.y.abs().max(1e-9))
            .min(1.0);
        d = d * k;
        let from = Vec2::new(
            self.rng
                .range(area.min.x - d.x.min(0.0), area.max.x - d.x.max(0.0)),
            self.rng
                .range(area.min.y - d.y.min(0.0), area.max.y - d.y.max(0.0)),
        );
        let ms = d.len() / (DRAG_SPEED * h) * 1000.0 * self.rng.range(0.9, 1.3) + 120.0;
        self.send(Gesture::Drag {
            from,
            to: from + d,
            ms,
        })
    }

    /// No camera: zoom out twice, then drag in a growing spiral until the town
    /// hall shows up.
    fn search(&mut self, w: f64, h: f64) -> Act {
        self.lost += 1;
        let c = Vec2::new(w / 2.0, h / 2.0);
        if self.lost <= 2 {
            return self.send(Gesture::Pinch {
                center: c,
                scale: 0.5,
                ms: 500.0,
            });
        }
        let dir = spiral(self.lost - 3) * (0.2 * h);
        self.send(Gesture::Drag {
            from: c - dir,
            to: c + dir,
            ms: 900.0,
        })
    }

    fn send(&mut self, g: Gesture) -> Act {
        self.last = Some(g);
        Act::Do(g)
    }
}

/// Direction of step `k` of a square spiral: 1 right, 1 down, 2 left, 2 up, 3 right...
fn spiral(k: u32) -> Vec2 {
    let dirs = [
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, -1.0),
    ];
    let (mut leg, mut i, mut left) = (1, 0, k);
    loop {
        for _ in 0..2 {
            if left < leg {
                return dirs[i % 4];
            }
            left -= leg;
            i += 1;
        }
        leg += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_grows() {
        let steps: Vec<Vec2> = (0..6).map(spiral).collect();
        let (r, d, l, u) = (
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(0.0, -1.0),
        );
        assert_eq!(steps, vec![r, d, l, l, u, u]);
    }
}
