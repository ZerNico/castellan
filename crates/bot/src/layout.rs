//! Screen regions. The game's HUD is pinned to the corners and scales with the
//! screen height, so everything here is in fractions of the height, measured
//! from the edges. That keeps it right on any landscape aspect ratio.

use crate::geom::{Rect, Vec2};

/// The HUD panels that cover the village: player bar, resources, attack and shop.
pub fn hud(w: f64, h: f64) -> [Rect; 4] {
    [
        Rect::new(0.0, 0.0, 0.45 * h, 0.17 * h),
        Rect::new(w - 0.55 * h, 0.0, w, 0.25 * h),
        Rect::new(0.0, h - 0.25 * h, 0.25 * h, h),
        Rect::new(w - 0.25 * h, h - 0.25 * h, w, h),
    ]
}

pub fn in_hud(w: f64, h: f64, p: Vec2) -> bool {
    hud(w, h).iter().any(|r| r.contains(p))
}

/// Where the bot wants a target before tapping it: central and clear of the HUD.
pub fn comfort(w: f64, h: f64) -> Rect {
    Rect::new(0.25 * w, 0.3 * h, 0.75 * w, 0.7 * h)
}

/// Where a drag may start and end without touching the HUD.
pub fn drag_area(w: f64, h: f64) -> Rect {
    Rect::new(0.08 * w, 0.27 * h, 0.92 * w, 0.73 * h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comfort_and_drag_area_stay_clear_of_the_hud() {
        // From an old 4:3 tablet to a tall 21:9 phone.
        for (w, h) in [
            (1024.0, 768.0),
            (800.0, 480.0),
            (1280.0, 720.0),
            (2400.0, 1080.0),
            (3440.0, 1440.0),
        ] {
            for r in [comfort(w, h), drag_area(w, h)] {
                for hud in hud(w, h) {
                    let overlap = r.min.x < hud.max.x
                        && hud.min.x < r.max.x
                        && r.min.y < hud.max.y
                        && hud.min.y < r.max.y;
                    assert!(!overlap, "{w}x{h}: {r:?} overlaps {hud:?}");
                }
            }
        }
    }
}
