//! Names the units on the bar of a Town Hall 13 army with one of nearly
//! everything. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::attack::order::Group;
use coc_bot::known;
use coc_game::Frame;
use coc_vision::Lettering;
use coc_vision::screens::{cards, recipes};

const BAR: [&str; 30] = [
    "Electro Dragon",
    "Balloon",
    "Barbarian",
    "Giant",
    "Wall Breaker",
    "Archer",
    "Goblin",
    "Wizard",
    "Dragon",
    "Healer",
    "PEKKA",
    "Baby Dragon",
    "Miner",
    "Minion",
    "Valkyrie",
    "Witch",
    "Bowler",
    "Headhunter",
    "Hog Rider",
    "Ice Golem",
    "Stone Slammer",
    "Royal Champion",
    "Rage",
    "Freeze",
    "Lightning",
    "Poison",
    "Earthquake",
    "Haste",
    "Skeleton Spell",
    "Bat Spell",
];

#[test]
fn groups_units_by_their_stats() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
    if !assets.exists() {
        return;
    }
    let groups = known::groups(&assets).unwrap();
    let of = |group| {
        let units = BAR.iter().filter(|unit| groups.get(**unit) == Some(&group));
        units.copied().collect::<Vec<_>>()
    };
    assert_eq!(of(Group::Tanks), ["Giant", "Ice Golem"]);
    assert_eq!(of(Group::WallBreakers), ["Wall Breaker"]);
    assert_eq!(of(Group::Healers), ["Healer"]);
    assert_eq!(of(Group::Sieges), ["Stone Slammer"]);
    assert_eq!(of(Group::Shooters), ["Royal Champion"]);
    for (hero, group) in [
        ("Barbarian King", Group::Fighters),
        ("Archer Queen", Group::Shooters),
        ("Grand Warden", Group::Shooters),
    ] {
        assert_eq!(groups.get(hero), Some(&group), "{hero}");
    }
    for tank in [
        "Golem",
        "Lava Hound",
        "Electro Titan",
        "Root Rider",
        "Super Giant",
    ] {
        assert_eq!(groups[tank], Group::Tanks, "{tank}");
    }
}

#[test]
fn names_every_unit() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/bar");
    if !screens.exists() {
        eprintln!("skipped: no {}", screens.display());
        return;
    }
    let units = known::units(&data.join("assets")).unwrap();
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    // Each picture and the first unit that's whole in it.
    let mut files = vec![
        ("bar-0", 0),
        ("bar-1", 6),
        ("bar-2", 11),
        ("bar-3", 17),
        ("bar-4", 18),
    ];
    files.extend(["selected-1", "selected-2", "selected-3", "selected-4"].map(|f| (f, 18)));
    for (file, first) in files {
        let frame = common::read(&screens.join(format!("{file}.png")));
        let whole =
            |c: &cards::Card| c.left > if first == 0 { 0 } else { 30 } && c.left + 86 < frame.width;
        let found = cards::read(&frame, &lettering).into_iter().filter(whole);
        let names: Vec<_> = found
            .map(|card| {
                units
                    .name(&frame, &card)
                    .map_or("?".into(), |n| n.0.to_string())
            })
            .collect();
        assert_eq!(names, BAR[first..first + names.len()], "{file}");
    }
}

