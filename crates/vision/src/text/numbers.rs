//! Reads numbers. Where a number starts, its size and how far every digit moves
//! the next one are known, so it's read digit by digit instead of searched for.

use crate::pixels::plane::Plane;
use crate::text::lettering::{Lettering, UNITS};

/// How well a digit has to fit, from -1 to 1.
const FIT: f32 = 0.7;
/// How far a number can be from its place, aside and up or down, in units.
const OFF: (f64, f64) = (1.8, 3.5);
/// How well something fits that may be a digit, and how bright it is.
const LIKE: f32 = 0.6;
const LIT: f32 = 200.0;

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

/// Where digits are read, in pixels.
#[derive(Clone, Copy)]
struct Line {
    /// Where the next digit starts, or ends if it's read from the right.
    x: f64,
    y: f64,
    size: f64,
    pixel: f64,
    from_right: bool,
}

struct Digit {
    value: u32,
    width: f64,
    /// How far it's from where it was looked for.
    off: (i64, i64),
    /// How bright it is, from 0 to 255.
    light: f32,
}

impl Lettering {
    /// The number in a field of a gray picture, or `None` if there's none.
    pub fn number(&self, gray: &Plane, field: Field) -> Option<u32> {
        // How many digits it has tells where the gaps between thousands are. The
        // longest one that fits everywhere is right: shorter ones miss digits.
        let (count, value, end) = (1..=9).rev().find_map(|n| {
            self.read(gray, field, n)
                .map(|(value, end)| (n, value, end))
        })?;
        // If there's something like another digit next to it, that one couldn't be read. Then it's
        // better to know nothing than a wrong number.
        let space = self.advance(' ') * end.size;
        let after = Line {
            x: end.x + if field.from_right { -space } else { space },
            ..end
        };
        // A group of three is followed by a gap. Seen from the left, a shorter one is, too.
        let close = count % 3 != 0;
        let far = !field.from_right || !close;
        let near = ((OFF.0 * end.pixel).round() as i64, end.pixel.round() as i64);
        let is_one = |line| {
            let digit = self.digit(gray, line, near, LIKE);
            digit.is_some_and(|digit| digit.light > LIT)
        };
        let goes_on = close && is_one(end) || far && is_one(after);
        (!goes_on).then_some(value)
    }

    /// The number in a field if it has `count` digits.
    pub(crate) fn number_of(&self, gray: &Plane, field: Field, count: usize) -> Option<u32> {
        self.read(gray, field, count).map(|(value, _)| value)
    }

    /// Also where another digit would follow.
    fn read(&self, gray: &Plane, field: Field, count: usize) -> Option<(u32, Line)> {
        let pixel = gray.height as f64 / UNITS;
        let mut line = Line {
            x: field.x * pixel,
            y: field.baseline * pixel,
            size: field.size * pixel,
            pixel,
            from_right: field.from_right,
        };
        let on = |by: f64| if field.from_right { -by } else { by };
        let mut value = 0;
        // The first digit shows where exactly the line is, which is a few pixels lower on some
        // bases. The others follow, each a bit off, because some pairs are closer together.
        let (aside, low) = (OFF.0 * pixel, OFF.1 * pixel);
        let mut near = (aside.round() as i64, low.round() as i64);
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
                line.x += on(self.advance(' ') * line.size);
            }
            let digit = self.digit(gray, line, near, FIT)?;
            near.1 = pixel.round() as i64;
            value += digit.value * 10u32.pow(after as u32);
            line.x += on(digit.width) + digit.off.0 as f64;
            line.y += digit.off.1 as f64;
        }
        Some((value, line))
    }

    /// The digit that fits best, up to `near` pixels aside and up or down.
    fn digit(&self, gray: &Plane, line: Line, near: (i64, i64), least: f32) -> Option<Digit> {
        let mut best = (least, None);
        for value in 0..10 {
            let letter = char::from_digit(value, 10)?;
            let width = self.advance(letter) * line.size;
            let left = if line.from_right {
                line.x - width
            } else {
                line.x
            };
            let shape = self.draw(&letter.to_string(), left, line.y, line.size, line.pixel);
            let (fit, u, v) = shape.best(gray, (-near.0, -near.1), near);
            if fit > best.0 {
                let off = (u, v);
                let light = shape.brightness(gray, u, v);
                best = (
                    fit,
                    Some(Digit {
                        value,
                        width,
                        off,
                        light,
                    }),
                );
            }
        }
        best.1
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
