//! Pixels of a kind: how much of a place they fill, and groups of them.

use coc_game::Frame;

/// How much of a square around a place, `half` to each side, has such a color, from 0 to 1.
pub fn filled(frame: &Frame, (x, y): (f64, f64), half: f64, is: fn([u8; 3]) -> bool) -> f64 {
    let range =
        |at: f64, end: usize| (at - half).max(0.0) as usize..((at + half) as usize).min(end);
    let rows = range(y, frame.height);
    let all = rows.flat_map(|y| range(x, frame.width).map(move |x| (x, y)));
    let count = all.filter(|(x, y)| is(frame.pixel(*x, *y))).count();
    count as f64 / (2.0 * half).powi(2)
}

/// Marked pixels that belong together, and the box around them.
pub struct Patch {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
    pub count: usize,
}

pub fn patches(marked: &[bool], w: usize, h: usize) -> Vec<Patch> {
    let mut seen = vec![false; w * h];
    let (mut out, mut open) = (Vec::new(), Vec::new());
    for start in 0..w * h {
        if !marked[start] || seen[start] {
            continue;
        }
        let (x, y) = (start % w, start / w);
        let mut patch = Patch {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
            count: 0,
        };
        seen[start] = true;
        open.push(start);
        while let Some(i) = open.pop() {
            let (x, y) = (i % w, i / w);
            patch.count += 1;
            patch.left = patch.left.min(x);
            patch.right = patch.right.max(x + 1);
            patch.bottom = patch.bottom.max(y + 1);
            patch.top = patch.top.min(y);
            // Small gaps don't matter.
            for ny in y.saturating_sub(2)..(y + 3).min(h) {
                for nx in x.saturating_sub(2)..(x + 3).min(w) {
                    let next = ny * w + nx;
                    if marked[next] && !seen[next] {
                        seen[next] = true;
                        open.push(next);
                    }
                }
            }
        }
        out.push(patch);
    }
    out
}
