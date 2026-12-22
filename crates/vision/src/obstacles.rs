//! Trees, stones and the like in the own village. They look different in every
//! season, so whatever stands on open ground is found, and the game says what
//! it is once it's tapped.

use coc_game::Frame;

use crate::bubbles::Resource;
use crate::lab;
use crate::lettering::{Lettering, UNITS, gray};
use crate::upgrades::{pixel, resource, spaced, width};

/// How different from the ground something has to look.
const DIFFERS: f32 = 40.0;
/// How much the ground around it may differ from most others'. Outside of the
/// map it's something else, like a forest.
const GROUND: f32 = 16.0;
/// Pixels are grouped by this many to find the ground.
const COARSE: usize = 8;
/// How far around a place counts for its ground, in groups.
const REACH: usize = 10;
/// The least and largest width and height, in parts of the screen's height with
/// the village zoomed out.
const WIDE: (f64, f64) = (0.014, 0.085);
const HIGH: (f64, f64) = (0.014, 0.1);
/// How much of its box it fills, and how much of what's around it may be
/// something else, too.
const FILLS: f64 = 0.3;
const CROWDED: f64 = 0.2;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// Below the village, in units: the lines and sizes of the name, the price and
/// "Remove", and the middles of the price's resource and of the button.
const NAME: (f64, f64) = (434.7, 22.0);
const PRICE: (f64, f64) = (472.9, 14.1);
const REMOVE: (f64, f64) = (535.1, 14.1);
const PAID: f64 = 497.8;
const BUTTON: f64 = 500.0;
/// The free builders: from the right, their line and size.
const BUILDERS: (f64, f64, f64) = (103.1, 499.6, 16.4);

/// An obstacle that comes back again and again, from the game's tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ordinary {
    pub name: String,
    pub price: u32,
    pub resource: Resource,
}

