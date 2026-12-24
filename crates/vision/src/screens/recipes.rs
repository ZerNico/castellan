//! The list of armies the player has saved, which the game calls recipes.

use coc_game::{Frame, Layout};

use crate::scene::{Area, Found, Scene, Text, middle, right};
use crate::text::lettering::{Lettering, UNITS};

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// The window fills a screen of this width, and grows from its middle on wider ones until it has
/// its full size. All other sizes here are for this one.
const WIDE: f64 = 1137.8;
const FULL: f64 = 1.029;
/// The size of all texts here.
const SIZE: f64 = 12.75;
/// What opens the list, and where it can be.
const TAB: &str = "Saved Recipes";
const TABS: Area = Area::new(middle(-227.6, 50.0), middle(227.6, 90.0));
/// Where the buttons to use an army are, and how far below each is the one to edit it.
const USES: Area = Area::new(middle(240.0, 110.0), right(47.0, 560.0));
const EDIT: f64 = 51.5;
/// From one army to the next, and where the first one's button is if the list
/// isn't scrolled.
const APART: f64 = 214.2;
const FIRST: f64 = 164.6;

/// How much larger the window is on a screen.
fn scale(layout: Layout) -> f64 {
    let (first, last) = layout.sides();
    let wide = (last - first) * UNITS / layout.height as f64;
    (wide / WIDE).min(FULL)
}

/// Where to tap to open the list, on the screen with the army.
pub fn tab(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let size = SIZE * scale(frame.layout());
    scene.search(TAB, size, TABS, FIT).map(|found| found.at)
}

/// The buttons to use an army, from top to bottom, as places to tap. Only those
/// of armies that can also be edited, so not the ones in the cookbook.
pub fn uses(frame: &Frame, lettering: &Lettering) -> Vec<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let scale = scale(frame.layout());
    let size = SIZE * scale;
    let text = Text::at("Use", USES.from, size);
    let editable = |button: &Found| {
        let below = scene.origin(&text, *button);
        let below = below.plus(scene.wide(&text) / 2.0, EDIT * scale);
        scene.shows(&Text::at("Edit", below, size).off(4.0, 4.0))
    };
    let mut uses = scene.all("Use", size, USES, FIT);
    uses.retain(editable);
    uses.sort_by(|a, b| a.at.1.total_cmp(&b.at.1));
    uses.into_iter().map(|button| button.at).collect()
}

/// Which army a button belongs to, from 0, if the list was scrolled by some
/// pixels.
pub fn place(button: f64, scrolled: f64, layout: Layout) -> usize {
    let (unit, scale) = (layout.height as f64 / UNITS, scale(layout));
    let middle = UNITS / 2.0;
    let first = middle + (FIRST - middle) * scale;
    let rows = (button + scrolled - first * unit) / (APART * scale * unit);
    rows.round().max(0.0) as usize
}

/// How far the list was scrolled between two looks, in pixels, if it was about
/// `expected`. `None` if there's no army to tell it by.
pub fn scrolled(
    before: &[(f64, f64)],
    after: &[(f64, f64)],
    expected: f64,
    layout: Layout,
) -> Option<f64> {
    let apart = APART * scale(layout) * layout.height as f64 / UNITS;
    let by = before.first()?.1 - after.first()?.1;
    // All look the same, so it can be some rows more or less.
    Some(by + ((expected - by) / apart).round() * apart)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_armies_while_scrolling() {
        // At a height of 640 a unit is a pixel.
        let layout = Layout {
            width: 1138,
            height: 640,
            inset: 0,
        };
        let apart = APART * scale(layout);
        let list = |scrolled: f64| -> Vec<(f64, f64)> {
            let all = (0..6).map(|i| (0.0, FIRST + f64::from(i) * apart - scrolled));
            all.filter(|(_, y)| (110.0..550.0).contains(y)).collect()
        };
        let mut at = 0.0;
        let mut seen = Vec::new();
        for by in [0.0, 150.0, 260.0, 190.0, 210.0] {
            let before = list(at);
            let real = at + by;
            let after = list(real);
            at += scrolled(&before, &after, 200.0 * f64::from(by > 0.0), layout).unwrap();
            assert!((at - real).abs() < 1e-6);
            seen.extend(after.iter().map(|(_, y)| place(*y, at, layout)));
        }
        seen.dedup();
        assert_eq!(seen[..2], [0, 1]);
        assert_eq!(seen.iter().max(), Some(&5));
        assert_eq!(scrolled(&[], &list(0.0), 0.0, layout), None);
    }
}
