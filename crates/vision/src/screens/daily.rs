//! The daily reward, whose window only closes once it's claimed.

use coc_game::Frame;

use crate::pixels::patches::patches;

/// The upper half of the button to claim, the only green in the window. Which place
/// it has depends on the day.
const GREEN: [u8; 3] = [206, 241, 135];
const SHADE: u8 = 14;
/// Where it can be, in parts of the screen's height, and how much of it there is at
/// least, in parts of the height squared.
const ROWS: (f64, f64) = (0.3, 0.85);
const LEAST: f64 = 0.0012;

/// Where to tap to claim it. `None` if it's claimed.
pub fn claim(frame: &Frame) -> Option<(f64, f64)> {
    let height = frame.height as f64;
    let rows = (ROWS.0 * height) as usize..(ROWS.1 * height) as usize;
    let pixels = frame.pixels.chunks_exact(3).enumerate();
    let green = pixels.map(|(i, pixel)| {
        let is_green = pixel.iter().zip(GREEN).all(|(a, b)| a.abs_diff(b) < SHADE);
        is_green && rows.contains(&(i / frame.width))
    });
    let green: Vec<bool> = green.collect();
    // Trees and bushes beside the window have some of it, too.
    let all = patches(&green, frame.width, frame.height).into_iter();
    let button = all.max_by_key(|patch| patch.count)?;
    let middle = |from: usize, to: usize| f64::midpoint(from as f64, to as f64);
    let at = (
        middle(button.left, button.right),
        middle(button.top, button.bottom),
    );
    (button.count as f64 > LEAST * height * height).then_some(at)
}
