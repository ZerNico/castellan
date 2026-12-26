//! Where to put the units of a Builder Base battle. They start close together, but
//! not in one clump, which a single hit would take down.

use serde_json::{Value, json};
use std::f64::consts::TAU;

use coc_game::{BUILDER, Grid, Layout};
use coc_vision::screens::buttons::{BUILDER_BATTLE, Covered};
use coc_vision::{Found, Kind};

/// How sure the detector has to be.
const SURE: f32 = 0.5;
/// With fewer buildings than this it isn't a base, or not in view yet.
const FEWEST: usize = 5;
/// Nothing lands closer to the edge of the screen than this, in parts of its height.
const RIM: f64 = 0.02;
/// Directions to look at.
const AROUND: usize = 24;
/// Places around the base that scripts can choose from.
const EDGE: usize = 96;
/// Tiles between the buildings and the units: some for walls and the red line,
/// and more if that wasn't enough.
const AWAY: [f64; 3] = [2.5, 4.0, 5.5];
/// How far the sides are turned from the middle, seen from the base's, in radians.
const FAN: f64 = 0.6;
/// How many directions are worth a try.
const TRIES: usize = 4;
/// The middle between the names and the cards, in parts of the screen's height.
const MIDDLE: f64 = 0.43;
/// Defenses this many tiles away don't matter.
const RANGE: f64 = 10.0;

/// Places to tap for one landing: its middle, and one on each side.
pub type Landing = Vec<(f64, f64)>;

/// A base on the ground, once it's in view.
pub struct Ground {
    covered: Covered,
    /// Of the screen.
    size: (f64, f64),
    /// Its tiles count from the middle of the screen.
    grid: Grid,
    buildings: Vec<Standing>,
}

/// A building of a base.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    /// As in the game's tables, but without what says that it's from here.
    pub name: String,
    /// Its middle, in tiles.
    pub at: (f64, f64),
    pub size: f64,
}

impl Ground {
    /// `None` if there's no base to see.
    pub fn new(found: &[Found], kinds: &[Kind], screen: Layout) -> Option<Self> {
        let seen = seen(found, kinds);
        if seen.len() < FEWEST {
            return None;
        }
        let mut tiles: Vec<f64> = seen
            .iter()
            .map(|(kind, [x0, _, x1, _])| (x1 - x0) / f64::from(kind.size))
            .collect();
        tiles.sort_by(f64::total_cmp);
        let size = (screen.width as f64, screen.height as f64);
        let grid = Grid {
            x: size.0 / 2.0,
            y: size.1 / 2.0,
            tile: tiles[tiles.len() / 2],
        };
        Some(Self {
            covered: Covered::by(BUILDER_BATTLE, screen),
            size,
            buildings: standing(&seen, &grid),
            grid,
        })
    }

    /// Where to land, the best place first.
    pub fn spots(&self) -> Vec<Landing> {
        let landings = |angle: f64| -> Vec<Landing> {
            let landing = |away: &f64| {
                let sides = sides(&self.buildings, angle, *away);
                let spots = sides.map(|at| self.on_screen(at));
                let mut free = spots.into_iter().filter(|at| self.is_free(*at));
                // The middle has to be free, the sides are a bonus.
                let middle = free.next().filter(|at| *at == spots[0])?;
                Some([middle].into_iter().chain(free).collect())
            };
            AWAY.iter().filter_map(landing).collect()
        };
        let ways = ways(&self.buildings).into_iter().map(landings);
        let free = ways.filter(|landings| !landings.is_empty());
        free.take(TRIES).flatten().collect()
    }

    /// Places all around the base where units can land, in tiles.
    pub fn edge(&self) -> Vec<(f64, f64)> {
        let mut edge = around(&self.buildings);
        edge.retain(|at| self.is_reachable(*at));
        edge
    }

    /// All of it, for a recording: buildings by their middles and sizes in tiles, how wide a tile
    /// is and where the map's middle is on the screen.
    pub fn told(&self) -> Value {
        let buildings = self.buildings.iter();
        let buildings: Vec<Value> = buildings
            .map(|b| json!([b.name, b.at.0, b.at.1, b.size]))
            .collect();
        json!({
            "tile": self.grid.tile,
            "middle": [self.grid.x, self.grid.y],
            "screen": [self.size.0, self.size.1],
            "buildings": buildings,
        })
    }

    pub fn is_reachable(&self, at: (f64, f64)) -> bool {
        self.is_free(self.on_screen(at))
    }

