//! Text as the game draws it: white letters of its own font with a black
//! outline and a shadow below. Used to read numbers and to find buttons.

use ab_glyph::{Font, FontVec, InvalidFont, PxScale, point};
use coc_game::Frame;

use crate::pixels::plane::Plane;

/// The screen is this many units high for the game, whatever its size.
pub const UNITS: f64 = 640.0;
/// Letters move the next one by whole pixels at this size, scaled to every other.
const ATLAS: f64 = 34.0;
/// Units an outline is wide, and how far it reaches down as a shadow.
const OUTLINE: f64 = 0.9;
const SHADOW: f64 = 1.9;

/// How bright the frame is, from 0 to 255.
pub fn gray(frame: &Frame) -> Plane {
    let gray = frame.pixels.chunks_exact(3).map(|p| {
        let [r, g, b] = [p[0], p[1], p[2]].map(f32::from);
        0.299 * r + 0.587 * g + 0.114 * b
    });
    Plane::new(frame.width, frame.height, gray.collect())
}

pub struct Lettering {
    font: FontVec,
    /// What the font calls an em.
    units: f64,
}

/// Drawn text: where its pixels are, and how white each one is.
pub struct Shape {
    pixels: Vec<(i64, i64, f32)>,
}

impl Lettering {
    pub fn new(font: Vec<u8>) -> Result<Self, InvalidFont> {
        let font = FontVec::try_from_vec(font)?;
        let units = f64::from(font.units_per_em().unwrap_or(1000.0));
        Ok(Self { font, units })
    }

    /// How wide a text is at size 1.
    pub fn width(&self, text: &str) -> f64 {
        text.chars().map(|letter| self.advance(letter)).sum()
    }

    /// How far a letter moves the next one, in font sizes.
    pub fn advance(&self, letter: char) -> f64 {
        let id = self.font.glyph_id(letter);
        let width = f64::from(self.font.h_advance_unscaled(id)) / self.units;
        (width * ATLAS + 0.5).floor() / ATLAS
    }

    /// Text that starts at `x` and stands on `y`, in pixels. `size` is the
    /// font's, `pixel` how many pixels a unit has.
    pub fn draw(&self, text: &str, x: f64, y: f64, size: f64, pixel: f64) -> Shape {
        let em = f64::from(self.font.height_unscaled()) / self.units;
        let scale = PxScale::from((size * em) as f32);
        let left = x.floor() as i64 - 4;
        let top = (y - size * 1.2).floor() as i64 - 4;
        let long: f64 = text.chars().map(|c| self.advance(c)).sum();
        let width = (long * size).ceil() as usize + 12;
        let height = (size * 1.8).ceil() as usize + 12;
        let mut white = vec![0.0_f32; width * height];
        let mut pen = x;
        for letter in text.chars() {
            let at = point(pen as f32, y as f32);
            let glyph = self
                .font
                .glyph_id(letter)
                .with_scale_and_position(scale, at);
            if let Some(outlined) = self.font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|x, y, cover| {
                    let x = bounds.min.x as i64 + i64::from(x) - left;
                    let y = bounds.min.y as i64 + i64::from(y) - top;
                    if x >= 0 && y >= 0 && x < width as i64 && y < height as i64 {
                        let at = &mut white[y as usize * width + x as usize];
                        *at = at.max(cover);
                    }
                });
            }
            pen += self.advance(letter) * size;
        }
        let reach = OUTLINE * pixel + 0.3;
        let around = reach.ceil() as usize;
        let below = (SHADOW * pixel).ceil() as usize;
        let mut solid = vec![false; width * height];
        for i in (0..white.len()).filter(|i| white[*i] > 0.5) {
            let (x, y) = (i % width, i / width);
            for v in y.saturating_sub(around)..(y + around + below + 1).min(height) {
                // The outline, stretched down by the shadow.
                let down = v as f64 - y as f64;
                let down = if down > 0.0 {
                    (down - SHADOW * pixel).max(0.0)
                } else {
                    down
                };
                for u in x.saturating_sub(around)..(x + around + 1).min(width) {
                    solid[v * width + u] |= (u as f64 - x as f64).hypot(down) <= reach;
                }
            }
        }
        let pixels = (0..white.len()).filter(|i| solid[*i]).map(|i| {
            let (x, y) = ((i % width) as i64, (i / width) as i64);
            (left + x, top + y, white[i])
        });
        Shape {
            pixels: pixels.collect(),
        }
    }
}

impl Shape {
    /// How well the picture fits the text moved by some pixels: 1 is perfect.
    /// Only contrast counts, so it also works through clouds or a dark veil.
    pub fn fit(&self, gray: &Plane, u: i64, v: i64) -> f32 {
        self.fit_some(gray, u, v, 1)
    }

    /// The same from every `skip`th pixel only.
    fn fit_some(&self, gray: &Plane, u: i64, v: i64, skip: usize) -> f32 {
        let (mut n, mut sw, mut sg, mut sww, mut sgg, mut swg) = (0.0_f64, 0.0, 0.0, 0.0, 0.0, 0.0);
        for (x, y, white) in self.pixels.iter().step_by(skip) {
            let (x, y) = (x + u, y + v);
            if x < 0 || y < 0 || x >= gray.width as i64 || y >= gray.height as i64 {
                return -1.0;
            }
            let gray = f64::from(gray.at(x as usize, y as usize));
            let white = f64::from(*white);
            n += 1.0;
            sw += white;
            sg += gray;
            sww += white * white;
            sgg += gray * gray;
            swg += white * gray;
        }
        let (text, picture) = (sww - sw * sw / n, sgg - sg * sg / n);
        // A nearly flat picture shows nothing.
        if text <= 0.0 || picture < 16.0 * n {
            return 0.0;
        }
        ((swg - sw * sg / n) / (text * picture).sqrt()) as f32
    }

    /// How bright the letters themselves are in the picture, from 0 to 255. Those outside of it
    /// are dark.
    pub fn brightness(&self, gray: &Plane, u: i64, v: i64) -> f32 {
        let letters = self.pixels.iter().filter(|p| p.2 > 0.9);
        let (mut n, mut sum) = (0.0, 0.0);
        for (x, y, _) in letters {
            n += 1.0;
            let (x, y) = ((x + u) as usize, (y + v) as usize);
            if x < gray.width && y < gray.height {
                sum += gray.at(x, y);
            }
        }
        sum / n
    }

    /// Where between two corners the text fits best, and how well.
    pub fn best(&self, gray: &Plane, from: (i64, i64), to: (i64, i64)) -> (f32, i64, i64) {
        let mut best = (-1.0, from.0, from.1);
        for place in self.places(gray, from, to, -1.0, |_, _| true) {
            if place.0 > best.0 {
                best = place;
            }
        }
        best
    }

    /// Everywhere between two corners where the text fits better than `least`, and how
    /// well. Only places that are `worth` it are compared.
    pub fn places(
        &self,
        gray: &Plane,
        from: (i64, i64),
        to: (i64, i64),
        least: f32,
        worth: impl Fn(i64, i64) -> bool,
    ) -> Vec<(f32, i64, i64)> {
        let skip = (self.pixels.len() / 60).max(1);
        let all = (from.1..=to.1).flat_map(|v| (from.0..=to.0).map(move |u| (u, v)));
        // A few pixels rule out most places.
        all.filter(|(u, v)| worth(*u, *v) && self.fit_some(gray, *u, *v, skip) > 0.45)
            .map(|(u, v)| (self.fit(gray, u, v), u, v))
            .filter(|place| place.0 > least)
            .collect()
    }
}
