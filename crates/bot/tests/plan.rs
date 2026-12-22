//! The planner on recorded bases against the Python prototype. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::collections::{HashMap, HashSet};

use coc_bot::{plan, rng::Rng};
use coc_game::{Building, Grid};
use coc_vision::{Base, Ground, line, zone};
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
        let tiles: HashSet<(i32, i32)> = truth.iter().map(|t| (t.0, t.1)).collect();
        all += tiles.len();
        other += found.symmetric_difference(&tiles).count();
        for (a, b, value) in &truth {
            worst = worst.max((plan::value(&base, (*a, *b), &reach) - value).abs());
        }
        // Every troop gets a place it can land on.
        for seed in 0..20 {
            let waves = plan::plan(&base, 41, 2, &reach, &mut Rng::new(seed));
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
