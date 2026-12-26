//! Where to put the units of a Builder Base battle. They start close together, but
//! not in one clump, which a single hit would take down.

use serde_json::{Value, json};
use std::f64::consts::TAU;

use coc_game::Layout;
use coc_vision::screens::buttons::{BUILDER_BATTLE, Covered};
use coc_vision::{Found, Kind};

/// How this village's buildings are called in the game's tables.
const OURS: &str = "BB ";
/// How sure the detector has to be.
const SURE: f32 = 0.5;
/// With fewer buildings than this it isn't a base, or not in view yet.
const FEWEST: usize = 5;
/// A tile is this high compared to its width.
const FLAT: f64 = 0.75;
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
const FAN: f64 = 0.3;
/// How many directions are worth a try.
const TRIES: usize = 4;
/// The middle between the names and the cards, in parts of the screen's height.
const MIDDLE: f64 = 0.43;
/// Defenses this many tiles away don't matter.
const RANGE: f64 = 10.0;

/// A building on a flat map, in tiles from the middle of the screen.
#[derive(Clone, Debug)]
struct Place {
    at: (f64, f64),
    half: f64,
    name: String,
}

impl Place {
    fn is_hall(&self) -> bool {
        ["BB Builder Hall", "BB OTTOs Outpost"].contains(&self.name.as_str())
    }
}

/// Places to tap for one landing: its middle, and one on each side.
pub type Landing = Vec<(f64, f64)>;

