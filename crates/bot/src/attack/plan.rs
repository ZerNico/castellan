//! Plans a farming attack: which edges of a base to attack, and where each
//! troop goes.
//!
//! What the attack goes for pulls, defenses that reach an edge push away. Troops go on free
//! tiles right outside the zone, spread along the edge the way a player taps.

use std::collections::HashMap;

use coc_vision::Base;

use crate::config::Goal;
use humantouch::math::Rng;

/// How much a building is worth going for, by what the attack is after.
const LOOT: [(&str, f64); 8] = [
    ("Gold Mine", 1.0),
    ("Elixir Collector", 1.0),
    ("Dark Elixir Drill", 1.6),
    ("Gold Storage", 1.4),
    ("Elixir Storage", 1.4),
    ("Dark Elixir Storage", 2.0),
    ("Town Hall", 0.8),
    ("Clan Castle", 0.2),
];
const DARK_ELIXIR: [(&str, f64); 3] = [
    ("Dark Elixir Drill", 2.5),
    ("Dark Elixir Storage", 3.5),
    ("Town Hall", 0.3),
];
const STARS: [(&str, f64); 1] = [("Town Hall", 4.0)];
/// For stars every building counts a little. Walls don't.
const ANY: f64 = 0.25;
/// Tiles until a building is only worth a third. A Town Hall is worth a longer way.
const PULL: (f64, f64) = (4.0, 8.0);
/// How dangerous a defense is.
const DANGER: [(&str, f64); 11] = [
    ("Cannon", 1.0),
    ("Archer Tower", 1.0),
    ("Mortar", 1.3),
    ("Wizard Tower", 2.0),
    ("Hidden Tesla", 1.6),
    ("Bomb Tower", 1.6),
    ("X-Bow", 2.0),
    ("Inferno Tower", 2.5),
    ("Eagle Artillery", 1.0),
    ("Scattershot", 3.0),
    ("Monolith", 3.0),
];
/// Tiles a defense shoots if the game's tables don't say.
const REACH: f64 = 9.0;
/// Waves start at least this many tiles apart, so one splash can't hit both.
const APART: f64 = 7.0;
/// Tiles around a place where units couldn't land that aren't tried again.
const AVOID: f64 = 5.0;
/// Tiles a wave spreads to each side.
const SPREAD: f64 = 4.5;

fn weight(table: &[(&str, f64)], name: &str) -> f64 {
    table.iter().find(|(n, _)| *n == name).map_or(0.0, |t| t.1)
}

/// How dangerous a building is, 0 if it isn't.
pub fn danger(name: &str) -> f64 {
    weight(&DANGER, name)
}

/// What a building is worth, and from how far.
fn worth(name: &str, goal: Goal) -> (f64, f64) {
    match goal {
        Goal::Loot => (weight(&LOOT, name), PULL.0),
        Goal::DarkElixir => (weight(&DARK_ELIXIR, name), PULL.1),
        Goal::Stars => match weight(&STARS, name) {
            0.0 => (ANY, PULL.0),
            most => (most, PULL.1),
        },
    }
}

/// What landing on a tile is worth: what the attack is after close by, minus the
/// defenses that cover it. `reach` is how many tiles each defense shoots.
pub fn value(base: &Base, tile: (i32, i32), goal: Goal, reach: &HashMap<String, f64>) -> f64 {
    let (a, b) = (f64::from(tile.0) + 0.5, f64::from(tile.1) + 0.5);
    let one = |building: &coc_game::Building| {
        let far = building.distance(a, b);
        let reach = reach.get(&building.name).copied().unwrap_or(REACH);
        let danger = 0.35 * weight(&DANGER, &building.name) * (1.0 - far / (reach + 1.0)).max(0.0);
        let (worth, pull) = worth(&building.name, goal);
        worth * (-far / pull).exp() - danger
    };
    base.buildings.iter().map(one).sum()
}

