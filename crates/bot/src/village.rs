//! Buildings on the 44 by 44 tile village grid.

use crate::frame::Rgb;
use crate::geom::Vec2;
use crate::rng::Rng;
use serde::Serialize;

pub const MAP: u32 = 44;

/// How far the drawn footprint sits inside the building's tiles (grass border).
pub const INSET: f64 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    TownHall,
    GoldMine,
    ElixirCollector,
    DarkDrill,
    GoldStorage,
    ElixirStorage,
    ArmyCamp,
    Barracks,
    Defense,
    BuilderHut,
}

impl Kind {
    pub const ALL: [Kind; 10] = [
        Kind::TownHall,
        Kind::GoldMine,
        Kind::ElixirCollector,
        Kind::DarkDrill,
        Kind::GoldStorage,
        Kind::ElixirStorage,
        Kind::ArmyCamp,
        Kind::Barracks,
        Kind::Defense,
        Kind::BuilderHut,
    ];

    /// Side length in tiles.
    pub fn size(self) -> u32 {
        match self {
            Kind::TownHall | Kind::ArmyCamp => 4,
            Kind::BuilderHut => 2,
            _ => 3,
        }
    }

    /// The flat color the simulator draws it in, standing in for its art.
    pub fn color(self) -> Rgb {
        match self {
            Kind::TownHall => [210, 70, 60],
            Kind::GoldMine => [240, 200, 40],
            Kind::ElixirCollector => [200, 80, 220],
            Kind::DarkDrill => [60, 50, 70],
            Kind::GoldStorage => [250, 230, 120],
            Kind::ElixirStorage => [240, 150, 250],
            Kind::ArmyCamp => [170, 120, 70],
            Kind::Barracks => [120, 70, 40],
            Kind::Defense => [150, 150, 160],
            Kind::BuilderHut => [80, 170, 230],
        }
    }

    pub fn from_color(c: Rgb) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.color() == c)
    }

    fn count(self) -> usize {
        match self {
            Kind::TownHall => 1,
            Kind::GoldMine | Kind::ElixirCollector => 6,
            Kind::ArmyCamp => 3,
            Kind::BuilderHut => 5,
            Kind::Defense => 10,
            _ => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Building {
    pub kind: Kind,
    /// The corner tile with the smallest x and y.
    pub tile: Vec2,
}

impl Building {
    pub fn size(&self) -> f64 {
        self.kind.size() as f64
    }

    pub fn center(&self) -> Vec2 {
        self.tile + Vec2::new(self.size() / 2.0, self.size() / 2.0)
    }

    /// Whether a tile position is on the building's footprint.
    pub fn contains(&self, t: Vec2) -> bool {
        self.within(t, 0.0)
    }

    /// Whether a tile position is on the drawn part of the footprint.
    pub fn drawn(&self, t: Vec2) -> bool {
        self.within(t, INSET)
    }

    fn within(&self, t: Vec2, inset: f64) -> bool {
        let (lo, hi) = (
            self.tile + Vec2::new(inset, inset),
            self.tile + Vec2::new(self.size() - inset, self.size() - inset),
        );
        t.x >= lo.x && t.x < hi.x && t.y >= lo.y && t.y < hi.y
    }
}

/// A random village with a town hall near the middle (always first) and at
/// least one tile of grass between buildings.
pub fn generate(rng: &mut Rng) -> Vec<Building> {
    let mut used = vec![false; (MAP * MAP) as usize];
    let mut out = Vec::new();
    for kind in Kind::ALL {
        for _ in 0..kind.count() {
            let s = kind.size();
            let (lo, hi) = if kind == Kind::TownHall {
                (16, 24)
            } else {
                (1, MAP - s - 1)
            };
            for _ in 0..10_000 {
                let x = lo + rng.below((hi - lo + 1) as usize) as u32;
                let y = lo + rng.below((hi - lo + 1) as usize) as u32;
                if free(&used, x, y, s) {
                    for yy in y..y + s {
                        for xx in x..x + s {
                            used[(yy * MAP + xx) as usize] = true;
                        }
                    }
                    out.push(Building {
                        kind,
                        tile: Vec2::new(x as f64, y as f64),
                    });
                    break;
                }
            }
        }
    }
    out
}

fn free(used: &[bool], x: u32, y: u32, s: u32) -> bool {
    for yy in y.saturating_sub(1)..(y + s + 1).min(MAP) {
        for xx in x.saturating_sub(1)..(x + s + 1).min(MAP) {
            if used[(yy * MAP + xx) as usize] {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn villages_are_complete_and_spaced() {
        for seed in 0..50 {
            let v = generate(&mut Rng::new(seed));
            assert_eq!(v.len(), Kind::ALL.iter().map(|k| k.count()).sum::<usize>());
            assert_eq!(v[0].kind, Kind::TownHall);
            for (i, a) in v.iter().enumerate() {
                for b in &v[i + 1..] {
                    let gap_x =
                        (b.tile.x - (a.tile.x + a.size())).max(a.tile.x - (b.tile.x + b.size()));
                    let gap_y =
                        (b.tile.y - (a.tile.y + a.size())).max(a.tile.y - (b.tile.y + b.size()));
                    assert!(
                        gap_x >= 1.0 || gap_y >= 1.0,
                        "seed {seed}: {a:?} touches {b:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn colors_are_distinct() {
        for (i, a) in Kind::ALL.iter().enumerate() {
            for b in &Kind::ALL[i + 1..] {
                assert_ne!(a.color(), b.color());
            }
        }
    }
}