/// A base on the ground, once it's in view.
pub struct Ground {
    covered: Covered,
    /// Of the screen.
    size: (f64, f64),
    map: Map,
    places: Vec<Place>,
    /// The middle of all buildings.
    center: (f64, f64),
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
        let map = Map {
            tile: tiles[tiles.len() / 2],
            middle: (screen.width as f64 / 2.0, screen.height as f64 / 2.0),
        };
        let places = map.places(&seen);
        Some(Self {
            covered: Covered::by(BUILDER_BATTLE, screen),
            size: (screen.width as f64, screen.height as f64),
            map,
            center: middle(&places),
            places,
        })
    }

    /// Where to land, the best place first.
    pub fn spots(&self) -> Vec<Landing> {
        let hall = self.places.iter().find(|p| p.is_hall());
        let hall = hall.map_or(self.center, |p| p.at);
        let mut ways: Vec<(f64, Vec<Landing>)> = (0..AROUND)
            .filter_map(|i| {
                let angle = i as f64 / AROUND as f64 * TAU;
                let landing = |away: &f64| -> Option<Landing> {
                    let spots =
                        [0.0, FAN, -FAN].map(|turn| self.on_screen(self.at(angle + turn, *away)));
                    let mut free = spots.into_iter().filter(|at| self.is_free(*at));
                    // The middle has to be free, the sides are a bonus.
                    let middle = free.next().filter(|at| *at == spots[0])?;
                    Some([middle].into_iter().chain(free).collect())
                };
                let free: Vec<Landing> = AWAY.iter().filter_map(landing).collect();
                let cost = cost(&self.places, hall, self.at(angle, AWAY[0]));
                (!free.is_empty()).then_some((cost, free))
            })
            .collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        ways.truncate(TRIES);
        ways.into_iter()
            .flat_map(|(_, landings)| landings)
            .collect()
    }

    /// Places all around the base where units can land, in tiles.
    pub fn edge(&self) -> Vec<(f64, f64)> {
        let around = (0..EDGE).map(|i| self.at(i as f64 / EDGE as f64 * TAU, AWAY[0]));
        around.filter(|at| self.is_reachable(*at)).collect()
    }

    /// All of it, for a recording: buildings by their middles and sizes in tiles, how wide a tile
    /// is and where the map's middle is on the screen.
    pub fn told(&self) -> Value {
        let buildings = self.buildings().into_iter();
        let buildings: Vec<Value> = buildings
            .map(|b| json!([b.name, b.at.0, b.at.1, b.size]))
            .collect();
        json!({
            "tile": self.map.tile,
            "middle": [self.map.middle.0, self.map.middle.1],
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
        further(self.center, at, tiles)
    }

    /// Where a place is on the screen, in pixels.
    pub fn on_screen(&self, at: (f64, f64)) -> (f64, f64) {
        self.map.screen(at)
    }

    pub fn buildings(&self) -> Vec<Standing> {
        let standing = |p: &Place| Standing {
            name: p.name.trim_start_matches(OURS).into(),
            at: p.at,
            size: 2.0 * p.half,
        };
        self.places.iter().map(standing).collect()
    }

    /// Those of its buildings that are seen again on a later picture.
    pub fn still(&self, found: &[Found], kinds: &[Kind]) -> Vec<Standing> {
        let now = self.map.places(&seen(found, kinds));
        let mut standing = self.buildings();
        standing.retain(|one| {
            let same = |p: &Place| (p.at.0 - one.at.0).hypot(p.at.1 - one.at.1) < one.size / 2.0;
            now.iter().any(same)
        });
        standing
    }

    /// The closest place to the base in a direction, `away` from its buildings.
    fn at(&self, angle: f64, away: f64) -> (f64, f64) {
        let (sin, cos) = angle.sin_cos();
        outside(&self.places, self.center, (cos, sin), away)
    }
}

/// Places all around some buildings where units can land, in tiles.
pub(crate) fn around(buildings: &[Standing]) -> Vec<(f64, f64)> {
    let place = |one: &Standing| Place {
        at: one.at,
        half: one.size / 2.0,
        name: String::new(),
    };
    let places: Vec<Place> = buildings.iter().map(place).collect();
    let center = middle(&places);
    let ways = (0..EDGE).map(|i| (i as f64 / EDGE as f64 * TAU).sin_cos());
    ways.map(|(sin, cos)| outside(&places, center, (cos, sin), AWAY[0]))
        .collect()
}

/// Where the bot lands by itself in tiles, the best places first, like `Ground::spots` without a
/// screen: each with its middle and both sides.
pub(crate) fn landings(buildings: &[Standing]) -> Vec<Vec<(f64, f64)>> {
    let place = |one: &Standing| Place {
        at: one.at,
        half: one.size / 2.0,
        name: format!("{OURS}{}", one.name),
    };
    let places: Vec<Place> = buildings.iter().map(place).collect();
    let center = middle(&places);
    let hall = places.iter().find(|p| p.is_hall());
    let hall = hall.map_or(center, |p| p.at);
    let at = |angle: f64| outside(&places, center, (angle.cos(), angle.sin()), AWAY[0]);
    let mut ways: Vec<(f64, f64)> = (0..AROUND)
        .map(|i| i as f64 / AROUND as f64 * TAU)
        .map(|angle| (cost(&places, hall, at(angle)), angle))
        .collect();
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));
    let landing = |(_, angle): &(f64, f64)| [0.0, FAN, -FAN].map(|turn| at(angle + turn)).to_vec();
    ways.iter().take(TRIES).map(landing).collect()
}

/// The middle of all buildings.
fn middle(places: &[Place]) -> (f64, f64) {
    let n = places.len().max(1) as f64;
    let sum = places
        .iter()
        .fold((0.0, 0.0), |s, p| (s.0 + p.at.0, s.1 + p.at.1));
    (sum.0 / n, sum.1 / n)
}

/// The same place, but some tiles further away from the middle of a base.
pub(crate) fn further(from: (f64, f64), (a, b): (f64, f64), tiles: f64) -> (f64, f64) {
    let (right, down) = (a - from.0, b - from.1);
    let far = right.hypot(down).max(0.1);
    (a + right / far * tiles, b + down / far * tiles)
}

