//! The Clan Games' challenges from the game's tables. Skipped without `data/`.

use std::path::Path;

use coc_bot::known::challenges;
use coc_bot::report::Village;

#[test]
fn only_what_battles_fulfill_is_taken() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
    if !assets.join("tables").exists() {
        return;
    }
    let all = challenges(&assets).unwrap();
    for title in ["Building Breakdown", "Gold Grab", "Cannon Carnage"] {
        assert_eq!(all[title], Some(Village::Home), "{title}");
    }
    for title in ["Builder Battle Star Master", "Fire All Barrels!"] {
        assert_eq!(all[title], Some(Village::Builder), "{title}");
    }
    let others = [
        "Eagle Artillery Elimination",
        "Gold Challenge",
        "Hunt for Three Stars",
        // Not everyone has the troop.
        "Baby Dragon Bamboozle",
    ];
    for title in others {
        assert_eq!(all[title], None, "{title}");
    }
}
