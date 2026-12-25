//! Which unit is on a card, by comparing it with the game's own pictures.

use coc_game::Frame;

use crate::screens::cards::{Card, Kind, WIDTH, selected};
use crate::text::lettering::UNITS;

/// A picture as the asset extractor exports it.
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// The picture's center, in its pixels.
    pub origin: (f64, f64),
}

/// A unit's picture on its card.
pub struct Picture {
    pub name: String,
    pub kind: Kind,
    pub image: Image,
}

/// The line cards are placed on, and how far above it the selected one is.
const LINE: f64 = 580.0;
const RAISED: f64 = 1.9;
/// How much larger the selected card is.
const LARGER: f64 = 1.09;
/// Units per pixel of a picture, for all but the few larger ones.
const SCALE: f64 = 0.2275;
/// The same in the Builder Base: the line, and how large the pictures are there compared
/// to those at home.
const BUILDER_LINE: f64 = 578.4;
const BUILDER_SCALE: f64 = 0.977;
/// How those units' names start.
const BUILDER: &str = "BB ";
/// The part of a card without its count: from its middle, in units.
const AREA: (std::ops::Range<i32>, std::ops::Range<i32>) = (-32..33, -20..36);
/// More than this isn't the unit, but one without a picture.
const WORST: f32 = 30.0;

/// Where to look on a card and what color is there.
type Sample = (f64, f64, [f32; 3]);

pub struct Units {
    units: Vec<(String, Kind, Vec<Sample>)>,
}

impl Units {
    pub fn new(pictures: &[Picture]) -> Self {
        let units = pictures.iter().map(|picture| {
            let samples = samples(picture);
            (picture.name.clone(), picture.kind, samples)
        });
        Self {
            units: units.collect(),
        }
    }

    /// The name of a card's picture and how much the two differ.
    pub fn name(&self, frame: &Frame, card: &Card) -> Option<(&str, f32)> {
        let unit = frame.height as f64 / UNITS;
        let (scale, line) = if selected(frame, card.left) {
            (LARGER, LINE - RAISED)
        } else {
            (1.0, LINE)
        };
        let x = card.left as f64 + WIDTH / 2.0 * scale * unit;
        self.closest(frame, (x, line * unit), scale, |kind, name| {
            kind == card.kind && !name.starts_with(BUILDER)
        })
    }

    /// The name of a troop in the Builder Base, from its card's middle.
    pub fn builder_name(&self, frame: &Frame, middle: f64) -> Option<&str> {
        let unit = frame.height as f64 / UNITS;
        let at = (middle, BUILDER_LINE * unit);
        let troop = |kind, name: &str| kind == Kind::Troop && name.starts_with(BUILDER);
        self.closest(frame, at, BUILDER_SCALE, troop)
            .map(|(name, _)| name)
    }

    /// The name of a troop of the Builder Base whose picture has its middle at a place,
    /// `scale` times as large as on a card at home.
    pub fn builder_at(&self, frame: &Frame, middle: (f64, f64), scale: f64) -> Option<&str> {
        let troop = |kind, name: &str| kind == Kind::Troop && name.starts_with(BUILDER);
        self.closest(frame, middle, scale, troop)
            .map(|(name, _)| name)
    }

    /// The name of a unit of the home village whose picture has its middle at a place, `scale`
    /// times as large as on a card.
    pub fn at(
        &self,
        frame: &Frame,
        middle: (f64, f64),
        scale: f64,
        can_be: impl Fn(Kind) -> bool,
    ) -> Option<&str> {
        self.closest(frame, middle, scale, |kind, name| {
            can_be(kind) && !name.starts_with(BUILDER)
        })
        .map(|(name, _)| name)
    }

    /// The most similar picture around a place, of those that can be there.
    fn closest(
        &self,
        frame: &Frame,
        (x, y): (f64, f64),
        scale: f64,
        can_be: impl Fn(Kind, &str) -> bool,
    ) -> Option<(&str, f32)> {
        let unit = frame.height as f64 / UNITS;
        let differ = |samples: &[Sample], dx: f64, dy: f64| {
            let sum: f32 = samples
                .iter()
                .map(|(sx, sy, color)| {
                    let at = |v: f64, end| (v.round().max(0.0) as usize).min(end - 1);
                    let px = at(x + dx + sx * scale * unit, frame.width);
                    let py = at(y + dy + sy * scale * unit, frame.height);
                    let at = (py * frame.width + px) * 3;
                    let seen = &frame.pixels[at..at + 3];
                    let sum: f32 = color
                        .iter()
                        .zip(seen)
                        .map(|(a, b)| (a - f32::from(*b)).abs())
                        .sum();
                    // Badges cover parts of some.
                    (sum / 3.0).min(80.0)
                })
                .sum();
            sum / samples.len() as f32
        };
        let shifts = [-2.0, -1.0, 0.0, 1.0, 2.0];
        self.units
            .iter()
            .filter(|(name, kind, samples)| can_be(*kind, name) && !samples.is_empty())
            .map(|(name, _, samples)| {
                let all = shifts.iter().flat_map(|dx| shifts.map(|dy| (*dx, dy)));
                let least = all.map(|(dx, dy)| differ(samples, dx, dy));
                (name.as_str(), least.fold(f32::MAX, f32::min))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, least)| *least < WORST)
    }
}

fn samples(picture: &Picture) -> Vec<Sample> {
    let image = &picture.image;
    let (w, h) = (image.width, image.height);
    // Larger ones are shrunk to fit.
    let scale = SCALE.min(78.0 / w as f64).min(122.0 / h as f64);
    let top = if picture.kind == Kind::Siege {
        -4.8
    } else {
        10.0
    };
    let half = (0.45 / scale) as usize;
    let mut out = Vec::new();
    for y in AREA.1.step_by(2) {
        for x in AREA.0.step_by(2) {
            // The level is in this corner.
            if x < -8 && y > 18 {
                continue;
            }
            let px = image.origin.0 + (f64::from(x) - 0.4) / scale;
            let py = image.origin.1 + (f64::from(y) - top) / scale;
            let (px, py) = (px as i64 - half as i64, py as i64 - half as i64);
            let size = 2 * half + 1;
            if px < 0 || py < 0 || px as usize + size > w || py as usize + size > h {
                continue;
            }
            let mut sum = [0.0_f32; 4];
            for row in py as usize..py as usize + size {
                for column in px as usize..px as usize + size {
                    let at = (row * w + column) * 4;
                    for (sum, v) in sum.iter_mut().zip(&image.rgba[at..at + 4]) {
                        *sum += f32::from(*v) / (size * size) as f32;
                    }
                }
            }
            if sum[3] > 250.0 {
                out.push((f64::from(x), f64::from(y), [sum[0], sum[1], sum[2]]));
            }
        }
    }
    out
}
