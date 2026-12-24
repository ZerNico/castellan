//! The Clan Games on real screens. Skipped without `data/`.

mod common;

use coc_vision::Lettering;
use coc_vision::screens::clan_games::{chosen, entry, is_open, run, running, tiles};

#[test]
fn reads_challenges() {
    let screens = common::root().join("data/screens/home");
    if !screens.join("clan-games.png").exists() {
        return;
    }
    let font = common::root().join("data/assets/font/Supercell-Magic.ttf");
    let lettering = Lettering::new(std::fs::read(font).unwrap()).unwrap();
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));

    let (x, y) = entry(&read("events"), &lettering).unwrap();
    assert!(
        (x - 947.0).abs() < 8.0 && (y - 503.0).abs() < 8.0,
        "{x} {y}"
    );
    for none in ["clan-games", "calendar"] {
        assert_eq!(entry(&read(none), &lettering), None, "{none}");
    }

    for (file, open, runs) in [
        ("clan-games", true, false),
        ("clan-games-running", true, true),
        ("calendar", false, false),
        ("journey", false, false),
    ] {
        let frame = read(file);
        assert_eq!(is_open(&frame, &lettering), open, "{file}");
        assert_eq!(running(&frame).is_some(), runs, "{file}");
    }

    let found = tiles(&read("clan-games"), &lettering);
    let found: Vec<_> = found
        .iter()
        .map(|t| (t.at.0 as u32 / 50, t.at.1 as u32 / 50, t.points, t.home))
        .collect();
    let expected = [
        (10, 4, 600, false),
        (10, 8, 600, true),
        (14, 4, 600, false),
        (14, 8, 150, true),
        (17, 4, 200, false),
        (17, 8, 600, true),
        (20, 4, 300, false),
        (20, 8, 150, true),
    ];
    assert_eq!(found, expected);
    assert!(tiles(&read("clan-games-running"), &lettering).is_empty());

    let titles = [
        "Wall Whacker",
        "Building Breakdown",
        "Gold Grab",
        "Unhappy Camper",
    ];
    let one = |file| chosen(&read(file), &lettering, titles.into_iter()).map(|(title, _)| title);
    assert_eq!(one("clan-games-start"), Some("Building Breakdown"));
    assert_eq!(one("clan-games"), None);
    assert_eq!(one("clan-games-trash"), None);
    let one = |file| run(&read(file), &lettering, titles.into_iter());
    assert_eq!(one("clan-games-trash"), Some("Building Breakdown"));
    assert_eq!(one("clan-games-start"), None);
    let (x, y) = running(&read("clan-games-running")).unwrap();
    assert!(
        (490.0..605.0).contains(&x) && (140.0..300.0).contains(&y),
        "{x} {y}"
    );
}
