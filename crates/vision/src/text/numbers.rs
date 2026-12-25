//! Reads numbers. Where a number starts, its size and how far every digit moves
//! the next one are known, so it's read digit by digit instead of searched for.

use crate::pixels::plane::Plane;
use crate::text::lettering::{Lettering, UNITS};

/// How well a digit has to fit, from -1 to 1.
const FIT: f32 = 0.7;

/// Where a number is written, in units from the screen's top left corner.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub x: f64,
    /// The line the digits stand on.
    pub baseline: f64,
    pub size: f64,
    /// Whether `x` is where the number ends instead of where it starts.
    pub from_right: bool,
}

impl Lettering {
    /// The number in a field of a gray picture, or `None` if there's none.
    pub fn number(&self, gray: &Plane, field: Field) -> Option<u32> {
        // How many digits it has tells where the gaps between thousands are. The
        // longest one that fits everywhere is right: shorter ones miss digits.
        (1..=9).rev().find_map(|n| self.number_of(gray, field, n))
    }

    /// The number in a field if it has `count` digits.
    pub(crate) fn number_of(&self, gray: &Plane, field: Field, count: usize) -> Option<u32> {
        let pixel = gray.height as f64 / UNITS;
        let size = field.size * pixel;
        let (mut x, y) = (field.x * pixel, field.baseline * pixel);
        let mut value = 0;
        // The first digit shows where exactly the line is, which is a few pixels lower on some
        // bases. The others follow, each a bit off, because some pairs are closer together.
        let (mut near, mut dx, mut dy) = ((2, 4), 0.0, 0.0);
        for done in 0..count {
            // Digits to the right of this one.
            let after = if field.from_right {
                done
            } else {
                count - done - 1
            };
            let gap = if field.from_right {
                after % 3 == 0
            } else {
                after % 3 == 2
            };
            if done > 0 && gap {
                let space = self.advance(' ') * size;
                x += if field.from_right { -space } else { space };
            }
            let mut best = (FIT, None);
            for digit in 0..10 {
                let letter = char::from_digit(digit, 10)?;
                let width = self.advance(letter) * size;
                let left = if field.from_right { x - width } else { x };
                let shape = self.draw(&letter.to_string(), left + dx, y + dy, size, pixel);
                let (fit, u, v) = shape.best(gray, (-near.0, -near.1), near);
                if fit > best.0 {
                    best = (fit, Some((digit, width, u, v)));
                }
            }
            let (digit, width, u, v) = best.1?;
            (near, dx, dy) = ((2, 1), dx + u as f64, dy + v as f64);
            value += digit * 10u32.pow(after as u32);
            x += if field.from_right { -width } else { width };
        }
        Some(value)
    }
}

/// The game's way to write numbers.
pub(crate) fn spaced(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_have_gaps_between_thousands() {
        assert_eq!(super::spaced(300), "300");
        assert_eq!(super::spaced(2000), "2 000");
        assert_eq!(super::spaced(12_345_678), "12 345 678");
    }
}
