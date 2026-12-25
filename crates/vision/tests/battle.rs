//! Numbers during and after battles, and the storages at home.

mod common;

use coc_game::Frame;
use coc_vision::screens::battle;
use coc_vision::{Lettering, Loot, Outcome, Scene, Stored};

#[test]
fn reads_battles_results_and_storages() {
    let screens = common::root().join("data/screens");
    if !screens.join("battle").exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let lettering = Lettering::new(font.unwrap()).unwrap();
    let open = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let loot = |gold, elixir| Loot {
        gold,
        elixir,
        dark_elixir: None,
    };
    for (file, left, damage) in [
        ("start", loot(30381, 31823), 0),
        ("early", loot(19541, 23840), 5),
        ("other", loot(15532, 6327), 0),
    ] {
        let frame = open(&format!("battle/{file}"));
        let scene = Scene::new(&frame, &lettering);
        assert_eq!(battle::loot(&scene), Some(left), "{file}");
        assert_eq!(battle::damage(&scene), Some(damage), "{file}");
        assert_eq!(battle::outcome(&scene), None, "{file}");
    }
    let result = open("battle/result");
    let outcome = Outcome {
        damage: 100,
        loot: loot(30541, 31985),
    };
    assert_eq!(
        battle::outcome(&Scene::new(&result, &lettering)),
        Some(outcome)
    );
    // With more troops below them the numbers are closer together, and so are some digits.
    for (file, damage, [gold, elixir, dark]) in [
        ("result-close", 65, [529_569, 813_728, 8055]),
        ("result-pairs", 81, [525_770, 174_392, 2258]),
    ] {
        let outcome = battle::outcome(&Scene::new(&open(&format!("battle/{file}")), &lettering));
        let loot = Loot {
            gold,
            elixir,
            dark_elixir: Some(dark),
        };
        assert_eq!(outcome, Some(Outcome { damage, loot }), "{file}");
    }
    let pairs = battle::loot(&Scene::new(&open("battle/pairs"), &lettering)).unwrap();
    assert_eq!((pairs.gold, pairs.elixir), (744_748, 1_457_737));
    // The same on a screen that's twice as high, and a bit off there.
    let small = open("battle/pairs");
    let (w, h) = (small.width * 2, small.height * 2);
    let places = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
    let pixels = places.flat_map(|(x, y)| small.pixel(x / 2, y.saturating_sub(3) / 2));
    let large = Frame::new(w, h, pixels.collect());
    let loot = battle::loot(&Scene::new(&large, &lettering)).unwrap();
    assert_eq!((loot.gold, loot.elixir), (744_748, 1_457_737));
    // If something covers a digit, it's not a smaller number.
    let mut covered = open("battle/pairs");
    for y in 88..112 {
        let at = (y * covered.width + 129) * 3;
        covered.pixels[at..at + 13 * 3].fill(120);
    }
    assert_eq!(battle::loot(&Scene::new(&covered, &lettering)), None);
    let bonus = battle::loot(&Scene::new(&open("bonus/loot-4x"), &lettering)).unwrap();
    assert_eq!(bonus.dark_elixir, Some(28160));

    let stored = |file: &str| battle::stored(&Scene::new(&open(file), &lettering));
    let small = Stored {
        gold: 17500,
        elixir: 23500,
        dark_elixir: None,
    };
    let large = Stored {
        gold: 17_000_000,
        elixir: 16_990_494,
        dark_elixir: Some(49730),
    };
    assert_eq!(stored("bubbles/th3"), Some(small));
    assert_eq!(stored("bubbles/th13"), Some(large));
}

#[test]
fn knows_when_the_storages_are_full() {
    let screens = common::root().join("data/screens");
    if !screens.join("home").exists() {
        return;
    }
    let full = |file: &str| {
        let frame = common::read(&screens.join(format!("{file}.png")));
        battle::full(&frame)
    };
    assert!(full("home/storages-full"));
    // Only elixir is, and dark elixir isn't.
    assert!(!full("home/storages-part"));
    assert!(!full("home/loot-cart"));
}

#[test]
fn plays_faster_only_once() {
    let screens = common::root().join("data/screens");
    if !screens.join("speed").exists() {
        return;
    }
    let font = common::root().join("data/assets/font/Supercell-Magic.ttf");
    let lettering = Lettering::new(std::fs::read(font).unwrap()).unwrap();
    let faster = |file: &str| {
        let frame = common::read(&screens.join(format!("{file}.png")));
        battle::faster(&Scene::new(&frame, &lettering))
    };
    let (x, y) = faster("speed/1x").unwrap();
    assert!(
        (x - 1228.0).abs() < 10.0 && (y - 409.0).abs() < 10.0,
        "{x} {y}"
    );
    for other in [
        "speed/4x",
        "battle/surrender",
        "battle/start",
        "battle/result",
    ] {
        assert_eq!(faster(other), None, "{other}");
    }
}

#[test]
fn counts_the_stars_of_the_bonus() {
    let screens = common::root().join("data/screens");
    if !screens.join("home").exists() {
        return;
    }
    let stars = |file: &str| battle::star_bonus(&common::read(&screens.join(file)));
    assert_eq!(stars("home/storages-full.png"), Some(5));
    assert_eq!(stars("bubbles/th13.png"), Some(2));
    assert_eq!(stars("home/storages-part.png"), Some(0));
    // Behind a window they're darker.
    assert_ne!(stars("home/clan-games-running.png"), Some(5));
    assert_ne!(stars("supercell-id/17-gold-pass-popup.png"), Some(5));
}
