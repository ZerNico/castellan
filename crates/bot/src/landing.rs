//! Where to put the units of a Builder Base battle. They start close together, but
//! not in one clump, which a single hit would take down.

use coc_vision::{Found, Kind};

/// How sure the detector has to be.
const SURE: f32 = 0.5;
/// With fewer buildings than this it isn't a base, or not in view yet.
const FEWEST: usize = 5;
/// A tile is this high compared to its width.
const FLAT: f64 = 0.75;
/// Directions to look at.
const AROUND: usize = 24;
/// Tiles between the buildings and the units: some for walls and the red line,
/// and more if that wasn't enough.
const AWAY: [f64; 3] = [2.5, 4.0, 5.5];
/// How far the sides are turned from the middle, seen from the base's, in radians.
const FAN: f64 = 0.3;
/// How many directions are worth a try.
const TRIES: usize = 4;
/// Between the names and the cards, in parts of the screen's height.
const FREE: (f64, f64) = (0.1, 0.76);
/// How far the buttons that boost the army reach from the left, in the same.
const POTIONS: f64 = 0.87;
/// Defenses this many tiles away don't matter.
const RANGE: f64 = 10.0;

/// A building on a flat map, in tiles from the middle of the screen.
#[derive(Clone, Copy, Debug)]
struct Place {
    at: (f64, f64),
    half: f64,
    /// How much it hurts. None for those that don't.
    danger: f64,
    hall: bool,
}

/// Places to tap for one landing: its middle, and one on each side.
pub type Landing = Vec<(f64, f64)>;

/// Where to land, the best place first. Empty if there's no base to see.
pub fn spots(found: &[Found], kinds: &[Kind], screen: (f64, f64)) -> Vec<Landing> {
    let seen = seen(found, kinds);
    if seen.len() < FEWEST {
        return Vec::new();
    }
    let mut tiles: Vec<f64> = seen
        .iter()
        .map(|(kind, [x0, _, x1, _])| (x1 - x0) / f64::from(kind.size))
        .collect();
    tiles.sort_by(f64::total_cmp);
    let map = Map {
        tile: tiles[tiles.len() / 2],
        middle: (screen.0 / 2.0, screen.1 / 2.0),
    };
    let places: Vec<Place> = seen
        .iter()
        .map(|(kind, [x0, y0, x1, y1])| Place {
            at: map.tile(f64::midpoint(*x0, *x1), f64::midpoint(*y0, *y1)),
            half: f64::from(kind.size) / 2.0,
            danger: danger(&kind.name),
            hall: matches!(kind.name.as_str(), "BB Builder Hall" | "BB OTTOs Outpost"),
        })
        .collect();
    let n = places.len() as f64;
    let sum = places
        .iter()
        .fold((0.0, 0.0), |s, p| (s.0 + p.at.0, s.1 + p.at.1));
    let center = (sum.0 / n, sum.1 / n);
    let hall = places.iter().find(|p| p.hall).map_or(center, |p| p.at);

    let mut ways: Vec<(f64, Vec<Landing>)> = (0..AROUND)
        .filter_map(|i| {
            let angle = i as f64 / AROUND as f64 * std::f64::consts::TAU;
            let at = |away: f64, turn: f64| {
                let (sin, cos) = (angle + turn).sin_cos();
                outside(&places, center, (cos, sin), away)
            };
            let landing = |away: &f64| -> Option<Landing> {
                let spots = [0.0, FAN, -FAN].map(|turn| map.screen(at(*away, turn)));
                let mut free = spots.into_iter().filter(|at| reachable(*at, screen));
                // The middle has to be free, the sides are a bonus.
                let middle = free.next().filter(|at| *at == spots[0])?;
                Some([middle].into_iter().chain(free).collect())
            };
            let free: Vec<Landing> = AWAY.iter().filter_map(landing).collect();
            (!free.is_empty()).then(|| (cost(&places, hall, at(AWAY[0], 0.0)), free))
        })
        .collect();
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));
    ways.truncate(TRIES);
    ways.into_iter()
        .flat_map(|(_, landings)| landings)
        .collect()
}

fn seen<'a>(found: &[Found], kinds: &'a [Kind]) -> Vec<(&'a Kind, [f64; 4])> {
    found
        .iter()
        .filter(|f| f.score > SURE)
        .filter_map(|f| Some((kinds.get(f.class)?, f.area.map(f64::from))))
        .filter(|(kind, _)| kind.name.starts_with("BB "))
        .collect()
}

/// How far a base is from the middle of the part of the screen that's free, to the right
/// and down, in parts of its height. `None` if there's no base to see.
pub fn off(found: &[Found], kinds: &[Kind], (w, h): (f64, f64)) -> Option<(f64, f64)> {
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
    Some(((x - w / 2.0) / h, y / h - f64::midpoint(FREE.0, FREE.1)))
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
        .map(|p| p.danger * (1.0 - p.distance(at) / RANGE).max(0.0))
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

/// Whether a tap lands on the map: not on the cards, the names or the buttons and
/// the damage above the cards. Two of those use up potions.
fn reachable((x, y): (f64, f64), (w, h): (f64, f64)) -> bool {
    let side = x.min(w - x);
    let buttons = side < 0.3 * h || x < POTIONS * h;
    let low = if buttons { 0.62 } else { FREE.1 };
    let high = if side < 0.4 * h { 0.14 } else { FREE.0 };
    side > 0.04 * h && y > high * h && y < low * h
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

    const SCREEN: (f64, f64) = (1280.0, 720.0);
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
        let spots = spots(&base, &kinds(), SCREEN);
        let (a, _) = MAP.tile(spots[0][0].0, spots[0][0].1);
        assert!(a < -5.0, "{spots:?}");
        for (x, y) in spots.concat() {
            assert!(reachable((x, y), SCREEN));
            let at = MAP.tile(x, y);
            for f in &base {
                let [x0, y0, x1, y1] = f.area.map(f64::from);
                let place = Place {
                    at: MAP.tile(f64::midpoint(x0, x1), f64::midpoint(y0, y1)),
                    half: f64::from(kinds()[f.class].size) / 2.0,
                    danger: 0.0,
                    hall: false,
                };
                assert!(place.distance(at) > AWAY[0] - 0.3, "{at:?}");
            }
        }
    }

    #[test]
    fn needs_a_base() {
        let few = [building(0, 0.0, 0.0), building(2, 5.0, 0.0)];
        assert!(spots(&few, &kinds(), SCREEN).is_empty());
    }
}
