//! Where the game's buttons and numbers cover the village. A tap there would hit them instead.
//! Everything that taps the ground asks here.

use coc_game::Layout;

use crate::scene::{Area, BEYOND, left, middle, right};

/// At home, with some room around everything.
pub const HOME: &[Area] = &[
    // The row at the bottom, and the columns at both sides. Its buttons begin at 560, and a tap
    // can land a bit lower than it's meant.
    Area::new(left(-BEYOND, 540.0), right(-BEYOND, 640.0)),
    Area::new(left(-BEYOND, 0.0), left(128.0, 640.0)),
    // The player, and Battle.
    Area::new(left(-BEYOND, 0.0), left(268.8, 128.0)),
    Area::new(left(-BEYOND, 460.8), left(160.0, 640.0)),
    // The storages, the shop, and Build.
    Area::new(right(268.8, 0.0), right(-BEYOND, 230.4)),
    Area::new(right(128.0, 256.0), right(-BEYOND, 384.0)),
    Area::new(right(160.0, 448.0), right(-BEYOND, 640.0)),
];

/// During an attack: the cards, the loot, the storages, Next, End Battle and the time.
pub const ATTACK: &[Area] = &[
    Area::new(left(-BEYOND, 512.0), right(-BEYOND, 640.0)),
    Area::new(left(0.0, 0.0), left(273.1, 217.6)),
    Area::new(right(284.4, 0.0), right(0.0, 147.2)),
    Area::new(right(227.5, 403.2), right(0.0, 640.0)),
    Area::new(left(0.0, 448.0), left(170.7, 640.0)),
    Area::new(middle(-79.6, 0.0), middle(79.6, 70.4)),
];
/// "Boost Army" and "Boost Heroes" above the cards, which use up potions. Not everyone has them,
/// so the ground can still be read there.
pub const BOOSTS: &[Area] = &[Area::new(left(155.0, 448.0), left(540.0, 512.0))];

/// During a battle in the Builder Base.
pub const BUILDER_BATTLE: &[Area] = &[
    // The very edges.
    Area::new(left(-BEYOND, 0.0), left(25.6, 640.0)),
    Area::new(right(25.6, 0.0), right(-BEYOND, 640.0)),
    // The names, which are higher at both sides.
    Area::new(left(-BEYOND, 0.0), right(-BEYOND, 64.0)),
    Area::new(left(-BEYOND, 0.0), left(256.0, 89.6)),
    Area::new(right(256.0, 0.0), right(-BEYOND, 89.6)),
    // The cards, End Battle with the boosts beside it, and the damage.
    Area::new(left(-BEYOND, 486.4), right(-BEYOND, 640.0)),
    Area::new(left(-BEYOND, 396.8), left(556.8, 640.0)),
    Area::new(right(192.0, 396.8), right(-BEYOND, 640.0)),
];

/// In both villages while the bot looks for the boat, which can be close to them.
pub const NEAR_BOAT: &[Area] = &[
    // The buttons begin at 560, and a tap on the bubble can land a bit lower than its middle.
    Area::new(left(-BEYOND, 542.0), right(-BEYOND, 640.0)),
    Area::new(left(-BEYOND, 0.0), left(108.8, 640.0)),
    Area::new(right(108.8, 0.0), right(-BEYOND, 640.0)),
    Area::new(left(-BEYOND, 467.2), left(153.6, 640.0)),
    Area::new(right(153.6, 467.2), right(-BEYOND, 640.0)),
];

/// Some areas on a screen, in pixels.
pub struct Covered {
    layout: Layout,
    /// Left, top, right and bottom.
    boxes: Vec<[f64; 4]>,
}

impl Covered {
    pub fn by(areas: &[Area], layout: Layout) -> Self {
        let inside = |at: f64, end: usize| at.clamp(0.0, end as f64);
        let pixels = |area: &Area| {
            let ((x0, y0), (x1, y1)) = (area.from.within(layout), area.to.within(layout));
            let (w, h) = (layout.width, layout.height);
            [inside(x0, w), inside(y0, h), inside(x1, w), inside(y1, h)]
        };
        let boxes = areas.iter().map(pixels).collect();
        Self { layout, boxes }
    }

    pub fn has(&self, (x, y): (f64, f64)) -> bool {
        let within = |[left, top, right, bottom]: &[f64; 4]| {
            (*left..*right).contains(&x) && (*top..*bottom).contains(&y)
        };
        self.boxes.iter().any(within)
    }

    /// The same for every pixel, row by row.
    pub fn pixels(&self) -> Vec<bool> {
        let Layout { width, height, .. } = self.layout;
        let mut out = vec![false; width * height];
        for area in &self.boxes {
            let [left, top, right, bottom] = area.map(|v| v as usize);
            for y in top..bottom {
                out[y * width + left..y * width + right].fill(true);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_move_in_with_a_notch() {
        // At a height of 640 a unit is a pixel.
        let on = |inset| {
            let layout = Layout {
                width: 1400,
                height: 640,
                inset,
                moved: (0, 0),
            };
            Covered::by(BOOSTS, layout)
        };
        assert!(on(0).has((160.0, 480.0)) && !on(0).has((600.0, 480.0)));
        assert!(!on(100).has((160.0, 480.0)) && on(100).has((600.0, 480.0)));
        // Nothing is free behind the notch.
        let layout = Layout {
            width: 1400,
            height: 640,
            inset: 100,
            moved: (0, 0),
        };
        assert!(Covered::by(HOME, layout).has((5.0, 300.0)));
        let pixels = Covered::by(HOME, layout).pixels();
        assert!(pixels[300 * 1400 + 5] && !pixels[300 * 1400 + 700]);
    }
}
