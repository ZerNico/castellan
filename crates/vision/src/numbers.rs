//! Reads numbers. Where a number starts, its size and how far every digit moves
//! the next one are known, so it's read digit by digit instead of searched for.

use crate::lettering::{Lettering, UNITS};
use crate::plane::Plane;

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

/// The loot a scouted base offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loot {
    pub gold: u32,
    pub elixir: u32,
    /// `None` if the base has none.
    pub dark_elixir: Option<u32>,
}

/// Where the first digits of gold, elixir and dark elixir are while scouting, normally and
/// when an event multiplies the loot, which makes the numbers yellow, too.
const LOOT: [[Field; 3]; 2] = [
    [loot(60.4, 92.8), loot(59.4, 128.8), loot(58.8, 164.5)],
    [loot(59.3, 98.0), loot(58.6, 134.1), loot(58.6, 169.7)],
];

/// How much further right, and lower or higher, the dark elixir can be, in units.
const OFF: (f64, f64) = (1.4, 2.7);

const fn loot(x: f64, baseline: f64) -> Field {
    Field {
        x,
        baseline,
        size: 14.0,
        from_right: false,
    }
}

impl Lettering {
    /// The loot on a gray picture of a scouted base, once the clouds are thin enough.
    pub fn loot(&self, gray: &Plane) -> Option<Loot> {
        LOOT.iter().find_map(|[gold, elixir, dark]| {
            Some(Loot {
                gold: self.number(gray, *gold)?,
                elixir: self.number(gray, *elixir)?,
                dark_elixir: self.dark(gray, *dark),
            })
        })
    }

    /// The dark elixir, which is a little higher or lower on some screens. At the
    /// wrong place a single digit can still fit.
    fn dark(&self, gray: &Plane, field: Field) -> Option<u32> {
        let (right, down) = OFF;
        let read = [(0.0, 0.0), (right, down), (right, -down)].map(|(right, down)| {
            let (x, baseline) = (field.x + right, field.baseline + down);
            self.number(
                gray,
                Field {
                    x,
                    baseline,
                    ..field
                },
            )
        });
        let read = read.into_iter().rev().flatten();
        read.max_by_key(|n| n.checked_ilog10())
    }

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
        // The first digit shows where exactly the line is, the others follow.
        let (mut near, mut dx, mut dy) = (2, 0.0, 0.0);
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
                let (fit, u, v) = shape.best(gray, (-near, -near), (near, near));
                if fit > best.0 {
                    best = (fit, Some((digit, width, u, v)));
                }
            }
            let (digit, width, u, v) = best.1?;
            if done == 0 {
                (near, dx, dy) = (1, u as f64, v as f64);
            }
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
