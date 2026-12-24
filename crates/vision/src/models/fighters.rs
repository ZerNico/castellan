//! Finds units in a battle with a trained model, see `docs/units.md`.
//!
//! The model says for every place in the picture whether the middle of a unit's
//! body is there, which kind it is and whose. It compares the frame with two older
//! ones, because what moved or is new is a unit.

use std::path::Path;

use coc_game::Frame;
use ort::session::Session;
use ort::session::builder::AutoDevicePolicy;
use ort::value::TensorRef;
use serde::Deserialize;

use crate::models::detector::{MEAN, SPREAD, environment};
use crate::pixels::resize;

/// Below this part of the frame's height are the cards.
const CARDS: f64 = 0.8;
/// The model never saw larger tiles than this many pixels.
const WIDEST: f64 = 36.0;
/// Its input has to be a multiple of this in both directions.
const STRIDE: usize = 32;

/// A kind of unit the model knows.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Kind {
    /// Its name in the game's tables. `Other` stands for all troops of events.
    pub name: String,
    /// How many tiles the middle of its body is above the ground it stands on.
    pub lift: f64,
}

/// Something that looks like a unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Fighter {
    /// The middle of its body, in frame pixels.
    pub x: f64,
    pub y: f64,
    /// How sure it's a unit at all.
    pub score: f32,
    /// How likely it's each of the kinds.
    pub kinds: Vec<f32>,
    /// How likely it's the attacker's.
    pub ours: f32,
}

/// The frames of a battle the model compares. All have the same size.
#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub now: &'a Frame,
    /// About half a second ago. At the start it can be the same as now.
    pub earlier: &'a Frame,
    /// The base before anything was placed.
    pub before: &'a Frame,
}

/// What finds units in a frame. Better models can take its place.
pub trait Finds {
    fn kinds(&self) -> &[Kind];
    /// Every unit of now it's at least `least` sure of. `tile` is a tile's width in pixels.
    fn find(&mut self, shown: Shown<'_>, tile: f64, least: f32) -> ort::Result<Vec<Fighter>>;
}

pub struct Fighters {
    session: Session,
    kinds: Vec<Kind>,
}

impl Fighters {
    /// `cores` is how many it may use at a time.
    pub fn open(model: &Path, cores: usize) -> ort::Result<Self> {
        let session = Session::builder(&environment()?)?
            .with_auto_device(AutoDevicePolicy::PreferCPU)?
            .with_intra_threads(cores)?
            .commit_from_file(model)?;
        let kinds = session.metadata()?.custom("classes");
        let kinds = kinds.ok_or_else(|| ort::Error::new("the model doesn't name its units"))?;
        let kinds = serde_json::from_str(&kinds).map_err(ort::Error::wrap)?;
        Ok(Self { session, kinds })
    }
}

impl Finds for Fighters {
    fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    fn find(&mut self, shown: Shown<'_>, tile: f64, least: f32) -> ort::Result<Vec<Fighter>> {
        let frame = shown.now;
        let high = (frame.height as f64 * CARDS) as usize;
        let small = (WIDEST / tile).min(1.0);
        let size = |v: usize| (v as f64 * small) as usize;
        let (w, h) = (size(frame.width), size(high));
        let (wide, tall) = (w.next_multiple_of(STRIDE), h.next_multiple_of(STRIDE));
        let mut input = vec![0.0; 9 * wide * tall];
        let frames = [shown.now, shown.earlier, shown.before];
        for (frame, input) in frames.iter().zip(input.chunks_exact_mut(3 * wide * tall)) {
            let shrunk = (small < 1.0).then(|| resize::shrink(frame, (frame.width, high), (w, h)));
            let pixels = shrunk.as_deref().unwrap_or(&frame.pixels);
            for y in 0..h {
                for (x, pixel) in pixels[y * w * 3..][..w * 3].chunks_exact(3).enumerate() {
                    for c in 0..3 {
                        let v = (f32::from(pixel[c]) / 255.0 - MEAN[c]) / SPREAD[c];
                        input[(c * tall + y) * wide + x] = v;
                    }
                }
            }
        }
        let tensor = TensorRef::from_array_view(([1, 9, tall, wide], &*input))?;
        let out = self.session.run(ort::inputs![tensor])?;
        let (_, places) = out[0].try_extract_tensor::<f32>()?;
        let (shape, kinds) = out[1].try_extract_tensor::<f32>()?;
        let (_, more) = out[2].try_extract_tensor::<f32>()?;
        // Places are at half the input's size, the rest at a quarter.
        let (across, down) = (wide / 2, tall / 2);
        let (rough, classes) = (across / 2, shape[1] as usize);

        let mut found = Vec::new();
        for (x, y) in peaks(places, across, down) {
            let score = sigmoid(places[y * across + x]);
            if score <= least {
                continue;
            }
            let at = |map: usize| (map * (down / 2) + y / 2) * rough + x / 2;
            found.push(Fighter {
                x: (x * 2 + 1) as f64 / small,
                y: (y * 2 + 1) as f64 / small,
                score,
                kinds: shares((0..classes).map(|c| kinds[at(c)])),
                ours: sigmoid(more[at(0)]),
            });
        }
        Ok(found)
    }
}

fn sigmoid(v: f32) -> f32 {
    1.0 / (1.0 + (-v).exp())
}

/// Turns the model's numbers into shares of one.
fn shares(values: impl Iterator<Item = f32> + Clone) -> Vec<f32> {
    let most = values.clone().fold(f32::MIN, f32::max);
    let parts: Vec<f32> = values.map(|v| (v - most).exp()).collect();
    let sum: f32 = parts.iter().sum();
    parts.into_iter().map(|v| v / sum).collect()
}

/// The places no neighbor is higher than.
fn peaks(map: &[f32], w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
    let places = (0..h).flat_map(move |y| (0..w).map(move |x| (x, y)));
    places.filter(move |&(x, y)| {
        let own = map[y * w + x];
        let rows = y.saturating_sub(1)..(y + 2).min(h);
        let mut near = rows.flat_map(|y| &map[y * w + x.saturating_sub(1)..y * w + (x + 2).min(w)]);
        near.all(|v| *v <= own)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_are_higher_than_their_neighbors() {
        let map = [0.0, 1.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 2.0];
        let found: Vec<_> = peaks(&map, 3, 3).collect();
        assert_eq!(found, [(1, 0), (2, 2)]);
    }

    #[test]
    fn shares_add_up_to_one() {
        let all = shares([1000.0, 1000.0, -1000.0].into_iter());
        assert_eq!(all, [0.5, 0.5, 0.0]);
    }
}