#[test]
fn sees_who_comes_from_the_castle() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/bar");
    if !screens.join("castle-alone.png").exists() {
        return;
    }
    let units = known::units(&data.join("assets")).unwrap();
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let siege = |frame: &Frame| -> Vec<(String, usize)> {
        let found = cards::read(frame, &lettering).into_iter();
        let found = found.filter(|card| card.kind == cards::Kind::Siege);
        let name = |card: &cards::Card| {
            if cards::is_castle(frame, card.left) {
                return cards::CASTLE.to_string();
            }
            let name = units.name(frame, card);
            name.map_or("?".into(), |(name, _)| name.to_string())
        };
        found.map(|card| (name(&card), card.left)).collect()
    };
    let open = |file: &str| common::read(&screens.join(format!("{file}.png")));
    for file in ["castle-alone", "castle-late"] {
        let frame = open(file);
        let found = siege(&frame);
        assert_eq!(found.len(), 1, "{file}");
        assert_eq!(found[0].0, cards::CASTLE, "{file}");
        let (x, y) = cards::arrows(&frame, found[0].1).unwrap();
        assert!((x - 364.0).hypot(y - 685.0) < 12.0, "{file}: {x}, {y}");
    }
    // Once it's selected its frame is white.
    let chosen = open("castle-chosen");
    let found = siege(&chosen);
    assert_eq!(found[0].0, cards::CASTLE);
    assert!(cards::selected(&chosen, found[0].1));
    assert!(!cards::selected(&open("castle-alone"), 306));
    // A siege machine is no castle, but has them, too. Others don't.
    let frame = open("castle-siege");
    assert!(!cards::is_castle(&frame, 304) && cards::arrows(&frame, 304).is_some());
    assert_eq!(cards::arrows(&frame, 99), None);
    let (frame, _) = cards::choice(&open("castle-choice"));
    let found = siege(&frame);
    let names: Vec<&str> = found.iter().map(|one| one.0.as_str()).collect();
    assert_eq!(names, [cards::CASTLE, "Stone Slammer"]);
}

#[test]
fn offers_what_players_have() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
    if !assets.exists() {
        return;
    }
    let choices = known::choices(&assets).unwrap();
    let units: Vec<_> = choices
        .units
        .iter()
        .map(|unit| unit.name.as_str())
        .collect();
    for name in ["PEKKA", "Super Giant", "Stone Slammer", "Royal Champion"] {
        assert!(units.contains(&name), "{name}");
    }
    for name in ["Golemite", "Prototype3", "BB Bomber", "Defensive Ice Golem"] {
        assert!(!units.contains(&name), "{name}");
    }
    assert!(
        choices.army.contains(&"Rage Spell".into()) && choices.buildings.contains(&"X-Bow".into())
    );
    let icons = known::icons(&assets).unwrap();
    assert!(units.iter().all(|name| icons[*name].exists()));
}

/// The ground of some sceneries has the color of sieges' and heroes' cards.
#[test]
fn ground_isnt_a_unit() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let file = data.join("screens/bar/ice.png");
    if !file.exists() {
        return;
    }
    let units = known::units(&data.join("assets")).unwrap();
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let frame = common::read(&file);
    let cards = cards::read(&frame, &lettering);
    let named = cards.iter().filter_map(|card| units.name(&frame, card));
    let names: Vec<&str> = named.map(|(name, _)| name).collect();
    println!("{} cards, {names:?}", cards.len());
    let real = [
        "Electro Dragon",
        "Balloon",
        "Stone Slammer",
        "Royal Champion",
        "Rage",
        "Freeze",
    ];
    assert_eq!(names, real);
}

#[test]
fn reads_a_heros_health() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let folder = data.join("screens/health");
    if !folder.exists() {
        return;
    }
    // Pictures, the health in percent looked at by eye, and whether the ability
    // is left.
    for (name, truth) in [
        ("full", Some((100, true))),
        ("most", Some((86, true))),
        ("half", Some((52, true))),
        ("orange", Some((40, true))),
        ("red", Some((32, true))),
        ("last", Some((7, true))),
        ("used", Some((92, false))),
        ("later", Some((72, false))),
        ("before", None),
    ] {
        let frame = common::read(&folder.join(format!("{name}.png")));
        let found = cards::health(&frame, 408, cards::Kind::Hero);
        println!("{name}: {found:?}");
        match (found, truth) {
            (Some(found), Some((left, ready))) => {
                assert!((found.left * 100.0 - f64::from(left)).abs() < 6.0, "{name}");
                assert_eq!(found.ready, ready, "{name}");
            }
            (found, truth) => assert!(found.is_none() && truth.is_none(), "{name}"),
        }
    }
    // A siege machine has a bar, too, until it's open.
    let frame = common::read(&folder.join("full.png"));
    let siege = cards::health(&frame, 306, cards::Kind::Siege).expect("no siege machine");
    assert!((0.45..0.65).contains(&siege.left), "{siege:?}");
    // The ground above cards that aren't placed yet looks a bit like a health bar.
    let frame = common::read(&folder.join("unplaced.png"));
    for left in [306, 406, 503, 600] {
        for kind in [cards::Kind::Hero, cards::Kind::Siege] {
            assert_eq!(cards::health(&frame, left, kind), None, "{left}");
        }
    }
}

