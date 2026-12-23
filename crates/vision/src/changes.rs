//! How much a frame differs from an earlier one, place by place, however heavy
//! hits shake the camera.

use coc_game::Frame;

/// Differences are kept for squares of this many frame pixels.
const STEP: usize = 4;
/// How far around a place counts, in pixels of the small picture.
const AROUND: (usize, usize) = (2, 3);
/// Weights of a blur by one pixel, from the middle outwards.
const BLUR: [f32; 4] = [0.399_050, 0.242_036, 0.054_006, 0.004_433];

/// A frame at half its size and blurred, so noise of the video doesn't count.
#[derive(Clone)]
pub struct Small {
    w: usize,
    h: usize,
    pixels: Vec<u8>,
}

impl Small {
    pub fn new(frame: &Frame) -> Self {
        let (w, h) = (frame.width / 2, frame.height / 2);
        let mut pixels = vec![0.0f32; w * h * 3];
        for y in 0..h {
            for x in 0..w * 3 {
                let at = |dy, dx| {
                    let from = ((y * 2 + dy) * frame.width + x / 3 * 2 + dx) * 3 + x % 3;
                    f32::from(frame.pixels[from])
                };
                pixels[y * w * 3 + x] = (at(0, 0) + at(0, 1) + at(1, 0) + at(1, 1)) / 4.0;
            }
        }
        // First across, then down.
        let across = blurred(&pixels, 3, |x| (x / 3 % w, w), w * h * 3);
        let both = blurred(&across, w * 3, |x| (x / (w * 3), h), w * h * 3);
        let pixels = both.iter().map(|v| v.round() as u8).collect();
        Self { w, h, pixels }
    }
}

/// Blurs along one direction, in which neighbors are `next` apart. `place` says how
/// far along a value is, and how long the line.
fn blurred(
    from: &[f32],
    next: usize,
    place: impl Fn(usize) -> (usize, usize),
    n: usize,
) -> Vec<f32> {
    let one = |i: usize| {
        let (at, length) = place(i);
        let start = i - at * next;
        let value = |k: isize| from[start + mirrored(at as isize + k, length) * next];
        (1..4).fold(BLUR[0] * from[i], |sum, k| {
            sum + BLUR[k as usize] * (value(k) + value(-k))
        })
    };
    (0..n).map(one).collect()
}

/// Beyond the edge the picture goes on mirrored.
fn mirrored(at: isize, length: usize) -> usize {
    let last = length as isize - 1;
    let at = at.abs();
    (if at > last { 2 * last - at } else { at }).clamp(0, last) as usize
}

/// How different two frames are, from 0 to 255.
pub struct Changes {
    w: usize,
    h: usize,
    values: Vec<u8>,
}

impl Changes {
    /// # Panics
    /// If the frames have different sizes.
    pub fn between(a: &Small, b: &Small) -> Self {
        assert_eq!((a.w, a.h), (b.w, b.h));
        let step = STEP / 2;
        let (w, h) = (a.w.div_ceil(step), a.h.div_ceil(step));
        let mut values = vec![u8::MAX; w * h];
        let mut apart = vec![0u8; a.w * a.h];
        for (dx, dy) in (-1..=1).flat_map(|y| (-1..=1).map(move |x| (x, y))) {
            differ(a, b, (dx, dy), &mut apart);
            for (row, out) in values.chunks_exact_mut(w).enumerate() {
                let near = |k: usize| {
                    let y = (row * step + k) as isize - AROUND.1 as isize;
                    &apart[mirrored(y, a.h) * a.w..][..a.w]
                };
                let mut sums = vec![0u16; a.w];
                for k in 0..=2 * AROUND.1 {
                    for (sum, v) in sums.iter_mut().zip(near(k)) {
                        *sum += u16::from(*v);
                    }
                }
                for (x, out) in out.iter_mut().enumerate() {
                    let all = (0..=2 * AROUND.0).map(|k| {
                        let x = (x * step + k) as isize - AROUND.0 as isize;
                        u32::from(sums[mirrored(x, a.w)])
                    });
                    let places = (2 * AROUND.0 + 1) * (2 * AROUND.1 + 1);
                    *out = (*out).min((all.sum::<u32>() / places as u32) as u8);
                }
            }
        }
        Self { w, h, values }
    }

    /// The larger of both, everywhere.
    pub fn most(mut self, other: &Self) -> Self {
        for (a, b) in self.values.iter_mut().zip(&other.values) {
            *a = (*a).max(*b);
        }
        self
    }

    /// At a place in frame pixels. Beyond the edge it's like at the edge.
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let place = |v: f64, end: usize| ((v / STEP as f64).max(0.0) as usize).min(end - 1);
        f64::from(self.values[place(y, self.h) * self.w + place(x, self.w)])
    }
}

/// The largest difference of the three colors, with the second picture moved.
fn differ(a: &Small, b: &Small, (dx, dy): (isize, isize), out: &mut [u8]) {
    let within = |v: isize, end: usize| v.clamp(0, end as isize - 1) as usize;
    for y in 0..a.h {
        let ours = &a.pixels[y * a.w * 3..][..a.w * 3];
        let theirs = &b.pixels[within(y as isize - dy, b.h) * b.w * 3..][..b.w * 3];
        for (x, out) in out[y * a.w..][..a.w].iter_mut().enumerate() {
            let other = within(x as isize - dx, b.w) * 3;
            let colors = (0..3).map(|c| ours[x * 3 + c].abs_diff(theirs[other + c]));
            *out = colors.max().unwrap_or(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(paint: impl Fn(usize, usize) -> u8) -> Frame {
        let places = (0..48).flat_map(|y| (0..64).map(move |x| (x, y)));
        Frame::new(64, 48, places.flat_map(|(x, y)| [paint(x, y); 3]).collect())
    }

    #[test]
    fn a_shaking_camera_is_no_change_but_a_unit_is() {
        let ground = |x: usize, y: usize| {
            if (x / 8 + y / 8).is_multiple_of(2) {
                90
            } else {
                130
            }
        };
        let before = Small::new(&frame(ground));
        let shaken = Small::new(&frame(|x, y| ground(x + 2, y)));
        let changes = Changes::between(&shaken, &before);
        assert!(changes.at(30.0, 20.0) < 3.0);
        let unit = |x: usize, y: usize| (24..40).contains(&x) && (16..32).contains(&y);
        let there = Small::new(&frame(|x, y| if unit(x, y) { 250 } else { ground(x, y) }));
        let changes = Changes::between(&there, &before);
        assert!(changes.at(32.0, 24.0) > 60.0);
        assert!(changes.at(4.0, 4.0) < 3.0);
    }
}
