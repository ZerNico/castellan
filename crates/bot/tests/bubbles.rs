//! Finds the bubbles over mines, collectors and drills. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::known;
use coc_vision::Resource::{DarkElixir, Elixir, Gold};

#[test]
fn finds_every_bubble() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/bubbles");
    if !screens.exists() {
        eprintln!("skipped: no {}", screens.display());
        return;
    }
    let bubbles = known::bubbles(&data.join("assets"), 720).unwrap();
    let count = |file: &str| {
        let start = std::time::Instant::now();
        let found = bubbles.find(&common::read(&screens.join(file)));
        println!("{file}: {} in {:?}", found.len(), start.elapsed());
        [Gold, Elixir, DarkElixir].map(|resource| {
            let of = |full| {
                let these = found
                    .iter()
                    .filter(|b| b.resource == resource && b.full == full);
                these.count()
            };
            (of(false), of(true))
        })
    };
    assert_eq!(count("th13.png"), [(0, 7), (7, 0), (3, 0)]);
    assert_eq!(count("th3.png"), [(0, 2), (0, 2), (0, 0)]);
}
