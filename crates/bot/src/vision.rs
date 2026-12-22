//! Finds buildings in a frame. In the simulator every building kind has its
//! own flat color, so this is a connected-components pass. On the real game a
//! detector model takes its place and returns the same `Detection`s.

use crate::frame::{Frame, HUD};
use crate::geom::Vec2;
use crate::village::Kind;
use serde::Serialize;

/// Blobs smaller than this are noise or too far to trust.
const MIN_PX: usize = 30;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Detection {
    pub kind: Kind,
    pub center: Vec2,
    /// Bounding box width in pixels.
    pub width: f64,
    /// Cut off by the screen edge or the HUD, so its center can't be trusted.
    pub clipped: bool,
}

pub fn detect(f: &Frame) -> Vec<Detection> {
    let mut seen = vec![false; f.px.len()];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..f.px.len() {
        if seen[start] {
            continue;
        }
        let color = f.px[start];
        let Some(kind) = Kind::from_color(color) else {
            continue;
        };
        seen[start] = true;
        stack.push(start);
        let (mut n, mut sum) = (0usize, Vec2::default());
        let (mut x0, mut x1) = (usize::MAX, 0);
        let mut clipped = false;
        while let Some(i) = stack.pop() {
            let (x, y) = (i % f.w, i / f.w);
            n += 1;
            sum = sum + Vec2::new(x as f64 + 0.5, y as f64 + 0.5);
            x0 = x0.min(x);
            x1 = x1.max(x + 1);
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx >= f.w || ny >= f.h {
                    clipped = true;
                    continue;
                }
                let j = ny * f.w + nx;
                if f.px[j] == HUD {
                    clipped = true;
                } else if f.px[j] == color && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if n >= MIN_PX {
            out.push(Detection {
                kind,
                center: sum * (1.0 / n as f64),
                width: (x1 - x0) as f64,
                clipped,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::rng::Rng;
    use crate::sim::{Rules, Sim};
    use crate::village::{INSET, generate};

    #[test]
    fn finds_every_visible_building_where_it_is() {
        let rules = Rules::default();
        let mut rng = Rng::new(5);
        for (w, h) in [(800.0, 480.0), (1280.0, 720.0), (1600.0, 720.0)] {
            for _ in 0..20 {
                let buildings = generate(&mut rng);
                let zoom = rng.range(rules.zoom_min, rules.zoom_max) * h;
                let cam = Camera::looking_at(
                    rules.iso,
                    zoom,
                    Vec2::new(rng.range(5.0, 39.0), rng.range(5.0, 39.0)),
                    Vec2::new(w / 2.0, h / 2.0),
                );
                let sim = Sim::new(rules, w, h, buildings, cam);
                let dets = detect(&sim.render());
                for d in dets.iter().filter(|d| !d.clipped) {
                    let b = sim.buildings.iter().find(|b| {
                        (sim.cam.to_screen(rules.iso, b.center()) - d.center).len() < 2.0
                    });
                    let b = b.unwrap_or_else(|| panic!("{w}x{h}: no building under {d:?}"));
                    assert_eq!(b.kind, d.kind);
                    let want = (b.size() - 2.0 * INSET) * sim.cam.zoom;
                    // The diamond's side tips are thinner than a pixel, so up to
                    // about a pixel per side goes missing.
                    assert!(
                        d.width <= want + 1.0 && d.width >= want - 3.0,
                        "width {} vs {want}",
                        d.width
                    );
                }
            }
        }
    }

    #[test]
    fn buildings_under_the_hud_are_clipped() {
        let rules = Rules::default();
        let buildings = generate(&mut Rng::new(6));
        // Put the town hall right under the top-left HUD panel.
        let cam = Camera::looking_at(
            rules.iso,
            40.0,
            buildings[0].center(),
            Vec2::new(150.0, 100.0),
        );
        let sim = Sim {
            rules,
            w: 1280.0,
            h: 720.0,
            buildings,
            cam,
        };
        let dets = detect(&sim.render());
        let th = dets.iter().find(|d| d.kind == Kind::TownHall).unwrap();
        assert!(th.clipped);
    }
}
