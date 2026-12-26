//! Screens of the Builder Base. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::builder::to_collect;
use coc_bot::known::{self, Ability};
use coc_bot::screen::view::View;
use coc_vision::screens::builder::{self, Outcome, State};
use coc_vision::screens::builder_army;
use coc_vision::{Lettering, Resource, Words};

#[test]
fn reads_the_builder_base() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens");
    if !screens.join("builder").exists() {
        eprintln!("skipped: no {}", screens.display());
        return;
    }
    let open = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let words = Words::new(&lettering, 720);

    for (file, view) in [
        ("village", View::BuilderHome),
        ("second-village", View::BuilderHome),
        ("boat", View::BuilderHome),
        ("battle-menu", View::BuilderMenu),
        ("cart", View::Cart),
        ("star-bonus", View::Notice),
        ("one-down", View::Battle),
        ("second-stage", View::Battle),
        ("result", View::Result),
        ("home-th13", View::Home),
    ] {
        let frame = open(&format!("builder/{file}"));
        assert_eq!(View::seen(&frame, &words.find(&frame)), view, "{file}");
    }
    // Its gold is full. For the elixir, the bar's own color goes on to its end.
    let mut frame = open("builder/village");
    assert_eq!(builder::full(&frame), [true, false]);
    for y in 76..88 {
        let end = (y + 1) * frame.width;
        let filled = 3 * (end - 200);
        for x in 200..=280 {
            frame.pixels.copy_within(filled..filled + 3, 3 * (end - x));
        }
    }
    assert_eq!(builder::full(&frame), [true, true]);
    // The stars for the bonus are counted, but not behind a window or in a battle.
    for (file, counts) in [
        ("arrived", true),
        ("second-village", true),
        ("battle-menu", false),
        ("star-bonus", false),
        ("bonus-done", false),
        ("fighting", false),
        ("home-th13", false),
    ] {
        let frame = open(&format!("builder/{file}"));
        assert_eq!(builder::has_bonus(&frame, &lettering), counts, "{file}");
    }
    for home in ["bubbles/th3", "bubbles/th13", "obstacles/th3-winter"] {
        let frame = open(home);
        assert_eq!(
            View::seen(&frame, &words.find(&frame)),
            View::Home,
            "{home}"
        );
    }

    // Ready, fighting and gone, without the hero, who's always first.
    for (file, hero, ready, fighting, gone) in [
        ("found2", State::Ready, 6, 0, 0),
        ("one-down", State::Fighting, 6, 0, 0),
        ("all-down", State::Fighting, 0, 6, 0),
        ("second-stage", State::Ready, 7, 0, 1),
        ("second-down", State::Gone, 0, 5, 3),
        ("second-fighting", State::Gone, 0, 1, 7),
    ] {
        let cards = builder::cards(&open(&format!("builder/{file}")));
        println!(
            "{file}: {:?}",
            cards.iter().map(|c| (c.state, c.hero)).collect::<Vec<_>>()
        );
        assert_eq!(cards[0].state, hero, "{file}");
        assert!((cards[0].at.0 - 129.0).abs() < 8.0, "{file}");
        let count = |state| cards[1..].iter().filter(|card| card.state == state).count();
        let counts = [State::Ready, State::Fighting, State::Gone].map(count);
        assert_eq!(counts, [ready, fighting, gone], "{file}");
    }
    // Who comes from the first village can be hurt and without an ability, the last two never are.
    for (file, health, spent) in [
        ("found2", vec![100; 7], vec![]),
        (
            "second-stage",
            vec![3, 0, 60, 86, 100, 60, 100, 100, 100],
            vec![],
        ),
        (
            "second-spent",
            vec![100, 0, 0, 12, 38, 0, 52, 100, 100],
            vec![3, 4, 6],
        ),
        (
            "second-copter",
            vec![100, 0, 0, 62, 0, 0, 52, 100, 100],
            vec![3, 6],
        ),
    ] {
        let cards = builder::cards(&open(&format!("builder/{file}")));
        let ready = |card: &builder::Card| card.state == State::Ready;
        let read = cards.iter().map(|c| if ready(c) { c.health } else { 0.0 });
        let read: Vec<f64> = read.map(|part| (part * 100.0).round()).collect();
        println!("{file}: {read:?}");
        assert_eq!(read.len(), health.len(), "{file}");
        for (read, health) in read.iter().zip(health) {
            assert!(
                (read - f64::from(health)).abs() < 5.0,
                "{file}: {read} not {health}"
            );
        }
        let used = (0..cards.len()).filter(|i| ready(&cards[*i]) && cards[*i].spent);
        assert_eq!(used.collect::<Vec<_>>(), spent, "{file}");
    }
    // Anything else has no cards, so nothing is tapped there.
    for file in [
        "builder/village",
        "builder/boat",
        "builder/result",
        "builder/cart",
        "builder/star-bonus",
        "builder/battle-menu",
        "builder/home-th13",
        "bubbles/th3",
        "builder/second-corner",
        "obstacles/tree-selected",
    ] {
        assert!(builder::cards(&open(file)).is_empty(), "{file}");
    }
    for (file, damage, gold) in [
        ("result", 200, 186_000),
        ("result-54", 54, 76_000),
        ("result-97", 97, 76_000),
        ("result-50", 50, 30_000),
        ("result-182", 182, 148_000),
        ("result-83", 83, 30_000),
    ] {
        let outcome = builder::outcome(&open(&format!("builder/{file}")), &lettering);
        assert_eq!(outcome, Some(Outcome { damage, gold }), "{file}");
    }

    let near = |found: Option<(f64, f64)>, x: f64, y: f64| {
        found.is_some_and(|(fx, fy)| (fx - x).hypot(fy - y) < 6.0)
    };
    let start = std::time::Instant::now();
    let boat = |file: &str| builder::boat(&open(file));
    // A tap on this one would hit the button below it.
    assert_eq!(boat("builder/boat-at-button"), None);
    for (file, x, y) in [
        ("builder/home-th13", 310.0, 598.0),
        ("bubbles/th13", 310.0, 598.0),
        ("builder/boat", 975.0, 178.0),
        // Close to the season pass, whose button looks similar.
        ("builder/home-boat-low", 241.0, 597.0),
    ] {
        let found = boat(file);
        assert!(near(found, x, y), "{file}: {found:?}");
    }
    for file in [
        "bubbles/th3",
        "builder/second-village",
        "builder/village",
        "builder/zoomed-out",
    ] {
        assert_eq!(boat(file), None, "{file}");
    }
    println!("boats in {:?}", start.elapsed());

    let bubbles = known::bubbles(&data.join("assets"), 720).unwrap();
    let count = |file: &str| {
        let found = bubbles.find(&open(file));
        [
            Resource::BuilderGold,
            Resource::BuilderElixir,
            Resource::Gems,
        ]
        .map(|resource| {
            let own = found.iter().filter(|b| b.resource == resource);
            (
                own.clone().filter(|b| !b.full).count(),
                own.filter(|b| b.full).count(),
            )
        })
    };
    // The cart has one, too.
    assert_eq!(count("builder/boat"), [(0, 1), (2, 0), (1, 0)]);
    assert_eq!(count("builder/second-village"), [(0, 2), (2, 0), (0, 0)]);

    // The cart is red once it's full itself, with room in the storage. The gold's is, too.
    let frame = open("builder/cart-full");
    let (found, full) = (bubbles.find(&frame), builder::full(&frame));
    assert_eq!(full, [true, false]);
    let red = found.iter().filter(|bubble| bubble.full);
    assert_eq!(red.count(), 2, "{found:?}");
    let taps = to_collect(found.clone(), full);
    let cart = |x: usize, y: usize| x.abs_diff(755) < 12 && y.abs_diff(278) < 14;
    assert!(taps.iter().any(|one| cart(one.at.0, one.at.1)), "{taps:?}");
    assert!(
        taps.iter()
            .all(|one| one.resource == Resource::BuilderElixir)
    );
    // Without room for it, it stays.
    let taps = to_collect(found, [true, true]);
    assert!(taps.iter().all(|one| !one.full));
}

