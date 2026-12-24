//! Resizing with a triangle filter as wide as the scale, like Pillow's
//! `BILINEAR`. The detector was trained on images made that way.

use coc_game::Frame;

/// For every target pixel its first source pixel and their weights.
fn weights(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let scale = from as f64 / to as f64;
    let reach = scale.max(1.0);
    (0..to)
        .map(|i| {
            let center = (i as f64 + 0.5) * scale;
            let first = (center - reach + 0.5).max(0.0) as usize;
            let last = ((center + reach + 0.5) as usize).min(from);
            let raw: Vec<f64> = (first..last)
                .map(|p| (1.0 - ((p as f64 + 0.5 - center) / reach).abs()).max(0.0))
                .collect();
            let sum: f64 = raw.iter().sum();
            (first, raw.iter().map(|w| (w / sum) as f32).collect())
        })
        .collect()
}

/// The square of `side` pixels at (`left`, `top`), as `size` by `size` RGB.
pub fn square(frame: &Frame, left: usize, top: usize, side: usize, size: usize) -> Vec<u8> {
    resized(frame, (left, top), (side, side), (size, size))
}

/// A small copy to show, at most this wide.
pub fn preview(frame: &Frame, width: usize) -> Frame {
    let width = width.min(frame.width);
    let height = frame.height * width / frame.width;
    let whole = (frame.width, frame.height);
    Frame::new(width, height, shrink(frame, whole, (width, height)))
}

/// The upper left part of the frame in another size, as RGB.
pub fn shrink(frame: &Frame, part: (usize, usize), size: (usize, usize)) -> Vec<u8> {
    resized(frame, (0, 0), part, size)
}

fn resized(
    frame: &Frame,
    (left, top): (usize, usize),
    (wide, high): (usize, usize),
    (w, h): (usize, usize),
) -> Vec<u8> {
    let (across, down) = (weights(wide, w), weights(high, h));
    let round = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u8;
    let mut rows = vec![0; high * w * 3];
    for y in 0..high {
        let line = &frame.pixels[((top + y) * frame.width + left) * 3..][..wide * 3];
        for (x, (first, weights)) in across.iter().enumerate() {
            for c in 0..3 {
                let v = weights.iter().enumerate();
                let sum = v
                    .map(|(i, w)| w * f32::from(line[(first + i) * 3 + c]))
                    .sum();
                rows[(y * w + x) * 3 + c] = round(sum);
            }
        }
    }
    let mut out = vec![0; w * h * 3];
    for (y, (first, weights)) in down.iter().enumerate() {
        for x in 0..w * 3 {
            let v = weights.iter().enumerate();
            let sum = v
                .map(|(i, weight)| weight * f32::from(rows[(first + i) * w * 3 + x]))
                .sum();
            out[y * w * 3 + x] = round(sum);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_flat_color_and_averages_stripes() {
        let flat = Frame::new(9, 9, vec![77; 243]);
        assert!(square(&flat, 1, 1, 8, 5).iter().all(|&v| v == 77));
        let stripes = (0..64).flat_map(|i| [if i % 2 == 0 { 0 } else { 200 }; 3]);
        let small = square(&Frame::new(8, 8, stripes.collect()), 0, 0, 8, 2);
        assert!(small.iter().all(|v| (85..=115).contains(v)), "{small:?}");
    }
}