#[test]
fn finds_saved_armies() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    if !data.join("screens/recipes").exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let open = |file: &str| common::read(&data.join(format!("screens/{file}.png")));
    let uses = |file: &str| recipes::uses(&open(file), &lettering);
    let layout = open("recipes/list-two").layout();
    let list = uses("recipes/list-two");
    assert_eq!(list.len(), 2, "{list:?}");
    for (i, (x, y)) in list.iter().enumerate() {
        assert!((x - 1178.0).abs() < 4.0, "{x}");
        assert_eq!(recipes::place(*y, 0.0, layout), i);
    }
    // Where a shared one can be saved.
    let saves = |file: &str| recipes::saves(&open(file), &lettering);
    for (file, count, free) in [
        ("recipes/save-top", 2, false),
        ("recipes/save-free", 3, true),
        ("recipes/save-scrolled", 1, true),
        ("recipes/save-over", 2, false),
    ] {
        let found = saves(file).unwrap();
        assert_eq!(
            (found.at.len(), found.free),
            (count, free),
            "{file} {found:?}"
        );
    }
    let end = saves("recipes/save-end").unwrap();
    assert!(end.at.len() <= 1);
    assert_eq!(saves("recipes/saved"), None);
    // Only one from a link is ever deleted.
    let imported = |file: &str| recipes::imported(&open(file), &lettering);
    let (x, y) = imported("recipes/list-end").unwrap().trash;
    assert!(
        (x - 1229.0).abs() < 6.0 && (y - 475.0).abs() < 6.0,
        "{x} {y}"
    );
    assert!(imported("recipes/saved").is_some());
    assert_eq!(imported("recipes/list-two"), None);
    // The window is a bit larger on a wide screen.
    if data.join("screens/notch").exists() {
        let wide = |file: &str| open(file).with_inset(53);
        let frame = wide("notch/recipes");
        let places = recipes::uses(&frame, &lettering).into_iter();
        let places = places.map(|(_, y)| recipes::place(y, 0.0, frame.layout()));
        assert_eq!(places.collect::<Vec<_>>(), [0, 1]);
        let (x, y) = recipes::tab(&wide("notch/army"), &lettering).unwrap();
        assert!((x - 799.0).abs() < 5.0 && (y - 65.0).abs() < 5.0, "{x} {y}");
    }
    // Empty places, the army itself and the game's own suggestions.
    for other in [
        "recipes/scrolled",
        "recipes/after-use",
        "recipes/cookbook",
        "bubbles/th3",
    ] {
        assert!(uses(other).is_empty(), "{other}");
    }
    for army in ["recipes/after-use", "bar/army-before"] {
        let (x, y) = recipes::tab(&open(army), &lettering).unwrap();
        assert!((x - 639.0).abs() < 5.0 && (y - 73.0).abs() < 5.0, "{x} {y}");
    }
    assert!(recipes::tab(&open("bubbles/th3"), &lettering).is_none());
}

#[test]
fn links_have_the_games_numbers() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/assets");
    if !assets.join("tables").exists() {
        return;
    }
    let parts = known::choices(&assets).unwrap().parts;
    // Seen in the game after opening links with them.
    for (label, id, space) in [
        ("Barbarian", 0, 1),
        ("Giant", 3, 5),
        ("P.E.K.K.A", 9, 25),
        ("Yeti", 53, 18),
        ("Stone Slammer", 62, 1),
        ("Barbarian King", 0, 25),
        ("Royal Champion", 4, 25),
        ("Rage Spell", 2, 2),
        ("Freeze Spell", 5, 1),
    ] {
        let found: Vec<_> = parts.iter().filter(|part| part.label == label).collect();
        assert_eq!(found.len(), 1, "{label}");
        assert_eq!((found[0].id, found[0].space), (id, space), "{label}");
    }
}