#[test]
fn reads_what_fighting_cards_say() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/builder");
    if !screens.exists() {
        return;
    }
    let units = known::units(&data.join("assets")).unwrap();
    // The hero's charges and health, and the troops' health.
    for (file, charges, health, troops) in [
        ("one-down", 1, 1.0, vec![]),
        (
            "first-fighting",
            0,
            0.51,
            vec![0.84, 0.62, 0.94, 1.0, 1.0, 1.0],
        ),
        ("fighting", 2, 0.42, vec![0.84, 0.76, 1.0, 1.0, 1.0, 1.0]),
        ("hero-dying", 2, 0.0, vec![0.6, 0.6, 0.2, 0.45, 1.0]),
        ("hero-used", 0, 0.2, vec![]),
        ("hero-machine", 0, 0.7, vec![]),
    ] {
        let frame = common::read(&screens.join(format!("{file}.png")));
        let cards = builder::cards(&frame);
        let hero = &cards[0];
        println!(
            "{file}: {} {:.2} {:.2?}",
            hero.charges,
            hero.health,
            cards[1..].iter().map(|c| c.health).collect::<Vec<_>>()
        );
        assert!(hero.hero && hero.state == State::Fighting, "{file}");
        assert_eq!(hero.charges, charges, "{file}");
        assert!((hero.health - health).abs() < 0.08, "{file}");
        let fighting = cards[1..].iter().filter(|c| c.state == State::Fighting);
        for (card, health) in fighting.zip(troops) {
            assert!((card.health - health).abs() < 0.12, "{file} {health}");
            let name = units.builder_name(&frame, card.at.0);
            assert_eq!(name, Some("BB Night Witch"), "{file}");
        }
    }
}

