//! The list of armies the player has saved, which the game calls recipes.

use coc_game::Frame;

use crate::text::lettering::{Lettering, UNITS, gray};

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// The size of all texts here, in units.
const SIZE: f64 = 12.75;
/// From an army's button to use it down to the one to edit it, in units.
const EDIT: f64 = 51.5;
/// From one army to the next, and where the first one's button is if the list
/// isn't scrolled.
const APART: f64 = 214.2;
const FIRST: f64 = 164.6;

/// Where to tap to open the list, on the screen with the army.
pub fn tab(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let (text, half) = drawn(lettering, "Saved Recipes", unit);
    let from = (
        (frame.width as f64 * 0.3 - half) as i64,
        (50.0 * unit) as i64,
    );
    let to = (
        (frame.width as f64 * 0.7 - half) as i64,
        (90.0 * unit) as i64,
    );
    let (fit, x, y) = text.best(&gray(frame), from, to);
    (fit > FIT).then_some((x as f64 + half, y as f64 - 0.36 * SIZE * unit))
}

/// The buttons to use an army, from top to bottom, as places to tap. Only those
/// of armies that can also be edited, so not the ones in the cookbook.
pub fn uses(frame: &Frame, lettering: &Lettering) -> Vec<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    let (text, half) = drawn(lettering, "Use", unit);
    let (edit, edit_half) = drawn(lettering, "Edit", unit);
    let (left, right) = (
        (frame.width as f64 * 0.7) as i64,
        frame.width as i64 - (60.0 * unit) as i64,
    );
    let mut out: Vec<(f64, f64)> = Vec::new();
    // They're further apart than this, so there's one at most in each part.
    let part = (40.0 * unit) as i64;
    let (top, bottom) = ((110.0 * unit) as i64, (560.0 * unit) as i64);
    for y in (top..bottom).step_by(part as usize) {
        let (fit, x, y) = text.best(&gray, (left, y), (right, (y + part).min(bottom)));
        if fit < FIT {
            continue;
        }
        let middle = x as f64 + half;
        let below = ((middle - edit_half) as i64, y + (EDIT * unit) as i64);
        let near = (4.0 * unit) as i64;
        let (from, to) = (
            (below.0 - near, below.1 - near),
            (below.0 + near, below.1 + near),
        );
        // At the end of a part the same one can be seen twice.
        let new = out
            .last()
            .is_none_or(|(_, last)| y as f64 - last > 40.0 * unit);
        if new && edit.best(&gray, from, to).0 > FIT {
            out.push((middle, y as f64 - 0.36 * SIZE * unit));
        }
    }
    out
}

/// Which army a button belongs to, from 0, if the list was scrolled by some
/// pixels.
pub fn place(button: f64, scrolled: f64, height: usize) -> usize {
    let unit = height as f64 / UNITS;
    let rows = (button + scrolled - FIRST * unit) / (APART * unit);
    rows.round().max(0.0) as usize
}

/// How far the list was scrolled between two looks, in pixels, if it was about
/// `expected`. `None` if there's no army to tell it by.
pub fn scrolled(
    before: &[(f64, f64)],
    after: &[(f64, f64)],
    expected: f64,
    height: usize,
) -> Option<f64> {
    let apart = APART * height as f64 / UNITS;
    let by = before.first()?.1 - after.first()?.1;
    // All look the same, so it can be some rows more or less.
    Some(by + ((expected - by) / apart).round() * apart)
}

fn drawn(lettering: &Lettering, text: &str, unit: f64) -> (crate::text::lettering::Shape, f64) {
    let wide: f64 = text.chars().map(|letter| lettering.advance(letter)).sum();
    let size = SIZE * unit;
    (
        lettering.draw(text, 0.0, 0.0, size, unit),
        wide * size / 2.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_armies_while_scrolling() {
        // At a height of 640 a unit is a pixel.
        let list = |scrolled: f64| -> Vec<(f64, f64)> {
            let all = (0..6).map(|i| (0.0, FIRST + f64::from(i) * APART - scrolled));
            all.filter(|(_, y)| (110.0..550.0).contains(y)).collect()
        };
        let mut at = 0.0;
        let mut seen = Vec::new();
        for by in [0.0, 150.0, 260.0, 190.0, 210.0] {
            let before = list(at);
            let real = at + by;
            let after = list(real);
            at += scrolled(&before, &after, 200.0 * f64::from(by > 0.0), 640).unwrap();
            assert!((at - real).abs() < 1e-6);
            seen.extend(after.iter().map(|(_, y)| place(*y, at, 640)));
        }
        seen.dedup();
        assert_eq!(seen[..2], [0, 1]);
        assert_eq!(seen.iter().max(), Some(&5));
        assert_eq!(scrolled(&[], &list(0.0), 0.0, 640), None);
    }
}
