//! Groups of marked pixels.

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