    /// Whether that's in view, and no button is over it.
    fn is_free(&self, (x, y): (f64, f64)) -> bool {
        let (w, h) = self.size;
        let rim = RIM * h;
        let inside = |at: f64, end: f64| (rim..end - rim).contains(&at);
        inside(x, w) && inside(y, h) && !self.covered.has((x, y))
    }

    /// The same place, but some tiles further away from the base.
    pub fn further(&self, at: (f64, f64), tiles: f64) -> (f64, f64) {
        further(&self.buildings, at, tiles)
    }

    /// Where a place is on the screen, in pixels.
    pub fn on_screen(&self, (a, b): (f64, f64)) -> (f64, f64) {
        self.grid.screen(a, b)
    }

    pub fn grid(&self) -> Grid {
        self.grid
    }

    pub fn buildings(&self) -> &[Standing] {
        &self.buildings
    }

    /// Those of its buildings that are seen again on a later picture.
    pub fn still(&self, found: &[Found], kinds: &[Kind]) -> Vec<Standing> {
        let now = standing(&seen(found, kinds), &self.grid);
        let same = |one: &Standing, new: &Standing| {
            (new.at.0 - one.at.0).hypot(new.at.1 - one.at.1) < one.size / 2.0
        };
        let mut still = self.buildings.clone();
        still.retain(|one| now.iter().any(|new| same(one, new)));
        still
    }
}

/// Places all around some buildings where units can land, in tiles.
pub(crate) fn around(buildings: &[Standing]) -> Vec<(f64, f64)> {
    let ways = (0..EDGE).map(|i| i as f64 / EDGE as f64 * TAU);
    ways.map(|angle| outside(buildings, angle, AWAY[0]))
        .collect()
}

/// Where the bot lands by itself in tiles, the best places first, like `Ground::spots` without a
/// screen: each with its middle and both sides.
pub(crate) fn landings(buildings: &[Standing]) -> Vec<[(f64, f64); 3]> {
    let ways = ways(buildings).into_iter().take(TRIES);
    ways.map(|angle| sides(buildings, angle, AWAY[0])).collect()
}

/// The directions to land from, seen from the middle of a base, the calmest first.
fn ways(buildings: &[Standing]) -> Vec<f64> {
    let ways = (0..AROUND).map(|i| i as f64 / AROUND as f64 * TAU);
    let mut ways: Vec<(f64, f64)> = ways
        .map(|angle| (cost(buildings, outside(buildings, angle, AWAY[0])), angle))
        .collect();
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));
    ways.into_iter().map(|(_, angle)| angle).collect()
}

/// The places of one landing: its middle, and one on each side.
fn sides(buildings: &[Standing], angle: f64, away: f64) -> [(f64, f64); 3] {
    [0.0, FAN, -FAN].map(|turn| outside(buildings, angle + turn, away))
}

/// The middle of all buildings.
fn middle(buildings: &[Standing]) -> (f64, f64) {
    let n = buildings.len().max(1) as f64;
    let sum = buildings.iter().fold((0.0, 0.0), |sum: (f64, f64), one| {
        (sum.0 + one.at.0, sum.1 + one.at.1)
    });
    (sum.0 / n, sum.1 / n)
}

/// The same place, but some tiles further away from the middle of a base.
pub(crate) fn further(buildings: &[Standing], (a, b): (f64, f64), tiles: f64) -> (f64, f64) {
    let from = middle(buildings);
    let (right, down) = (a - from.0, b - from.1);
    let far = right.hypot(down).max(0.1);
    (a + right / far * tiles, b + down / far * tiles)
}

fn seen<'a>(found: &[Found], kinds: &'a [Kind]) -> Vec<(&'a Kind, [f64; 4])> {
    found
        .iter()
        .filter(|f| f.score > SURE)
        .filter_map(|f| Some((kinds.get(f.class)?, f.area.map(f64::from))))
        .filter(|(kind, _)| kind.name.starts_with(BUILDER))
        .collect()
}

/// Their middles in tiles, and their names without what says that they're from here.
fn standing(seen: &[(&Kind, [f64; 4])], grid: &Grid) -> Vec<Standing> {
    let standing = |(kind, [x0, y0, x1, y1]): &(&Kind, [f64; 4])| Standing {
        name: kind.name.trim_start_matches(BUILDER).into(),
        at: grid.tile(f64::midpoint(*x0, *x1), f64::midpoint(*y0, *y1)),
        size: f64::from(kind.size),
    };
    seen.iter().map(standing).collect()
}