#[test]
fn troops_live_on_without_their_ability() {
    use State::{Fighting, Gone};
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let file = data.join("screens/builder/used-up.png");
    if !file.exists() {
        return;
    }
    let cards = builder::cards(&common::read(&file));
    let states: Vec<State> = cards[1..].iter().map(|card| card.state).collect();
    let lives = [
        Gone, Fighting, Fighting, Fighting, Fighting, Fighting, Gone, Fighting,
    ];
    assert_eq!(states, lives);
}

#[test]
fn knows_which_abilities_take_a_tap() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
    if !assets.exists() {
        return;
    }
    let abilities = known::abilities(&assets).unwrap();
    let of = |name: &str| abilities.get(name).copied();
    assert_eq!(of("BB Night Witch"), Some(Ability::Once));
    assert_eq!(of("BB Power PEKKA"), Some(Ability::Once));
    assert_eq!(of("BB Bomber"), Some(Ability::Again));
    assert_eq!(of("BB Cannon Cart"), Some(Ability::Switch));
    assert_eq!(of("BB Electrofire Wizard"), Some(Ability::Switch));
    // It gets one that does at a higher level.
    assert_eq!(of("BB Boxer Giant"), Some(Ability::Once));
    // It works by itself.
    assert_eq!(of("BB Beta Minion"), None);
}

#[test]
fn reads_the_damage_while_fighting() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/builder/damage");
    if !screens.exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    for damage in [8, 22, 25, 47, 54, 65, 97, 100] {
        let frame = common::read(&screens.join(format!("{damage}.png")));
        assert_eq!(builder::damage(&frame, &lettering), Some(damage));
    }
}

#[test]
fn names_troops_of_the_builder_base() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let file = data.join("screens/builder/mixed.png");
    if !file.exists() {
        return;
    }
    let units = known::units(&data.join("assets")).unwrap();
    let frame = common::read(&file);
    let cards = builder::cards(&frame);
    let names = cards[1..]
        .iter()
        .map(|card| units.builder_name(&frame, card.at.0).unwrap_or("?"));
    let expected = [
        "BB Power PEKKA",
        "BB Bomber",
        "BB Cannon Cart",
        "BB Drop Ship",
        "BB Baby Dragon",
        "BB Boxer Giant",
    ];
    assert_eq!(names.collect::<Vec<_>>(), expected);
}

#[test]
fn counts_the_units_on_a_card() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/builder/counts");
    if !screens.exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    for (file, expected) in [
        ("minions", [1, 3, 4, 1, 1, 1, 1]),
        ("minions-one", [1, 1, 4, 1, 1, 1, 1]),
        ("barbarians", [1, 4, 4, 4, 1, 1, 1]),
        ("archers", [1, 4, 4, 4, 4, 4, 4]),
    ] {
        let frame = common::read(&screens.join(format!("{file}.png")));
        let cards = [129.5, 243.0, 344.5, 445.5, 546.5, 648.0, 749.5];
        let left = cards.map(|card| builder::left_on(&frame, &lettering, card));
        assert_eq!(left, expected, "{file}");
    }
}

