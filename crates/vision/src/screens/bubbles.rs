//! The bubbles over mines, collectors and drills that have something to
//! collect, found with the game's own pictures of them.

use std::fmt;

use coc_game::Frame;

use crate::scene::Place;
use crate::screens::units::Image;
use crate::text::lettering::UNITS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Gold,
    Elixir,
    DarkElixir,
    Gems,
    BuilderGold,
    BuilderElixir,
    /// What the Blacksmith takes, any kind of it.
    Ore,
    /// Not a resource: the clock tower's free boost.
    ClockTower,
}

/// As the log calls it.
impl fmt::Display for Resource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Gold => "gold",
            Self::Elixir => "elixir",
            Self::DarkElixir => "dark elixir",
            Self::Gems => "gems",
            Self::BuilderGold => "builder gold",
            Self::BuilderElixir => "builder elixir",
            Self::Ore => "ore",
            Self::ClockTower => "the clock tower",
        })
    }
}

impl Resource {
    /// Which one a pixel of its picture belongs to.
    pub(crate) fn of(color: [u8; 3]) -> Option<Self> {
        let [r, g, b] = color.map(i32::from);
        // Also where light falls on the drop, which is violet in the Builder Base.
        if r > 130 && b > 200 && b > g + 60 {
            Some(Resource::Elixir)
        } else if r > 200 && g > 150 && b < 100 {
            Some(Resource::Gold)
        } else if g > 200 && g > r && b < 180 {
            Some(Resource::Gems)
        } else if r < 100 && g < 90 && b < 110 && b >= g {
            Some(Resource::DarkElixir)
        } else {
            None
        }
    }

    /// What a price is paid with, from the picture around a place. It has to be clear, and if
    /// there's any sign of gems, it's gems.
    pub(crate) fn paid(frame: &Frame, place: Place) -> Option<Self> {
        let ((x, y), unit) = (place.on(frame), frame.height as f64 / UNITS);
        let at = |i: i32| f64::from(i) * unit;
        let all = (-HALF..=HALF).flat_map(|v| (-HALF..=HALF).map(move |u| (u, v)));
        let seen: Vec<Self> = all
            .map(|(u, v)| (x + at(u), y + at(v)))
            .filter_map(|(x, y)| Self::of(frame.pixel(x.max(0.0) as usize, y.max(0.0) as usize)))
            .collect();
        let count = |one: Self| seen.iter().filter(|seen| **seen == one).count();
        if count(Self::Gems) > GEMS {
            return Some(Self::Gems);
        }
        let kinds = [Self::Gold, Self::Elixir, Self::DarkElixir];
        let most = kinds.into_iter().max_by_key(|one| count(*one))?;
        (count(most) > seen.len() * 2 / 3 && count(most) >= FEW).then_some(most)
    }
}

/// So many units to each side of a place belong to a resource's picture. More than so many green
/// ones are gems, and fewer than so many of anything say nothing.
const HALF: i32 = 3;
const GEMS: usize = 4;
const FEW: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bubble {
    pub resource: Resource,
    /// A red one can't be collected, because the storages are full.
    pub full: bool,
    /// Its middle in pixels.
    pub at: (usize, usize),
}

/// A bubble's height with the village zoomed out, in parts of the screen's.
const SIZE: f64 = 0.0542;
/// The same in the Builder Base, which doesn't zoom out as far.
const BUILDER: f64 = 0.0569;
/// How well one has to fit, from -1 to 1. Real ones reach 0.8, others 0.55.
const FIT: f32 = 0.7;
/// The same for the few places that are checked first.
const FIRST: (usize, f32) = (12, 0.5);

/// A picture in the screen's size.
struct Mask {
    resource: Resource,
    full: bool,
    size: (i32, i32),
    /// Places from the middle and their colors, without the outside.
    places: Vec<(i32, i32, [f32; 3])>,
}

pub struct Bubbles {
    masks: Vec<Mask>,
}

