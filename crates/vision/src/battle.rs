//! Numbers of a running battle, of its result, and of the village's storages.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS};
use crate::numbers::{Field, Loot};
use crate::plane::Plane;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// The damage in a battle: where it ends, from the right, its line and size.
const DAMAGE: (f64, f64, f64) = (18.7, 488.9, 20.3);
/// The damage in the result, which is centered: its line and size.
const TOTAL: (f64, f64) = (112.2, 17.5);
/// The loot in the result: where it ends, from the middle, the first line, how
/// far the next ones are, and the size.
const GAINED: (f64, f64, f64, f64) = (21.8, 323.1, 47.1, 19.0);
/// The storages: where numbers end, from the right, their lines and size.
const STORED: (f64, [f64; 3], f64) = (57.4, [40.0, 83.6, 127.1], 14.1);
/// Where the third one's picture is, from the right and from the top.
const THIRD: (f64, f64) = (31.0, 121.0);

/// How a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub damage: u32,
    pub loot: Loot,
}

/// What a village has. Small ones have no dark elixir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stored {
    pub gold: u32,
    pub elixir: u32,
    pub dark_elixir: Option<u32>,
}

impl Lettering {
    /// How much of the base is destroyed, in percent, while attacking.
    pub fn damage(&self, gray: &Plane) -> Option<u32> {
        let (right, baseline, size) = DAMAGE;
        let field = Field {
            x: width(gray) - right - self.advance('%') * size,
            baseline,
            size,
            from_right: true,
        };
        self.number(gray, field).filter(|damage| *damage <= 100)
    }

    /// The numbers of a result, once they stopped counting up.
    pub fn outcome(&self, gray: &Plane) -> Option<Outcome> {
        let pixel = gray.height as f64 / UNITS;
        let middle = width(gray) / 2.0;
        let (line, size) = TOTAL;
        let fit = |damage: &u32| {
            let text = format!("{damage}%");
            let wide: f64 = text.chars().map(|letter| self.advance(letter)).sum();
            let x = (middle - wide * size / 2.0) * pixel;
            let shape = self.draw(&text, x, line * pixel, size * pixel, pixel);
            shape.best(gray, (-2, -2), (2, 2)).0
        };
        let all = (0..=100).map(|damage| (fit(&damage), damage));
        let (best, damage) = all.max_by(|a, b| a.0.total_cmp(&b.0))?;
        let (right, first, apart, size) = GAINED;
        let row = |i: f64| {
            let field = Field {
                x: middle + right,
                baseline: first + i * apart,
                size,
                from_right: true,
            };
            self.number(gray, field)
        };
        let loot = Loot {
            gold: row(0.0)?,
            elixir: row(1.0)?,
            dark_elixir: row(2.0),
        };
        (best > FIT).then_some(Outcome { damage, loot })
    }

    /// What's in the storages, at home.
    pub fn stored(&self, frame: &Frame, gray: &Plane) -> Option<Stored> {
        let (right, lines, size) = STORED;
        let row = |baseline| {
            let field = Field {
                x: width(gray) - right,
                baseline,
                size,
                from_right: true,
            };
            self.number(gray, field)
        };
        // Without dark elixir there are gems.
        let unit = frame.height as f64 / UNITS;
        let x = frame.width as f64 - THIRD.0 * unit;
        let at = ((THIRD.1 * unit) as usize * frame.width + x as usize) * 3;
        let dark = frame.pixels[at..at + 3].iter().all(|v| *v < 130);
        Some(Stored {
            gold: row(lines[0])?,
            elixir: row(lines[1])?,
            dark_elixir: if dark { row(lines[2]) } else { None },
        })
    }
}

/// The screen's width in units.
fn width(gray: &Plane) -> f64 {
    gray.width as f64 * UNITS / gray.height as f64
}
