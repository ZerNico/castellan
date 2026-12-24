//! The planner on recorded bases against the Python prototype. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::collections::{HashMap, HashSet};

use coc_bot::attack::plan;
use coc_bot::config::Goal;
use coc_game::{Building, Grid};
use coc_vision::base::{line, zone};
use coc_vision::{Base, Ground};
use humantouch::math::Rng;
use serde_json::Value;

fn base(answer: &Value) -> Base {
    let frame = common::read(&common::root().join(answer["file"].as_str().unwrap()));
    let g: Vec<f64> = serde_json::from_value(answer["grid"].clone()).unwrap();
    let grid = Grid {
        x: g[0],
        y: g[1],
        tile: g[2],
    };
    let list: Vec<(String, i32, i32, i32)> =
        serde_json::from_value(answer["buildings"].clone()).unwrap();
    let buildings = list
        .into_iter()
        .map(|(name, a, b, size)| Building { name, a, b, size });
    let buildings: Vec<Building> = buildings.collect();
    let hidden = line::hidden(&frame);
    let blocks: Vec<_> = buildings.iter().map(|b| (b.a, b.b, b.size)).collect();
    let zone = zone::read(&frame, &hidden, &grid, &blocks);
    Base {
        grid,
        buildings,
        zone,
        screen: (frame.width, frame.height),
        hud: line::hud(frame.width, frame.height),
    }
}

/// How far the best place to land is from the nearest building with a name.
fn way_to(base: &Base, name: &str, goal: Goal, reach: &HashMap<String, f64>) -> Option<f64> {
    let targets: Vec<_> = base.buildings.iter().filter(|b| b.name == name).collect();
    let value = |t: &(i32, i32)| plan::value(base, *t, goal, reach);
    let edge = base.edge();
    let best = edge.iter().max_by(|a, b| value(a).total_cmp(&value(b)))?;
    let (a, b) = (f64::from(best.0) + 0.5, f64::from(best.1) + 0.5);
    let far = targets.iter().map(|target| target.distance(a, b));
    far.min_by(f64::total_cmp)
}

#[test]
fn lands_closer_to_what_it_goes_for() {
    let Some(bases) = common::answers("plan_ref.json") else {
        return;
    };
    let reach = HashMap::new();
    for (name, goal) in [
        ("Town Hall", Goal::Stars),
        ("Dark Elixir Drill", Goal::DarkElixir),
    ] {
        let (mut loot, mut own, mut n) = (0.0, 0.0, 0);
        for base in bases.iter().map(base) {
            let ways = (
                way_to(&base, name, Goal::Loot, &reach),
                way_to(&base, name, goal, &reach),
            );
            if let (Some(a), Some(b)) = ways {
                (loot, own, n) = (loot + a, own + b, n + 1);
            }
        }
        println!(
            "{name}: {n} bases, {:.1} tiles away for loot, {:.1} for {goal:?}",
            loot / f64::from(n),
            own / f64::from(n)
        );
        assert!(n == 0 || own <= loot, "{name}");
    }
}

#[test]
fn same_tiles_and_values_as_the_prototype() {
    let (Some(bases), true) = (
        common::answers("plan_ref.json"),
        common::root().join("data/testset/reach.json").exists(),
    ) else {
        return;
    };
    let reach = std::fs::read_to_string(common::root().join("data/testset/reach.json"));
    let reach: HashMap<String, f64> = serde_json::from_str(&reach.unwrap()).unwrap();
    let (mut all, mut other, mut worst) = (0, 0, 0.0_f64);
    for answer in &bases {
        let base = base(answer);
        let truth: Vec<(i32, i32, f64)> = serde_json::from_value(answer["edge"].clone()).unwrap();
        let found: HashSet<(i32, i32)> = base.edge().into_iter().collect();
        // It didn't know about the buttons that boost the army.
        let reached = |(a, b): &(i32, i32)| base.in_reach(f64::from(*a) + 0.5, f64::from(*b) + 0.5);
        let tiles = truth.iter().map(|t| (t.0, t.1));
        let tiles: HashSet<(i32, i32)> = tiles.filter(reached).collect();
        all += tiles.len();
        other += found.symmetric_difference(&tiles).count();
        for (a, b, value) in &truth {
            worst = worst.max((plan::value(&base, (*a, *b), Goal::Loot, &reach) - value).abs());
        }
        // Every troop gets a place it can land on.
        for seed in 0..20 {
            let waves = plan::plan(&base, Goal::Loot, 41, 2, &[], &reach, &mut Rng::new(seed));
            assert_eq!(waves.iter().map(Vec::len).sum::<usize>(), 41);
            for (a, b) in waves.concat() {
                assert_eq!(
                    base.zone.at(a.floor() as i32, b.floor() as i32),
                    Ground::Free
                );
            }
        }
    }
    println!(
        "{} bases: {other} of {all} landing tiles differ, values by at most {worst:.4}",
        bases.len()
    );
    assert!(other * 200 < all && worst < 0.001);
}

#[test]
fn nothing_lands_on_a_button() {
    let picture = common::root().join("data/screens/battle/boosts.png");
    if !picture.exists() {
        return;
    }
    let frame = common::read(&picture);
    let hud = line::hud(frame.width, frame.height);
    let covers = |x: usize, y: usize| hud[y * frame.width + x];
    // End Battle, Boost Army, Boost Heroes and Next. The village is above and between them.
    for x in [90, 280, 500, 1160] {
        assert!(covers(x, 537), "{x}");
    }
    assert!(!covers(280, 480) && !covers(800, 537));
}