impl Bubbles {
    /// `pictures` with their resource and whether it's the full one, for
    /// screens of one height.
    pub fn new(pictures: &[(Resource, bool, Image)], height: usize) -> Self {
        let mask = |(resource, full, picture): &(Resource, bool, Image)| {
            let part = match resource {
                Resource::Gold | Resource::Elixir | Resource::DarkElixir => SIZE,
                _ => BUILDER,
            };
            let size = part * height as f64;
            Mask {
                resource: *resource,
                full: *full,
                size: (
                    (picture.width as f64 * size / picture.height as f64) as i32,
                    size as i32,
                ),
                places: places(picture, size),
            }
        };
        Self {
            masks: pictures.iter().map(mask).collect(),
        }
    }

    /// The bubbles on a screen that's zoomed out.
    pub fn find(&self, frame: &Frame) -> Vec<Bubble> {
        let (w, h) = (frame.width as i32, frame.height as i32);
        let mut hits: Vec<(f32, Bubble)> = Vec::new();
        for mask in &self.masks {
            let (mw, mh) = mask.size;
            for y in mh / 2 + 1..h - mh / 2 - 1 {
                for x in mw / 2 + 1..w - mw / 2 - 1 {
                    if fit(frame, &mask.places[..FIRST.0], x, y) < FIRST.1 {
                        continue;
                    }
                    let fit = fit(frame, &mask.places, x, y);
                    if fit > FIT {
                        let bubble = Bubble {
                            resource: mask.resource,
                            full: mask.full,
                            at: (x as usize, y as usize),
                        };
                        hits.push((fit, bubble));
                    }
                }
            }
        }
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let near = (SIZE * f64::from(h) * 0.4) as usize;
        let mut out: Vec<Bubble> = Vec::new();
        for (_, hit) in hits {
            let same = |other: &Bubble| {
                hit.at.0.abs_diff(other.at.0) < near && hit.at.1.abs_diff(other.at.1) < near
            };
            if !out.iter().any(same) {
                out.push(hit);
            }
        }
        out
    }
}

/// How alike the colors are, whatever the brightness, because the game dims
/// some bubbles.
pub(crate) fn fit(frame: &Frame, places: &[(i32, i32, [f32; 3])], x: i32, y: i32) -> f32 {
    let n = places.len() as f32;
    let (mut a, mut b, mut aa, mut bb, mut ab) = ([0.0; 3], [0.0; 3], 0.0, 0.0, 0.0);
    for (dx, dy, color) in places {
        let at = (((y + dy) * frame.width as i32 + x + dx) * 3) as usize;
        for i in 0..3 {
            let (one, other) = (color[i], f32::from(frame.pixels[at + i]));
            a[i] += one;
            b[i] += other;
            aa += one * one;
            bb += other * other;
            ab += one * other;
        }
    }
    for i in 0..3 {
        aa -= a[i] * a[i] / n;
        bb -= b[i] * b[i] / n;
        ab -= a[i] * b[i] / n;
    }
    ab / (aa * bb).sqrt().max(1.0)
}

fn places(picture: &Image, size: f64) -> Vec<(i32, i32, [f32; 3])> {
    let shrink = picture.height as f64 / size;
    let (w, h) = ((picture.width as f64 / shrink) as i32, size as i32);
    let mut places = Vec::new();
    // The tip at the bottom is mostly outline, and buildings look through.
    for y in 0..h * 3 / 4 {
        for x in 0..w {
            let (left, top) = (f64::from(x) * shrink, f64::from(y) * shrink);
            let (mut sum, mut n) = ([0.0; 4], 0.0);
            for py in top as usize..((top + shrink).ceil() as usize).min(picture.height) {
                for px in left as usize..((left + shrink).ceil() as usize).min(picture.width) {
                    let at = (py * picture.width + px) * 4;
                    n += 1.0;
                    for (sum, v) in sum.iter_mut().zip(&picture.rgba[at..at + 4]) {
                        *sum += f32::from(*v);
                    }
                }
            }
            if sum[3] / n > 250.0 {
                let color = [sum[0] / n, sum[1] / n, sum[2] / n];
                places.push((x - w / 2, y - h / 2, color));
            }
        }
    }
    // The few that are checked first have to be spread out.
    let step = places.len() / FIRST.0;
    for i in 0..FIRST.0 {
        places.swap(i, i * step + step / 2);
    }
    places
}
