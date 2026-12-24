//! Grid and zone on recorded bases against what the Python prototype found.
//! Skipped without `data/`, because screenshots aren't in git.

mod common;

use coc_vision::base::{grid, line, zone};
use coc_vision::{Footprint, Ground};
use serde_json::Value;

#[test]
fn same_as_the_prototype() {
    let Some(bases) = common::answers("zone_ref.json") else {
        return;
    };
    let (mut tiles, mut wrong, mut time) = (0, 0, 0.0);
    let mut bad = Vec::new();
    for base in &bases {
        let file = base["file"].as_str().unwrap();
        let frame = common::read(&common::root().join(file));
        let list = |v: &Value| -> Vec<f64> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect()
        };
        let boxes = base["boxes"].as_array().unwrap().iter().map(|b| {
            let b = list(b);
            Footprint {
                x: b[0],
                y: b[1],
                width: b[2],
                tiles: b[3] as u32,
            }
        });
        let start = std::time::Instant::now();
        let hidden = line::hidden(&frame);
        let found = grid::fit(&frame, &hidden, &boxes.collect::<Vec<_>>()).unwrap();
        let truth = list(&base["grid"]);
        let (a, b) = found.tile(truth[0], truth[1]);
        let off = (a - a.round()).abs().max((b - b.round()).abs());
        let size = (found.tile / truth[2] - 1.0).abs();
        // Both may count tiles from another start.
        let (da, db) = (a.round() as i32, b.round() as i32);
        let feet = base["footprints"].as_array().unwrap().iter().map(|f| {
            let f = list(f);
            (f[0] as i32 + da, f[1] as i32 + db, f[2] as i32)
        });
        let zone = zone::read(&frame, &hidden, &found, &feet.collect::<Vec<_>>());
        time += start.elapsed().as_secs_f64();
        let origin = list(&base["origin"]);
        let mut here = 0;
        for (i, row) in base["state"].as_array().unwrap().iter().enumerate() {
            for (j, state) in list(row).iter().enumerate() {
                let state = [Ground::Free, Ground::Blocked, Ground::Unknown][*state as usize];
                let a = origin[0] as i32 + i as i32 + da;
                let b = origin[1] as i32 + j as i32 + db;
                tiles += 1;
                here += i32::from(zone.at(a, b) != state);
            }
        }
        wrong += here;
        // A few tiles at the HUD's edge flip with the last digit of the grid.
        if here > 8 || off > 0.05 || size > 0.006 {
            bad.push(format!(
                "{file}: {here} tiles, grid off {off:.3}, size {size:.4}"
            ));
        }
    }
    let each = time * 1000.0 / bases.len() as f64;
    println!(
        "{} bases, {wrong} of {tiles} tiles differ, {each:.0} ms each",
        bases.len()
    );
    bad.iter().for_each(|b| println!("{b}"));
    assert!(bad.is_empty() && f64::from(wrong) < 0.0005 * f64::from(tiles));
}