/// How good the best edges are that can be reached, for so many waves.
pub fn best(base: &Base, goal: Goal, waves: usize, reach: &HashMap<String, f64>) -> f64 {
    let edge = base.edge().into_iter();
    let mut ranked: Vec<(f64, (i32, i32))> = edge
        .map(|tile| (value(base, tile, goal, reach), tile))
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut starts: Vec<(f64, (i32, i32))> = Vec::new();
    for (value, tile) in ranked {
        let far =
            |other: (i32, i32)| f64::from(tile.0 - other.0).hypot(f64::from(tile.1 - other.1));
        if starts.len() < waves && starts.iter().all(|(_, other)| far(*other) > APART) {
            starts.push((value, tile));
        }
    }
    starts.iter().map(|(value, _)| value).sum()
}

/// Places on the map for `troops`, one after the other, in `waves` on the best
/// edges, but not close to those to `avoid`. Empty if there's nowhere to land.
pub fn plan(
    base: &Base,
    goal: Goal,
    troops: usize,
    waves: usize,
    avoid: &[(f64, f64)],
    reach: &HashMap<String, f64>,
    rng: &mut Rng,
) -> Vec<Vec<(f64, f64)>> {
    let mut edge = base.edge();
    edge.retain(|(a, b)| {
        let apart = |(x, y): &(f64, f64)| (f64::from(*a) - x).hypot(f64::from(*b) - y);
        avoid.iter().all(|place| apart(place) > AVOID)
    });
    if edge.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(f64, (i32, i32))> = edge
        .iter()
        .map(|t| (value(base, *t, goal, reach), *t))
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let far = |a: (i32, i32), b: (i32, i32)| f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1));

    let mut starts: Vec<(i32, i32)> = Vec::new();
    let mut left = troops;
    let mut out = Vec::new();
    for wave in 0..waves {
        let share = troops as f64 / waves as f64 * rng.range(0.85, 1.15);
        let count = if wave + 1 == waves {
            left
        } else {
            (share.round() as usize).min(left)
        };
        left -= count;
        let apart = |t: &(i32, i32)| starts.iter().all(|s| far(*s, *t) > APART);
        let mut open: Vec<(i32, i32)> = ranked.iter().map(|r| r.1).filter(apart).collect();
        if open.is_empty() {
            open = ranked.iter().map(|r| r.1).collect();
        }
        let top = (open.len() / 25).max(3).min(open.len());
        let start = open[rng.below(top)];
        starts.push(start);
        let near = edge.iter().copied().filter(|t| far(*t, start) <= SPREAD);
        out.push(along(near.collect(), count, rng));
    }
    out
}

/// Places for `count` taps going along some tiles and back, like a finger moves.
fn along(mut tiles: Vec<(i32, i32)>, count: usize, rng: &mut Rng) -> Vec<(f64, f64)> {
    let n = tiles.len() as f64;
    let ca = tiles.iter().map(|t| f64::from(t.0)).sum::<f64>() / n;
    let cb = tiles.iter().map(|t| f64::from(t.1)).sum::<f64>() / n;
    // The direction the tiles stretch in.
    let (mut aa, mut bb, mut ab) = (0.0, 0.0, 0.0);
    for t in &tiles {
        let (a, b) = (f64::from(t.0) - ca, f64::from(t.1) - cb);
        aa += a * a;
        bb += b * b;
        ab += a * b;
    }
    let (sin, cos) = (0.5 * (2.0 * ab).atan2(aa - bb)).sin_cos();
    let place = |t: &(i32, i32)| (f64::from(t.0) - ca) * cos + (f64::from(t.1) - cb) * sin;
    tiles.sort_by(|a, b| place(a).total_cmp(&place(b)));

    let mut at = rng.range(0.0, 0.3);
    let side = if rng.range(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
    let step = rng.range(1.2, 2.0) / count.max(1) as f64 * side;
    (0..count)
        .map(|_| {
            at += step * rng.range(0.5, 1.5);
            // Back and forth between 0 and 1.
            let part = (at.rem_euclid(2.0) - 1.0).abs();
            let tile = tiles[((part * n) as usize).min(tiles.len() - 1)];
            // Anywhere in the tile but its rim.
            let inside = |v: i32, rng: &mut Rng| f64::from(v) + rng.range(0.2, 0.8);
            (inside(tile.0, rng), inside(tile.1, rng))
        })
        .collect()
}
