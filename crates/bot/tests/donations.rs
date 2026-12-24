//! Requests in the clan's chat and the window to donate, on real screens. Skipped without
//! `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::known;
use coc_vision::Lettering;
use coc_vision::screens::donations::{gifts, is_open, requests};

#[test]
fn sees_what_clan_mates_ask_for() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/donate");
    if !screens.exists() {
        return;
    }
    let font = |name: &str| {
        let font = std::fs::read(data.join("assets/font").join(name)).unwrap();
        Lettering::new(font).unwrap()
    };
    let (lettering, signs) = (font("Supercell-Magic.ttf"), font("CCBackBeat-Light.ttf"));
    let units = known::units(&data.join("assets")).unwrap();
    let read = |name: &str| common::read(&screens.join(format!("{name}.png")));

    let asked = requests(&read("asked"), &lettering, &signs);
    let [request] = asked[..] else {
        panic!("{asked:?}");
    };
    let (x, y) = request.at;
    assert!(
        (x - 382.0).abs() < 5.0 && (y - 582.0).abs() < 6.0,
        "{x} {y}"
    );
    assert!(request.particular);
    // The own one has no Donate.
    for none in ["quiet", "own"] {
        assert!(
            requests(&read(none), &lettering, &signs).is_empty(),
            "{none}"
        );
    }

    let window = read("window");
    assert!(is_open(&window, &lettering));
    let found = gifts(&window, &units);
    let names: Vec<_> = found.iter().map(|gift| gift.name.unwrap()).collect();
    assert_eq!(names, ["Archer", "Bowler", "Freeze"]);
    // For gems there's nothing to give.
    let gems = read("gems");
    assert!(is_open(&gems, &lettering));
    assert!(gifts(&gems, &units).is_empty());
    assert!(!is_open(&read("asked"), &lettering));
}
