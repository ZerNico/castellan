//! Finds buildings in a frame of any size with a trained model.
//!
//! The frame is cut into overlapping squares as high as the frame or less, so
//! buildings keep their shape and stay large enough. A building cut off at a
//! square's edge is taken from the neighboring one.

use std::path::Path;
use std::sync::Mutex;

use coc_game::Frame;
use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::AutoDevicePolicy;
use ort::value::TensorRef;

use crate::pixels::resize;

/// The model's input is this many pixels wide and high.
const SIZE: usize = 640;
/// What the model's training subtracted from and divided each color by.
pub(crate) const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
pub(crate) const SPREAD: [f32; 3] = [0.229, 0.224, 0.225];
/// How much neighboring squares share. More than the largest building needs.
const OVERLAP: f64 = 0.4;

/// A building: its type, how sure the model is, and the box around its footprint.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub class: usize,
    pub score: f32,
    /// Left, top, right, bottom in frame pixels.
    pub area: [f32; 4],
}

impl Found {
    fn center(&self) -> [f32; 2] {
        let [x0, y0, x1, y1] = self.area;
        [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
    }

    fn size(&self) -> [f32; 2] {
        let [x0, y0, x1, y1] = self.area;
        [x1 - x0, y1 - y0]
    }
}

pub struct Detector {
    session: Session,
}

impl Detector {
    pub fn open(model: &Path) -> ort::Result<Self> {
        let environment = environment()?;
        // By default CoreML runs parts of the model on a Mac. That's several times
        // slower, and gets models with 8 bit math wrong.
        let session = Session::builder(&environment)?
            .with_auto_device(AutoDevicePolicy::PreferCPU)?
            .commit_from_file(model)?;
        Ok(Self { session })
    }

    /// Everything the model is at least `threshold` sure of, best first. `side`
    /// is the squares' size in frame heights. Smaller ones find more in large
    /// bases and take longer.
    pub fn find(&mut self, frame: &Frame, threshold: f32, side: f64) -> ort::Result<Vec<Found>> {
        let (w, h) = (frame.width, frame.height);
        let side = ((h as f64 * side).round() as usize).min(w).min(h);
        let mut all = Vec::new();
        for top in starts(h, side) {
            for left in starts(w, side) {
                for found in self.square(frame, left, top, side, threshold)? {
                    let [x0, y0, x1, y1] = found.area;
                    let m = 3.0 * h as f32 / 720.0;
                    let cut = (x0 < left as f32 + m && left > 0)
                        || (y0 < top as f32 + m && top > 0)
                        || (x1 > (left + side) as f32 - m && left + side < w)
                        || (y1 > (top + side) as f32 - m && top + side < h);
                    all.push((cut, found));
                }
            }
        }
        Ok(merge(all))
    }

    /// What the model finds in one square of the frame.
    fn square(
        &mut self,
        frame: &Frame,
        left: usize,
        top: usize,
        side: usize,
        threshold: f32,
    ) -> ort::Result<Vec<Found>> {
        let pixels = resize::square(frame, left, top, side, SIZE);
        let mut input = vec![0.0; 3 * SIZE * SIZE];
        for (i, pixel) in pixels.chunks_exact(3).enumerate() {
            for c in 0..3 {
                input[c * SIZE * SIZE + i] = (f32::from(pixel[c]) / 255.0 - MEAN[c]) / SPREAD[c];
            }
        }
        let tensor = TensorRef::from_array_view(([1, 3, SIZE, SIZE], &*input))?;
        let out = self.session.run(ort::inputs![tensor])?;
        let (_, boxes) = out[0].try_extract_tensor::<f32>()?;
        let (shape, scores) = out[1].try_extract_tensor::<f32>()?;
        let classes = shape[2] as usize;

        let mut found = Vec::new();
        for (area, scores) in boxes.chunks_exact(4).zip(scores.chunks_exact(classes)) {
            for (class, score) in scores.iter().enumerate() {
                let score = 1.0 / (1.0 + (-score).exp());
                if score > threshold {
                    // Center and size, as parts of the square.
                    let [x, y, w, h] = [0, 1, 2, 3].map(|i| area[i] * side as f32);
                    let (x, y) = (x + left as f32, y + top as f32);
                    let area = [x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0];
                    found.push(Found { class, score, area });
                }
            }
        }
        Ok(found)
    }
}

/// ONNX Runtime's settings. There can only be one of it, for all detectors.
pub(crate) fn environment() -> ort::Result<Environment> {
    static ONLY: Mutex<Option<Environment>> = Mutex::new(None);
    let mut only = ONLY.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(environment) = &*only {
        return Ok(environment.clone());
    }
    let new = ort::init().with_telemetry(false).build()?;
    Ok(only.insert(new).clone())
}

/// Where squares start so they cover `length`.
fn starts(length: usize, side: usize) -> Vec<usize> {
    let rest = length - side;
    if rest == 0 {
        return vec![0];
    }
    let step = (side as f64 * (1.0 - OVERLAP)).round() as usize;
    let gaps = rest.div_ceil(step);
    (0..=gaps)
        .map(|i| (i as f64 * rest as f64 / gaps as f64).round() as usize)
        .collect()
}

/// One of each: whole ones before those cut off, then the surest. Two
/// buildings can't share a place.
fn merge(mut all: Vec<(bool, Found)>) -> Vec<Found> {
    all.sort_by(|(cut_a, a), (cut_b, b)| cut_a.cmp(cut_b).then(b.score.total_cmp(&a.score)));
    let mut out: Vec<Found> = Vec::new();
    for (cut, found) in all {
        let near = if cut { 0.6 } else { 0.35 };
        let same = |other: &Found| {
            (0..2).all(|i| {
                let apart = (found.center()[i] - other.center()[i]).abs();
                apart < near * found.size()[i].max(other.size()[i])
            })
        };
        if !out.iter().any(same) {
            out.push(found);
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, score: f32) -> Found {
        let area = [x - 10.0, 0.0, x + 10.0, 15.0];
        Found {
            class: 0,
            score,
            area,
        }
    }

    #[test]
    fn squares_cover_everything_and_overlap() {
        assert_eq!(starts(720, 720), [0]);
        let all = starts(1280, 720);
        assert_eq!((all[0], all[all.len() - 1]), (0, 560));
        let share = (720.0 * OVERLAP) as usize;
        assert!(all.windows(2).all(|p| p[0] + 720 >= p[1] + share));
    }

    #[test]
    fn a_whole_building_wins_over_a_surer_half() {
        let found = merge(vec![(true, at(52.0, 0.9)), (false, at(50.0, 0.7))]);
        assert_eq!(found, [at(50.0, 0.7)]);
        assert_eq!(
            merge(vec![(false, at(50.0, 0.7)), (false, at(80.0, 0.9))]).len(),
            2
        );
    }
}
