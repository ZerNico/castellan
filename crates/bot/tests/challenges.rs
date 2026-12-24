//! The Clan Games' challenges from the game's tables. Skipped without `data/`.

use std::path::Path;

use coc_bot::known::challenges;

#[test]
fn only_what_farming_does_anyway_is_taken() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
    if !assets.join("tables").exists() {
        return;
    }
    let all = challenges(&assets).unwrap();
    for title in ["Building Breakdown", "Gold Grab", "Cannon Carnage"] {
        assert!(all[title], "{title}");
    }
    let others = [
        "Fire All Barrels!",
        "Eagle Artillery Elimination",
        "Gold Challenge",
        "Hunt for Three Stars",
    ];
    for title in others {
        assert!(!all[title], "{title}");
    }
}
