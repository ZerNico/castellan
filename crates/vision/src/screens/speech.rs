//! What someone from the game says, like when it introduces something new. It holds up
//! everything else until it's answered.

use coc_game::Frame;

use crate::pixels::patches::{Patch, patches};
use crate::text::lettering::UNITS;

/// How large the bubble is at least, in units, and how much of the box around it is white.
const WIDE: f64 = 150.0;
const HIGH: f64 = 70.0;
const FILLS: f64 = 0.45;
/// How far below the bubble's upper edge it's as wide as it gets, without its tip.
const BELOW: f64 = 0.12;
/// Every corner has a golden ornament this large, with at least this much gold.
const ORNAMENT: f64 = 34.0;
const GOLD: f64 = 25.0;
/// How much green its button has at least.
const BUTTON: f64 = 800.0;

/// Where to tap to answer: the bubble's button, or the bubble itself if it has none.
pub fn answer(frame: &Frame) -> Option<(f64, f64)> {
    let (w, h) = (frame.width, frame.height);
    let unit = h as f64 / UNITS;
    let pixels = frame.pixels.chunks_exact(3);
    let white: Vec<bool> = pixels.map(|p| p.iter().all(|v| *v > 244)).collect();
    patches(&white, w, h).into_iter().find_map(|patch| {
        let Patch { top, bottom, .. } = patch;
        let (wide, high) = (patch.right - patch.left, bottom - top);
        let full = patch.count as f64 / (wide * high) as f64;
        if (wide as f64) < WIDE * unit || (high as f64) < HIGH * unit || full < FILLS {
            return None;
        }
        let row = top + (BELOW * high as f64) as usize;
        let mut across = (patch.left..patch.right).filter(|x| white[row * w + x]);
        let left = across.next()?;
        let right = across.next_back()? + 1;
        let count = |[x0, y0, x1, y1]: [usize; 4], is: fn([u8; 3]) -> bool| {
            let all = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y)));
            let hits = all.filter(|(x, y)| is(frame.pixel(*x, *y)));
            hits.fold((0.0, 0.0, 0.0), |(n, a, b), (x, y)| {
                (n + 1.0, a + x as f64, b + y as f64)
            })
        };
        let size = (ORNAMENT * unit) as usize;
        let (inner, lower) = (right.checked_sub(size)?, bottom.checked_sub(size)?);
        let ornate = [(left, top), (inner, top), (left, lower), (inner, lower)]
            .into_iter()
            .all(|(x, y)| count([x, y, x + size, y + size], is_gold).0 > GOLD * unit * unit);
        if !ornate {
            return None;
        }
        let (n, x, y) = count([left, top, right, bottom], is_green);
        if n > BUTTON * unit * unit {
            return Some((x / n, y / n));
        }
        Some(((left + right) as f64 / 2.0, (top + bottom) as f64 / 2.0))
    })
}

fn is_gold([r, g, b]: [u8; 3]) -> bool {
    r > 200 && (140..215).contains(&g) && (60..150).contains(&b)
}

fn is_green([r, g, b]: [u8; 3]) -> bool {
    g > r.saturating_add(20) && g > b.saturating_add(60)
}