/// How far a base is from the middle of the part of the screen that's free, to the right
/// and down, in parts of its height. `None` if there's no base to see.
pub fn off(found: &[Found], kinds: &[Kind], screen: Layout) -> Option<(f64, f64)> {
    let (w, h) = (screen.width as f64, screen.height as f64);
    let seen = seen(found, kinds);
    if seen.len() < FEWEST {
        return None;
    }
    let edge = |i: usize, far: fn(f64, f64) -> f64| {
        seen.iter()
            .map(|(_, area)| area[i])
            .reduce(far)
            .unwrap_or(0.0)
    };
    let x = f64::midpoint(edge(0, f64::min), edge(2, f64::max));
    let y = f64::midpoint(edge(1, f64::min), edge(3, f64::max));
    Some(((x - w / 2.0) / h, y / h - MIDDLE))
}

/// The first place in a direction that's `away` from every building further in.
fn outside(buildings: &[Standing], angle: f64, away: f64) -> (f64, f64) {
    let (from, (sin, cos)) = (middle(buildings), angle.sin_cos());
    let at = |far: f64| (from.0 + cos * far, from.1 + sin * far);
    // Walked from the outside, so it doesn't end up in a gap.
    let mut far = 40.0;
    while far > 0.0 && buildings.iter().all(|one| one.distance(at(far)) > away) {
        far -= 0.25;
    }
    at(far + 0.25)
}

/// What units have to stand there. How far it is to the hall doesn't count: whoever lands where
/// it's calm is still there when it gets hard. In real battles with the same army that reached the
/// second village 8 of 8 times, and 3 of 9 before.
fn cost(buildings: &[Standing], at: (f64, f64)) -> f64 {
    let hurt = |one: &Standing| danger(&one.name) * (1.0 - one.distance(at) / RANGE).max(0.0);
    buildings.iter().map(hurt).sum()
}

fn danger(name: &str) -> f64 {
    match name {
        "Giant Cannon" | "Mega Tesla" | "X-Bow" | "Lava Launcher" | "Roaster" => 1.5,
        "Cannon" | "Archer Tower" | "Double Cannon" | "Firecrackers" | "Hidden Tesla"
        | "Air Bombs" | "Multi Mortar" | "Crusher" => 1.0,
        "Guard Post" => 0.5,
        _ => 0.0,
    }
}

impl Standing {
    /// Tiles from its edge.
    fn distance(&self, at: (f64, f64)) -> f64 {
        let off = |v: f64, middle: f64| ((v - middle).abs() - self.size / 2.0).max(0.0);
        off(at.0, self.at.0).hypot(off(at.1, self.at.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Layout = Layout {
        width: 1280,
        height: 720,
        inset: 0,
        moved: (0, 0),
    };
    const GRID: Grid = Grid {
        x: 640.0,
        y: 360.0,
        tile: 35.5,
    };

    fn kinds() -> Vec<Kind> {
        [
            ("BB Builder Hall", 4),
            ("BB Gold Mine", 3),
            ("BB Cannon", 3),
        ]
        .map(|(name, size)| Kind {
            name: name.into(),
            size,
        })
        .to_vec()
    }

    fn building(class: usize, a: f64, b: f64) -> Found {
        let (x, y) = GRID.screen(a, b);
        let half = f64::from(kinds()[class].size) * GRID.tile / 2.0;
        let high = half * Grid::RATIO;
        let area = [x - half, y - high, x + half, y + high];
        Found {
            class,
            score: 0.9,
            area: area.map(|v| v as f32),
        }
    }

    #[test]
    fn lands_where_no_defenses_are() {
        // The hall in the middle, cannons on one side and mines on the other.
        let mut base = vec![building(0, 0.0, 0.0)];
        for b in [-4.0, 0.0, 4.0] {
            base.push(building(2, 5.0, b));
            base.push(building(1, -5.0, b));
        }
        let ground = Ground::new(&base, &kinds(), SCREEN).unwrap();
        let spots = ground.spots();
        let (a, _) = GRID.tile(spots[0][0].0, spots[0][0].1);
        assert!(a < -5.0, "{spots:?}");
        for (x, y) in spots.concat() {
            assert!(!ground.covered.has((x, y)));
            let at = GRID.tile(x, y);
            for one in ground.buildings() {
                assert!(one.distance(at) > AWAY[0] - 0.3, "{at:?}");
            }
        }
    }

    #[test]
    fn needs_a_base() {
        let few = [building(0, 0.0, 0.0), building(2, 5.0, 0.0)];
        assert!(Ground::new(&few, &kinds(), SCREEN).is_none());
    }
}