#[test]
fn the_other_hero_is_one_too() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/builder/counts");
    // The Battle Copter came for a fallen Battle Machine, and it's selected.
    for file in [
        "second-1798237450",
        "second-1798240866",
        "second-1798242472",
    ] {
        let file = screens.join(format!("{file}.png"));
        if !file.exists() {
            return;
        }
        let cards = builder::cards(&common::read(&file));
        assert_eq!(cards.len(), 9, "{}", file.display());
        assert!(cards[0].hero && cards[0].state == State::Ready);
        assert!(cards[1..].iter().all(|card| !card.hero));
    }
}

#[test]
fn knows_who_can_be_chosen_for_the_army() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/builder/army");
    if !screens.exists() {
        return;
    }
    let units = known::units(&data.join("assets")).unwrap();
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let open = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let names = |file: &str| {
        let cards = builder_army::cards(&open(file), &units).into_iter();
        cards.map(|card| card.name).collect::<Vec<_>>()
    };
    let troops = [
        ["Raged Barbarian", "Boxer Giant", "Bomber"].as_slice(),
        &["Cannon Cart", "Drop Ship", "Hog Glider"],
        &["Sneaky Archer", "Beta Minion", "Baby Dragon"],
        &["Night Witch", "Power PEKKA"],
    ];
    let troops: Vec<String> = troops.concat().iter().map(|t| format!("BB {t}")).collect();
    // One is locked, and so is a second hero.
    assert_eq!(names("half"), troops);
    let (above, below) = troops.split_at(6);
    let heroes = ["BB Battle Machine".to_string(), "BB Battle Copter".into()];
    let all = [&heroes[..1], above, &heroes[1..], below].concat();
    assert_eq!(names("empty"), all);
    // All places are taken.
    assert!(names("full").is_empty() && names("mixed").is_empty());

    for (file, is_open) in [
        ("empty", true),
        ("half", true),
        ("full", true),
        ("menu", false),
    ] {
        let found = builder_army::trash(&open(file), &lettering);
        assert_eq!(found.is_some(), is_open, "{file}");
    }
}

#[test]
fn used_abilities_dont_hide_that_troops_fight() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/builder");
    if !screens.join("mixed-used.png").exists() {
        return;
    }
    let read = |file: &str| builder::cards(&common::read(&screens.join(format!("{file}.png"))));
    let fighting = |cards: &[builder::Card]| -> Vec<bool> {
        let fights = |card: &builder::Card| card.state == State::Fighting;
        cards[1..].iter().map(fights).collect()
    };
    let usable =
        |cards: &[builder::Card]| -> Vec<bool> { cards[1..].iter().map(|c| c.usable).collect() };
    let (yes, no) = (true, false);
    let all = read("mixed-fighting");
    assert_eq!(fighting(&all), [yes, no, yes, yes, yes, no]);
    assert_eq!(usable(&all), [yes, no, yes, yes, yes, no]);
    // The cannon can switch back.
    let switched = read("mixed-switched");
    assert_eq!(usable(&switched), [yes, no, yes, yes, yes, yes]);
    let recharging = read("mixed-recharging");
    assert_eq!(fighting(&recharging)[1..], [yes; 5]);
    assert_eq!(usable(&recharging)[1..], [no, yes, yes, yes, yes]);
    let used = read("mixed-used");
    assert_eq!(fighting(&used), [yes, no, no, no, yes, yes]);
    assert_eq!(usable(&used), [no; 6]);
}

#[test]
fn full_charges_and_noise_dont_hide_cards() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/builder");
    if !screens.join("noisy-rims.png").exists() {
        return;
    }
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let gone = |cards: &[builder::Card]| -> Vec<usize> {
        let all = cards.iter().enumerate();
        all.filter(|(_, card)| card.state == State::Gone)
            .map(|(i, _)| i)
            .collect()
    };
    // There's no line between two full charges.
    let cards = builder::cards(&read("two-charges"));
    assert!(cards[0].hero && cards[0].state == State::Fighting);
    assert_eq!(
        (cards[0].charges, cards.len(), gone(&cards)),
        (2, 7, vec![5])
    );
    // The video's noise tears the gray rims.
    assert_eq!(builder::cards(&read("noisy-rims")).len(), 7);
    let middles = [129.5, 243.0, 344.5, 445.5, 546.5, 648.0, 749.5];
    let cards = builder::cards_at(&read("used-abilities"), &middles);
    assert_eq!((cards.len(), gone(&cards)), (7, vec![1]));
}
