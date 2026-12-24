//! A scouted base: its buildings on the map and where troops can land.

pub mod grid;
pub mod line;
pub mod looks;
pub mod zone;

use coc_game::{Building, Frame, Grid};

use crate::base::grid::Footprint;

use crate::base::zone::{Ground, Zone};
use crate::models::detector::Found;

/// How sure the detector has to be, and under the hint text, which hides most
/// of what's there.
const SURE: f32 = 0.6;
const CERTAIN: f32 = 0.9;

/// A building type the detector knows, in the order of its classes.
#[derive(Clone, Debug)]
pub struct Kind {
    pub name: String,
    /// Tiles along each side.
    pub size: i32,
}

pub struct Base {
    pub grid: Grid,
    pub buildings: Vec<Building>,
    pub zone: Zone,
    /// The screen it was seen on, in pixels.
    pub screen: (usize, usize),
    /// Pixels where a tap would hit the HUD. The hint text lets taps through.
    pub hud: Vec<bool>,
}

/// Reads a base from what the detector found on it. `None` if there are too few
/// buildings to tell where the tiles are.
pub fn read(frame: &Frame, found: &[Found], kinds: &[Kind]) -> Option<Base> {
    let text = line::text(frame);
    let covered = |area: [f32; 4]| {
        let [x0, y0, x1, y1] = area.map(|v| v.max(0.0) as usize);
        let rows = y0..(y1 + 1).min(frame.height);
        let row = |y| &text[y * frame.width + x0..y * frame.width + (x1 + 1).min(frame.width)];
        let (mut all, mut under) = (0, 0);
        for y in rows {
            all += row(y).len();
            under += row(y).iter().filter(|t| **t).count();
        }
        under as f32 > 0.3 * all as f32
    };
    let sure: Vec<(&Kind, Footprint)> = found
        .iter()
        .filter(|f| f.score > if covered(f.area) { CERTAIN } else { SURE })
        .filter_map(|f| {
            let [x0, y0, x1, y1] = f.area.map(f64::from);
            let kind = kinds.get(f.class)?;
            let footprint = Footprint {
                x: f64::midpoint(x0, x1),
                y: f64::midpoint(y0, y1),
                width: x1 - x0,
                tiles: kind.size as u32,
            };
            Some((kind, footprint))
        })
        .collect();
    let hidden = line::hidden(frame);
    let footprints: Vec<Footprint> = sure.iter().map(|s| s.1).collect();
    let grid = grid::fit(frame, &hidden, &footprints)?;
    let buildings: Vec<Building> = sure
        .iter()
        .map(|(kind, at)| {
            let (a, b) = grid.tile(at.x, at.y);
            let half = f64::from(kind.size) / 2.0;
            Building {
                name: kind.name.clone(),
                a: (a - half).round() as i32,
                b: (b - half).round() as i32,
                size: kind.size,
            }
        })
        .collect();
    let blocks: Vec<_> = buildings.iter().map(|b| (b.a, b.b, b.size)).collect();
    let zone = zone::read(frame, &hidden, &grid, &blocks);
    Some(Base {
        grid,
        buildings,
        zone,
        screen: (frame.width, frame.height),
        hud: line::hud(frame.width, frame.height),
    })
}

impl Base {
    /// Free tiles right outside the zone where a finger can tap.
    pub fn edge(&self) -> Vec<(i32, i32)> {
        let Zone { origin, size, .. } = self.zone;
        let (na, nb) = (size.0 as i32, size.1 as i32);
        let blocked = |i: i32, j: i32| self.zone.at(origin.0 + i, origin.1 + j) == Ground::Blocked;
        // Pockets inside the base are no good, so walk in from the outside.
        let mut outside = vec![false; size.0 * size.1];
        let rim = |i: i32, j: i32| i == 0 || j == 0 || i == na - 1 || j == nb - 1;
        let all = || (0..na).flat_map(move |i| (0..nb).map(move |j| (i, j)));
        let mut open: Vec<(i32, i32)> = all().filter(|&(i, j)| rim(i, j)).collect();
        while let Some((i, j)) = open.pop() {
            if i < 0 || j < 0 || i >= na || j >= nb || blocked(i, j) {
                continue;
            }
            let seen = &mut outside[(i * nb + j) as usize];
            if !*seen {
                *seen = true;
                open.extend([(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)]);
            }
        }
        all()
            .filter(|&(i, j)| outside[(i * nb + j) as usize])
            .filter(|&(i, j)| (i - 1..=i + 1).any(|i| (j - 1..=j + 1).any(|j| blocked(i, j))))
            .map(|(i, j)| (origin.0 + i, origin.1 + j))
            .filter(|&(a, b)| {
                self.zone.at(a, b) == Ground::Free
                    && self.in_reach(f64::from(a) + 0.5, f64::from(b) + 0.5)
            })
            .collect()
    }

    /// Whether a finger can tap a place on the map without hitting the HUD.
    pub fn in_reach(&self, a: f64, b: f64) -> bool {
        let (w, h) = self.screen;
        let m = (0.02 * h as f64) as i64;
        let (x, y) = self.grid.screen(a, b);
        let (x, y) = (x as i64, y as i64);
        if x <= m || y <= m || x >= w as i64 - m || y >= h as i64 - m {
            return false;
        }
        (y - m..y + m).all(|y| {
            let row = y as usize * w;
            let part = row + (x - m) as usize..row + (x + m) as usize;
            !self.hud[part].contains(&true)
        })
    }
}
