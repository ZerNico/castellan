//! The red line around the area where troops can't land. It runs along tile
//! edges, so only in two directions.

use coc_game::{Frame, Grid, Layout};

use crate::pixels::plane::Plane;
use crate::scene::{Area, Place, left, middle, right};

/// Where numbers and buttons cover the village during an attack, from one corner to the other.
const HUD: [Area; 6] = [TROOPS, LOOT, STORAGES, NEXT, END_BATTLE, TIMER];
/// Beyond the screen's edge, also with a notch.
const EDGE: f64 = 300.0;
const TROOPS: Area = area(left(-EDGE, 512.0), right(-EDGE, 640.0));
const LOOT: Area = area(left(0.0, 0.0), left(273.1, 217.6));
const STORAGES: Area = area(right(284.4, 0.0), right(0.0, 147.2));
const NEXT: Area = area(right(227.5, 403.2), right(0.0, 640.0));
const END_BATTLE: Area = area(left(0.0, 448.0), left(170.7, 640.0));
/// "Boost Army" and "Boost Heroes", which use up potions. Not everyone has them, so the ground
/// is still read there, but no unit is placed.
const BOOSTS: Area = area(left(155.0, 448.0), left(540.0, 512.0));
const TIMER: Area = area(middle(-79.6, 0.0), middle(79.6, 70.4));

const fn area(from: Place, to: Place) -> Area {
    Area { from, to }
}

/// Pixels that don't show the ground: the HUD and the hint text.
pub fn hidden(frame: &Frame) -> Vec<bool> {
    let hud = covered(frame.layout(), &HUD);
    let text = text(frame);
    hud.iter()
        .zip(text)
        .map(|(hud, text)| *hud || text)
        .collect()
}

/// Where a tap could hit a button instead of the village during an attack.
pub fn hud(layout: Layout) -> Vec<bool> {
    let mut out = covered(layout, &HUD);
    let boosts = covered(layout, &[BOOSTS]);
    out.iter_mut().zip(boosts).for_each(|(a, b)| *a |= b);
    out
}

/// The pixels in some areas.
fn covered(layout: Layout, areas: &[Area]) -> Vec<bool> {
    let (w, h) = (layout.width, layout.height);
    let mut out = vec![false; w * h];
    for area in areas {
        let ((x0, y0), (x1, y1)) = (area.from.within(layout), area.to.within(layout));
        for y in y0 as usize..y1 as usize {
            out[y * w + x0 as usize..y * w + (x1 as usize).min(w)].fill(true);
        }
    }
    out
}

/// The hint text in the lower middle, which is pure white with black edges.
pub fn text(frame: &Frame) -> Vec<bool> {
    let (w, h) = (frame.width, frame.height);
    let mut out = vec![false; w * h];
    let mut white = Vec::new();
    for y in h / 2..h {
        for x in (0.2 * w as f32) as usize..(0.8 * w as f32) as usize {
            let i = (y * w + x) * 3;
            if frame.pixels[i..i + 3].iter().all(|&v| v > 235) {
                white.push((x, y));
            }
        }
    }
    if white.len() as f32 >= 0.004 * (w * h) as f32 {
        let reach = (((h as f32 * 0.012) as usize).max(3) | 1) / 2;
        for (x, y) in white {
            for y in y.saturating_sub(reach)..(y + reach + 1).min(h) {
                out[y * w + x.saturating_sub(reach)..y * w + (x + reach + 1).min(w)].fill(true);
            }
        }
    }
    out
}

/// How much redder each pixel is than the ground a few pixels beside it, on
/// both sides across one of the two directions.
pub fn redness(frame: &Frame) -> Plane {
    let (w, h) = (frame.width, frame.height);
    let red = frame.pixels.chunks_exact(3);
    let red = red.map(|p| f32::from(p[0]) - 0.5 * f32::from(p[1]) - 0.5 * f32::from(p[2]));
    let red = Plane::new(w, h, red.collect()).blur(0.6, 3);
    let dy = ((h as f32 / 720.0 * 4.0).round() as usize).max(3);
    let dx = (dy as f32 * 0.75) as usize;
    let mut out = vec![0.0; w * h];
    for y in dy..h - dy {
        for x in dx..w - dx {
            let v = red.at(x, y);
            let falling = red.at(x - dx, y - dy).max(red.at(x + dx, y + dy));
            let rising = red.at(x + dx, y - dy).max(red.at(x - dx, y + dy));
            out[y * w + x] = (v - falling.min(rising)).clamp(0.0, 40.0);
        }
    }
    Plane::new(w, h, out)
}

/// A pixel on the line and how clear it is.
pub type Point = (f64, f64, f64);

/// Only the parts that run straight along a tile direction, unlike tombstones
/// and roofs: first those down to the left, then those down to the right.
pub fn straight(score: &Plane) -> [Vec<Point>; 2] {
    let (w, h) = (score.width, score.height);
    let n = ((h as f32 / 720.0 * 15.0).round() as i64).max(9);
    let hit = |x: usize, y: usize| (score.at(x, y) / 12.0).min(1.0);
    // A pixel below the line is still on it.
    let mut wide = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            wide[y * w + x] = hit(x, y).max(if y > 0 { hit(x, y - 1) } else { 0.0 });
        }
    }
    [-1, 1].map(|side| {
        let mut out = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let clear = score.at(x, y);
                if clear <= 6.0 {
                    continue;
                }
                // The pixel can be at either end of the straight piece.
                let best = [-1, 1].map(|end| {
                    let sum: f32 = (0..=n)
                        .map(|i| {
                            let d = i * end;
                            let down = (d as f64 * Grid::RATIO).round_ties_even() as i64;
                            let (x, y) = (x as i64 + side * d, y as i64 + down);
                            // Beyond the edge the picture is mirrored.
                            let x = mirror(x, w);
                            let y = mirror(y, h);
                            wide[y * w + x]
                        })
                        .sum();
                    sum / (n + 1) as f32
                });
                if best[0].max(best[1]) > 0.8 {
                    out.push((x as f64, y as f64, f64::from(clear.min(20.0))));
                }
            }
        }
        out
    })
}

fn mirror(i: i64, n: usize) -> usize {
    let last = n as i64 - 1;
    let i = i.abs();
    (if i > last { 2 * last - i } else { i }) as usize
}
