//! The daily reward, whose window only closes once it's claimed.

use coc_game::Frame;

/// The upper half of the button to claim, the only green in the window. Which place
/// it has depends on the day.
const GREEN: [u8; 3] = [206, 241, 135];
const SHADE: u8 = 8;
/// Where it can be, in parts of the screen's height, and how much of it there is at
/// least, in parts of the height squared.
const ROWS: (f64, f64) = (0.3, 0.85);
const LEAST: f64 = 0.0012;

/// Where to tap to claim it. `None` if it's claimed.
pub fn claim(frame: &Frame) -> Option<(f64, f64)> {
    let height = frame.height as f64;
    let (top, bottom) = ((ROWS.0 * height) as usize, (ROWS.1 * height) as usize);
    let mut sum = (0.0, 0.0, 0.0);
    for (i, pixel) in frame.pixels.chunks_exact(3).enumerate() {
        let (x, y) = (i % frame.width, i / frame.width);
        let green = pixel.iter().zip(GREEN).all(|(a, b)| a.abs_diff(b) < SHADE);
        if green && (top..bottom).contains(&y) {
            sum = (sum.0 + 1.0, sum.1 + x as f64, sum.2 + y as f64);
        }
    }
    let (n, x, y) = sum;
    (n > LEAST * height * height).then(|| (x / n, y / n))
}
