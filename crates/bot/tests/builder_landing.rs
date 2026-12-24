//! Where to land on real Builder Bases. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::attack::farm::{LEAST, SIDE};
use coc_bot::builder::landing::Ground;
use coc_bot::known::{Folders, Known};

#[test]
fn lands_next_to_real_bases() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let bases = data.join("screens/builder/bases");
    if !bases.exists() || !coc_assets::models::are_ready(&data.join("models")) {
        eprintln!("skipped: no {}", bases.display());
        return;
    }
    let mut known = Known::load(&Folders::within(&data), 720).unwrap();
    for (file, buildings) in [
        ("bb5-04", 24),
        ("bb5-19", 27),
        ("bb5part-002-07", 25),
        ("bb5part-003-07", 28),
    ] {
        let frame = common::read(&bases.join(format!("{file}.png")));
        let (found, kinds) = known.find_in_builder_base(&frame, LEAST, SIDE).unwrap();
        assert!(
            found.len().abs_diff(buildings) <= 2,
            "{file}: {}",
            found.len()
        );
        let builder = |f: &&coc_vision::Found| kinds[f.class].name.starts_with("BB ");
        assert_eq!(found.iter().filter(builder).count(), found.len(), "{file}");
        let spots = Ground::new(&found, kinds, (1280.0, 720.0)).unwrap().spots();
        println!("{file}: {spots:.0?}");
        assert!(spots.len() >= 4, "{file}");
        for (x, y) in spots.concat() {
            let on = |f: &coc_vision::Found| {
                let [x0, y0, x1, y1] = f.area.map(f64::from);
                let (w, h) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
                ((x - x0 - w) / w).abs() + ((y - y0 - h) / h).abs() < 1.0
            };
            assert!(!found.iter().any(on), "{file}: {x:.0} {y:.0}");
        }
    }
}
