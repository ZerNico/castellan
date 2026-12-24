//! Finds the tile grid: roughly from the buildings, exactly from the red line,
//! which runs along tile edges.

use std::f64::consts::TAU;

use coc_game::{Frame, Grid};

use crate::base::line::{self, Point};

/// A building's footprint on screen: its middle, its width, and its tiles per side.
#[derive(Clone, Copy, Debug)]
pub struct Footprint {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub tiles: u32,
}

/// Tile widths between two limits, evenly spread by their ratio.
fn between(from: f64, to: f64, steps: usize) -> impl Iterator<Item = f64> {
    (0..steps).map(move |i| from * (to / from).powf(i as f64 / (steps - 1) as f64))
}

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    f64::midpoint(values[(values.len() - 1) / 2], values[values.len() / 2])
}

/// The grid that puts the footprints on whole tiles. Their size gives a first
/// guess, their distances from each other the exact one.
fn from_footprints(all: &[Footprint]) -> Option<Grid> {
    if all.len() < 6 {
        return None;
    }
    let guess = middle(all.iter().map(|f| f.width / f64::from(f.tiles)).collect());
    let n = all.len() as f64;
    let cx = all.iter().map(|f| f.x).sum::<f64>() / n;
    let cy = all.iter().map(|f| f.y).sum::<f64>() / n;
    let mut best = (0.0, None);
    for tile in between(guess * 0.93, guess * 1.07, 400) {
        // Where top corners are within their tile, as angles: they agree when
        // all footprints are whole tiles apart.
        let mut turn = [(0.0, 0.0); 2];
        for f in all {
            let u = (f.x - cx) * 2.0 / tile;
            let v = (f.y - cy) * 2.0 / (tile * Grid::RATIO);
            for (sum, c) in turn.iter_mut().zip([v + u, v - u]) {
                let (sin, cos) = (TAU * (c - f64::from(f.tiles)) / 2.0).sin_cos();
                *sum = (sum.0 + cos / n, sum.1 + sin / n);
            }
        }
        // Slightly smaller tiles fit as well by chance, so stay near the guess.
        let fit: f64 = turn.iter().map(|(c, s)| c.hypot(*s)).sum();
        let score = fit - 2.0 * (tile / guess).ln().abs();
        if score > best.0 {
            let [a, b] = turn.map(|(c, s)| s.atan2(c) / TAU);
            let grid = Grid {
                x: cx + (a - b) * tile / 2.0,
                y: cy + (a + b) * tile * Grid::RATIO / 2.0,
                tile,
            };
            best = (score, Some(grid));
        }
    }
    best.1.filter(|_| best.0 > 1.0)
}

/// How well line pixels pile up at one place within the tiles of this width,
/// and where that is, for one direction.
fn pile(points: &[Point], side: f64, center: (f64, f64), tile: f64) -> (f64, f64) {
    // Bins are the same size in pixels for every width, so none has an advantage.
    let bins = ((tile * 1.4).round_ties_even() as usize).max(12);
    let mut pile = vec![0.0; bins];
    let mut all = 0.0;
    for (x, y, clear) in points {
        let c = ((y - center.1) / Grid::RATIO + side * (x - center.0)) / tile;
        pile[(c.rem_euclid(1.0) * bins as f64) as usize % bins] += clear;
        all += clear;
    }
    let near = |k: usize, d: usize| pile[(k + bins + d - 1) % bins];
    let smooth = |k: usize| near(k, 1) + 0.6 * (near(k, 0) + near(k, 2));
    let mut top = 0;
    for k in 1..bins {
        if smooth(k) > smooth(top) {
            top = k;
        }
    }
    let sum = near(top, 0) + near(top, 1) + near(top, 2);
    let off = (near(top, 2) - near(top, 0)) / sum.max(1e-6);
    // What random pixels would give by chance is worth nothing.
    let worth = (smooth(top) - 2.2 * all / bins as f64) / all;
    (worth, (top as f64 + 0.5 + off) / bins as f64)
}

/// The tile grid of a scouted base. `hidden` pixels don't count.
pub fn fit(frame: &Frame, hidden: &[bool], footprints: &[Footprint]) -> Option<Grid> {
    let rough = from_footprints(footprints);
    let mut score = line::redness(frame);
    for (value, hidden) in score.values.iter_mut().zip(hidden) {
        if *hidden {
            *value = 0.0;
        }
    }
    let lines = line::straight(&score);
    if lines.iter().any(|l| l.len() < 25) {
        return rough;
    }
    let (low, high) = if let Some(rough) = rough {
        (0.994 * rough.tile, 1.006 * rough.tile)
    } else if footprints.len() >= 3 {
        let sizes = footprints.iter().map(|f| f.width / f64::from(f.tiles));
        let size = middle(sizes.collect());
        (0.93 * size, 1.07 * size)
    } else {
        // Every zoom the game allows.
        (frame.height as f64 * 0.026, frame.height as f64 * 0.062)
    };
    let center = (frame.width as f64 / 2.0, frame.height as f64 / 2.0);
    let piles = |tile: f64| {
        let a = pile(&lines[0], 1.0, center, tile);
        let b = pile(&lines[1], -1.0, center, tile);
        (a.0 + b.0, a.1, b.1)
    };
    let best = |tiles: Vec<f64>| {
        let mut best = (f64::NEG_INFINITY, 0.0);
        for tile in tiles {
            let value = piles(tile).0;
            if value > best.0 {
                best = (value, tile);
            }
        }
        best.1
    };
    // The line spans up to 40 tiles, so the width must be right to a fraction
    // of a percent.
    let steps = (((high / low).ln() / 0.0012) as usize).max(40);
    let near = best(between(low, high, steps).collect());
    let fine = (0..21).map(|i| near * (0.998 + 0.0002 * f64::from(i)));
    let tile = best(fine.collect());
    let (_, a, b) = piles(tile);
    let grid = Grid {
        x: center.0 + (a - b) * tile / 2.0,
        y: center.1 + (a + b) * tile * Grid::RATIO / 2.0,
        tile,
    };
    if let Some(rough) = rough {
        // Both must agree on where tiles start, or the line was something else.
        let (a, b) = grid.tile(rough.x, rough.y);
        if (a - a.round()).abs().max((b - b.round()).abs()) > 0.25 {
            return Some(rough);
        }
    }
    Some(grid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footprints_alone_give_the_grid() {
        let truth = Grid {
            x: 611.3,
            y: 77.7,
            tile: 31.4,
        };
        let places = [
            (3, 4, 3),
            (9, 2, 2),
            (12, 12, 4),
            (20, 7, 3),
            (6, 17, 3),
            (15, 21, 2),
        ];
        let all = places.map(|(a, b, tiles)| {
            let half = f64::from(tiles) / 2.0;
            let (x, y) = truth.screen(f64::from(a) + half, f64::from(b) + half);
            let width = f64::from(tiles) * truth.tile * 1.01;
            Footprint { x, y, width, tiles }
        });
        let grid = from_footprints(&all).unwrap();
        assert!((grid.tile - truth.tile).abs() < 0.05, "{grid:?}");
        let (a, b) = truth.tile(grid.x, grid.y);
        assert!((a - a.round()).abs() < 0.05 && (b - b.round()).abs() < 0.05);
    }
}
