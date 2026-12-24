//! Whose village is open, by the name at the top left. Names can be in any language, so they
//! aren't read, only compared with how one looked before.

use coc_game::Frame;

use crate::text::lettering::UNITS;

/// Where a name is, in units: from the left, from the top, how wide and how high.
const PLACE: [f64; 4] = [108.4, 44.4, 168.9, 30.2];
/// How bright a letter is.
const WHITE: u8 = 235;
/// About a letter's width in units. Names are compared in pieces of that size, because a single
/// letter can be all that's different.
const PIECE: f64 = 11.0;
/// Fewer white pixels than this, in square units, are no name.
const LEAST: f64 = 40.0;

/// The part with the name, with white letters on black. `None` if there's nothing.
pub fn read(frame: &Frame) -> Option<Frame> {
    let unit = frame.height as f64 / UNITS;
    let [left, top, wide, high] = PLACE.map(|units| (units * unit).round() as usize);
    if left + wide > frame.width {
        return None;
    }
    let white = |x: usize, y: usize| {
        let at = ((top + y) * frame.width + left + x) * 3;
        frame.pixels[at..at + 3].iter().all(|part| *part >= WHITE)
    };
    let places = (0..high).flat_map(|y| (0..wide).map(move |x| (x, y)));
    let ink: Vec<bool> = places.map(|(x, y)| white(x, y)).collect();
    let count = ink.iter().filter(|white| **white).count();
    let pixels = ink.iter().flat_map(|white| [u8::from(*white) * 255; 3]);
    (count as f64 > LEAST * unit * unit).then(|| Frame::new(wide, high, pixels.collect()))
}

/// How alike pieces of the same name are at least, and of different ones at most. It's over 0.55
/// on real pictures, and for the likes of 6 and 8 up to 0.45.
const SAME: f32 = 0.5;
const OTHER: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Same,
    Other,
    Unclear,
}

pub fn compare(a: &Frame, b: &Frame) -> Match {
    match alike(a, b) {
        Some(alike) if alike > SAME => Match::Same,
        Some(alike) if alike < OTHER => Match::Other,
        _ => Match::Unclear,
    }
}

/// How alike two names are where they're least alike, from 0 to 1. `None` if they're from
/// screens of another size.
fn alike(a: &Frame, b: &Frame) -> Option<f32> {
    if (a.width, a.height) != (b.width, b.height) {
        return None;
    }
    let shifts = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)));
    let alike = shifts.map(|shift| worst_piece(a, b, shift));
    Some(alike.fold(0.0, f32::max))
}

fn worst_piece(a: &Frame, b: &Frame, (dx, dy): (i64, i64)) -> f32 {
    let (w, h) = (a.width as i64, a.height as i64);
    let ink = |frame: &Frame, x: i64, y: i64| {
        (0..w).contains(&x) && (0..h).contains(&y) && frame.pixels[((y * w + x) * 3) as usize] > 0
    };
    // How many are in both and in either, in each column.
    let columns: Vec<(u32, u32)> = (0..w)
        .map(|x| {
            let pairs = (0..h).map(|y| (ink(a, x, y), ink(b, x + dx, y + dy)));
            pairs.fold((0, 0), |(both, either), (one, other)| {
                (
                    both + u32::from(one && other),
                    either + u32::from(one || other),
                )
            })
        })
        .collect();
    let unit = PLACE[3] / h as f64;
    let piece = (PIECE / unit).round() as usize;
    let least = (piece * piece / 12) as u32;
    let pieces = columns.windows(piece).map(|columns| {
        let sum = |all: (u32, u32), one: &(u32, u32)| (all.0 + one.0, all.1 + one.1);
        columns.iter().fold((0, 0), sum)
    });
    let shares = pieces
        .filter(|(_, either)| *either >= least)
        .map(|(both, either)| both as f32 / either as f32);
    shares.fold(1.0, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen with bars as letters, by where they start and how high they are.
    fn screen(letters: &[(usize, usize)]) -> Frame {
        let (w, h) = (1280, 720);
        let mut pixels = vec![90; w * h * 3];
        for (left, high) in letters {
            for y in 56..56 + high {
                let from = (y * w + 124 + left) * 3;
                pixels[from..from + 12].fill(255);
            }
        }
        Frame::new(w, h, pixels)
    }

    #[test]
    fn one_letter_is_enough_to_tell_names_apart() {
        let name = |letters: &[(usize, usize)]| read(&screen(letters)).unwrap();
        let first = name(&[(0, 18), (14, 12), (28, 18), (42, 18)]);
        let moved = name(&[(1, 18), (15, 12), (29, 18), (43, 18)]);
        assert_eq!(compare(&first, &moved), Match::Same);
        let longer = name(&[(0, 18), (14, 12), (28, 18), (42, 18), (56, 18)]);
        let other = name(&[(0, 18), (14, 12), (28, 18), (42, 5)]);
        assert_eq!(compare(&first, &longer), Match::Other);
        assert_eq!(compare(&first, &other), Match::Other);
        assert!(read(&screen(&[])).is_none());
        let small = Frame::new(10, 10, vec![0; 300]);
        assert_eq!(compare(&first, &small), Match::Unclear);
    }
}