/// Where something stands on open ground, in pixels.
pub fn things(frame: &Frame) -> Vec<(f64, f64)> {
    let (w, h) = (frame.width, frame.height);
    let lab = lab::lab(frame);
    let ground = ground(&lab, w, h);
    let at = |x: usize, y: usize| ground[(y / COARSE) * w.div_ceil(COARSE) + x / COARSE];
    let differs: Vec<bool> = (0..w * h)
        .map(|i| {
            let (color, ground) = (lab[i], at(i % w, i / w));
            // Shadows count less than colors.
            distance(color, ground, 0.7, 1.3) > DIFFERS
        })
        .collect();
    let within =
        |v: usize, (least, most): (f64, f64)| (least..most).contains(&(v as f64 / h as f64));
    let mut found: Vec<((f64, f64), [f32; 3])> = Vec::new();
    for Patch {
        left,
        top,
        right,
        bottom,
        count,
    } in patches(&differs, w, h)
    {
        let (wide, high) = (right - left, bottom - top);
        if !within(wide, WIDE) || !within(high, HIGH) {
            continue;
        }
        let full = count as f64 / (wide * high) as f64;
        let margin = h / 60;
        let (x0, x1) = (left.saturating_sub(margin), (right + margin).min(w));
        let (y0, y1) = (top.saturating_sub(margin), (bottom + margin).min(h));
        let near = (y0..y1).map(|y| {
            differs[y * w + x0..y * w + x1]
                .iter()
                .filter(|d| **d)
                .count()
        });
        let around = (x1 - x0) * (y1 - y0) - wide * high;
        let crowded = near.sum::<usize>().saturating_sub(count) as f64 / around.max(1) as f64;
        // The lower part is what a tap hits best.
        let place = ((left + right) as f64 / 2.0, top as f64 + 0.6 * high as f64);
        if full > FILLS && crowded < CROWDED && !covered(place, w as f64, h as f64) {
            found.push((place, at(place.0 as usize, place.1 as usize)));
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    let usual = [0, 1, 2].map(|i| {
        let mut all: Vec<f32> = found.iter().map(|(_, ground)| ground[i]).collect();
        all.sort_by(f32::total_cmp);
        all[all.len() / 2]
    });
    found.retain(|(_, ground)| distance(*ground, usual, 0.7, 1.3) < GROUND);
    found.into_iter().map(|(place, _)| place).collect()
}

/// Where to tap to remove what's selected. `None` unless it's one of
/// `ordinary`, with its price, and there's enough to pay it.
pub fn removal(
    frame: &Frame,
    lettering: &Lettering,
    ordinary: &[Ordinary],
) -> Option<(String, (f64, f64))> {
    let unit = frame.height as f64 / UNITS;
    let middle = frame.width as f64 / 2.0;
    let gray = gray(frame);
    let fits = |text: &str, (line, size): (f64, f64)| {
        let x = middle - width(lettering, text) * size * unit / 2.0;
        let shape = lettering.draw(text, x, line * unit, size * unit, unit);
        shape.best(&gray, (-3, -3), (3, 3)).0 > FIT
    };
    if !fits("Remove", REMOVE) {
        return None;
    }
    let paid = resource(pixel(frame, middle as usize, (PAID * unit) as usize))?;
    let found = ordinary.iter().find(|one| {
        // Four digits are written without a gap here.
        let price = fits(&one.price.to_string(), PRICE) || fits(&spaced(one.price), PRICE);
        one.resource == paid && price && fits(&one.name, NAME)
    })?;
    // The digits are red if there isn't enough.
    let (line, size) = PRICE;
    let (left, right) = (middle - 15.0 * unit, middle + 15.0 * unit);
    let white = (((line - 0.8 * size) * unit) as usize..(line * unit) as usize)
        .flat_map(|y| (left as usize..right as usize).map(move |x| (x, y)))
        .filter(|(x, y)| pixel(frame, *x, *y).iter().all(|v| *v > 225))
        .count();
    (white as f64 > 10.0 * unit * unit).then(|| (found.name.clone(), (middle, BUTTON * unit)))
}

/// How many builders are free, at home.
pub fn builders(frame: &Frame, lettering: &Lettering) -> Option<u32> {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    let (right, line, size) = BUILDERS;
    let middle = frame.width as f64 - right * unit;
    let all = (1..=7).flat_map(|all| (0..=all).map(move |free| (free, format!("{free}/{all}"))));
    let fits = all.map(|(free, text)| {
        let x = middle - width(lettering, &text) * size * unit / 2.0;
        let shape = lettering.draw(&text, x, line * unit, size * unit, unit);
        (shape.best(&gray, (-3, -3), (3, 3)).0, free)
    });
    let (fit, free) = fits.max_by(|a, b| a.0.total_cmp(&b.0))?;
    (fit > FIT).then_some(free)
}

/// Whether the game's buttons are there, with some room.
fn covered((x, y): (f64, f64), w: f64, h: f64) -> bool {
    // From the edges in screen heights, because buttons keep their size.
    let (left, right, top, bottom) = (x / h, (w - x) / h, y / h, (h - y) / h);
    bottom < 0.14
        || left < 0.2
        || left < 0.42 && top < 0.2
        || left < 0.25 && bottom < 0.28
        || right < 0.42 && top < 0.36
        || right < 0.2 && (0.4..0.6).contains(&top)
        || right < 0.25 && bottom < 0.3
}

fn distance(a: [f32; 3], b: [f32; 3], light: f32, color: f32) -> f32 {
    let [l, u, v] = [0, 1, 2].map(|i| a[i] - b[i]);
    ((light * l).powi(2) + (color * u).powi(2) + (color * v).powi(2)).sqrt()
}

/// What most of a larger area around each group of pixels looks like.
fn ground(lab: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 3]> {
    let (cw, ch) = (w.div_ceil(COARSE), h.div_ceil(COARSE));
    let mut coarse = vec![[0.0_f32; 3]; cw * ch];
    for (i, group) in coarse.iter_mut().enumerate() {
        let (left, top) = (i % cw * COARSE, i / cw * COARSE);
        let rows = top..(top + COARSE).min(h);
        let wide = (left + COARSE).min(w) - left;
        let n = (rows.len() * wide) as f32;
        for y in rows {
            for color in &lab[y * w + left..][..wide] {
                for (sum, v) in group.iter_mut().zip(color) {
                    *sum += v / n;
                }
            }
        }
    }
    let mut values = Vec::new();
    let mut median = |i: usize, channel: usize| {
        let (x, y) = (i % cw, i / cw);
        values.clear();
        for row in y.saturating_sub(REACH)..(y + REACH + 1).min(ch) {
            let part =
                &coarse[row * cw + x.saturating_sub(REACH)..row * cw + (x + REACH + 1).min(cw)];
            values.extend(part.iter().map(|color| color[channel]));
        }
        let middle = values.len() / 2;
        *values.select_nth_unstable_by(middle, f32::total_cmp).1
    };
    (0..cw * ch)
        .map(|i| [0, 1, 2].map(|channel| median(i, channel)))
        .collect()
}

/// Marked pixels that belong together, and the box around them.
struct Patch {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    count: usize,
}

fn patches(marked: &[bool], w: usize, h: usize) -> Vec<Patch> {
    let mut seen = vec![false; w * h];
    let (mut out, mut open) = (Vec::new(), Vec::new());
    for start in 0..w * h {
        if !marked[start] || seen[start] {
            continue;
        }
        let (x, y) = (start % w, start / w);
        let mut patch = Patch {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
            count: 0,
        };
        seen[start] = true;
        open.push(start);
        while let Some(i) = open.pop() {
            let (x, y) = (i % w, i / w);
            patch.count += 1;
            patch.left = patch.left.min(x);
            patch.right = patch.right.max(x + 1);
            patch.bottom = patch.bottom.max(y + 1);
            patch.top = patch.top.min(y);
            // Small gaps don't matter.
            for ny in y.saturating_sub(2)..(y + 3).min(h) {
                for nx in x.saturating_sub(2)..(x + 3).min(w) {
                    let next = ny * w + nx;
                    if marked[next] && !seen[next] {
                        seen[next] = true;
                        open.push(next);
                    }
                }
            }
        }
        out.push(patch);
    }
    out
}
