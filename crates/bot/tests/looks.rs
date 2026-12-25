//! How full collectors are and which level Town Halls have on recorded bases.
//! Collectors are compared with the answers of the
//! Python version, corrected where Rust's fit much better. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::known;
use coc_game::{Building, Grid};

#[test]
fn reads_how_full_collectors_are() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(answers) = std::fs::read_to_string(root.join("data/testset/fill_ref.json")) else {
        eprintln!("skipped: no answers");
        return;
    };
    let answers: Vec<serde_json::Value> = serde_json::from_str(&answers).unwrap();
    let collectors = known::collectors(&root.join("data/assets")).unwrap();
    let (mut same, mut all, mut time) = (0, 0, 0.0);
    for base in &answers {
        let frame = common::read(&root.join(base["file"].as_str().unwrap()));
        let number = |i: usize| base["grid"][i].as_f64().unwrap();
        let grid = Grid {
            x: number(0),
            y: number(1),
            tile: number(2),
        };
        for answer in base["collectors"].as_array().unwrap() {
            let at = |key: &str| answer[key].as_i64().unwrap() as i32;
            let building = Building {
                name: "Elixir Collector".into(),
                a: at("a"),
                b: at("b"),
                size: 3,
            };
            let start = std::time::Instant::now();
            let found = collectors.read(&frame, &grid, &[building]);
            time += start.elapsed().as_secs_f64();
            // What the other version isn't sure of doesn't count.
            if answer["rest"].as_f64().unwrap() > 0.6 {
                continue;
            }
            all += 1;
            let right = (at("level") as u32, at("fill") as u32);
            let found = found.first().map(|r| (r.level, r.state, r.rest));
            if found.is_some_and(|(level, fill, _)| (level, fill) == right) {
                same += 1;
            } else {
                println!("{} {answer}: {found:?}", base["file"]);
            }
        }
    }
    let each = time * 1000.0 / f64::from(all);
    println!("{same} of {all} the same, {each:.0} ms each");
    assert_eq!(same, all);
}

#[test]
fn reads_town_halls_levels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(answers) = std::fs::read_to_string(root.join("data/testset/halls_ref.json")) else {
        eprintln!("skipped: no answers");
        return;
    };
    let answers: Vec<serde_json::Value> = serde_json::from_str(&answers).unwrap();
    let halls = known::halls(&root.join("data/assets")).unwrap();
    let (mut right, mut wrong, mut time) = (0, 0, 0.0);
    for answer in &answers {
        let frame = common::read(&root.join(answer["file"].as_str().unwrap()));
        let number = |i: usize| answer["grid"][i].as_f64().unwrap();
        let grid = Grid {
            x: number(0),
            y: number(1),
            tile: number(2),
        };
        let at = |key: &str| answer[key].as_i64().unwrap() as i32;
        let building = Building {
            name: "Town Hall".into(),
            a: at("a"),
            b: at("b"),
            size: 4,
        };
        let start = std::time::Instant::now();
        let found = halls.read(&frame, &grid, &[building]);
        time += start.elapsed().as_secs_f64();
        let found = found.first().map(|r| (r.level, r.rest));
        if found.is_some_and(|(level, _)| level == at("level") as u32) {
            right += 1;
        } else {
            // Some wear a skin that isn't known. That's fine, a wrong level isn't.
            wrong += usize::from(found.is_some());
            println!("{} is {}: {found:?}", answer["file"], answer["level"]);
        }
    }
    let each = time * 1000.0 / answers.len() as f64;
    println!("{right} of {} right, {each:.0} ms each", answers.len());
    assert!(wrong == 0 && right * 100 >= answers.len() * 95);
}

/// Looked at by eye.
#[test]
fn tells_where_air_sweepers_blow() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folder = root.join("data/screens/sweepers");
    let Ok(answers) = std::fs::read_to_string(folder.join("answers.json")) else {
        eprintln!("skipped: no answers");
        return;
    };
    let answers: Vec<serde_json::Value> = serde_json::from_str(&answers).unwrap();
    let sweepers = known::sweepers(&root.join("data/assets")).unwrap();
    for base in &answers {
        let file = base["file"].as_str().unwrap();
        let frame = common::read(&folder.join(file));
        let number = |i: usize| base["grid"][i].as_f64().unwrap();
        let grid = Grid {
            x: number(0),
            y: number(1),
            tile: number(2),
        };
        for one in base["sweepers"].as_array().unwrap() {
            let [a, b, turned] = [0, 1, 2].map(|i| one[i].as_i64().unwrap() as i32);
            let building = Building {
                name: "Air Sweeper".into(),
                a,
                b,
                size: 2,
            };
            let found = sweepers.read(&frame, &grid, &[building]);
            let found = found.first().map(|one| one.state as i32);
            assert_eq!(found, Some(turned), "{file} at {a}, {b}");
        }
    }
}