fn seen<'a>(found: &[Found], kinds: &'a [Kind]) -> Vec<(&'a Kind, [f64; 4])> {
    found
        .iter()
        .filter(|f| f.score > SURE)
        .filter_map(|f| Some((kinds.get(f.class)?, f.area.map(f64::from))))
        .filter(|(kind, _)| kind.name.starts_with(OURS))
        .collect()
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
fn outside(places: &[Place], from: (f64, f64), way: (f64, f64), away: f64) -> (f64, f64) {
    let at = |far: f64| (from.0 + way.0 * far, from.1 + way.1 * far);
    // Walked from the outside, so it doesn't end up in a gap.
    let mut far = 40.0;
    while far > 0.0 && places.iter().all(|p| p.distance(at(far)) > away) {
        far -= 0.25;
    }
    at(far + 0.25)
}

/// What units have to stand there, and how far it is to the hall.
fn cost(places: &[Place], hall: (f64, f64), at: (f64, f64)) -> f64 {
    let hurt: f64 = places
        .iter()
        .map(|p| danger(&p.name) * (1.0 - p.distance(at) / RANGE).max(0.0))
        .sum();
    hurt + 0.12 * (hall.0 - at.0).hypot(hall.1 - at.1)
}

fn danger(name: &str) -> f64 {
    match name {
        "BB Giant Cannon" | "BB Mega Tesla" | "BB X-Bow" | "BB Lava Launcher" | "BB Roaster" => 1.5,
        "BB Cannon" | "BB Archer Tower" | "BB Double Cannon" | "BB Firecrackers"
        | "BB Hidden Tesla" | "BB Air Bombs" | "BB Multi Mortar" | "BB Crusher" => 1.0,
        "BB Guard Post" => 0.5,
        _ => 0.0,
    }
}

impl Place {
    /// Tiles from its edge.
    fn distance(&self, at: (f64, f64)) -> f64 {
        let off = |v: f64, middle: f64| ((v - middle).abs() - self.half).max(0.0);
        off(at.0, self.at.0).hypot(off(at.1, self.at.1))
    }
}

struct Map {
    /// How many pixels a tile is wide.
    tile: f64,
    middle: (f64, f64),
}

impl Map {
    fn places(&self, seen: &[(&Kind, [f64; 4])]) -> Vec<Place> {
        seen.iter()
            .map(|(kind, [x0, y0, x1, y1])| Place {
                at: self.tile(f64::midpoint(*x0, *x1), f64::midpoint(*y0, *y1)),
                half: f64::from(kind.size) / 2.0,
                name: kind.name.clone(),
            })
            .collect()
    }

    fn tile(&self, x: f64, y: f64) -> (f64, f64) {
        let right = (x - self.middle.0) / (self.tile / 2.0);
        let down = (y - self.middle.1) / (self.tile * FLAT / 2.0);
        (f64::midpoint(down, right), f64::midpoint(down, -right))
    }

    fn screen(&self, (a, b): (f64, f64)) -> (f64, f64) {
        (
            self.middle.0 + (a - b) * self.tile / 2.0,
            self.middle.1 + (a + b) * self.tile * FLAT / 2.0,
        )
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
    const MAP: Map = Map {
        tile: 35.5,
        middle: (640.0, 360.0),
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
        let (x, y) = MAP.screen((a, b));
        let half = f64::from(kinds()[class].size) * MAP.tile / 2.0;
        let area = [x - half, y - half * FLAT, x + half, y + half * FLAT];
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
        let (a, _) = MAP.tile(spots[0][0].0, spots[0][0].1);
        assert!(a < -5.0, "{spots:?}");
        for (x, y) in spots.concat() {
            assert!(!ground.covered.has((x, y)));
            let at = MAP.tile(x, y);
            for f in &base {
                let [x0, y0, x1, y1] = f.area.map(f64::from);
                let place = Place {
                    at: MAP.tile(f64::midpoint(x0, x1), f64::midpoint(y0, y1)),
                    half: f64::from(kinds()[f.class].size) / 2.0,
                    name: String::new(),
                };
                assert!(place.distance(at) > AWAY[0] - 0.3, "{at:?}");
            }
        }
    }

    #[test]
    fn needs_a_base() {
        let few = [building(0, 0.0, 0.0), building(2, 5.0, 0.0)];
        assert!(Ground::new(&few, &kinds(), SCREEN).is_none());
    }
}
