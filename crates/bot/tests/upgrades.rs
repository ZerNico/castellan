//! Reads the list of upgrades and its confirmations. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::known;
use coc_bot::screen::view::View;
use coc_game::Frame;
use coc_vision::Resource::{DarkElixir, Elixir, Gems, Gold};
use coc_vision::screens::upgrades;
use coc_vision::screens::upgrades::List;
use coc_vision::{Lettering, Words};

#[test]
fn reads_offers_and_confirmations() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/upgrades");
    if !screens.exists() {
        eprintln!("skipped: no {}", screens.display());
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let names = known::upgrades(&data.join("assets"), List::Buildings).unwrap();
    let words = Words::new(&lettering, 720);
    let open = |file: &str| {
        let frame = common::read(&screens.join(format!("{file}.png")));
        assert_eq!(View::of(&words.find(&frame)), View::Popup, "{file}");
        frame
    };
    let list = |file: &str| {
        let frame = open(file);
        assert_eq!(
            upgrades::free(&frame, &lettering, List::Buildings),
            Some(2),
            "{file}"
        );
        upgrades::read(&frame, &lettering, &names)
    };
    let short = |file: &str| {
        let offers = list(file).into_iter();
        let short = offers.map(|o| (o.name, o.price, o.resource, o.new, o.affordable));
        short.collect::<Vec<_>>()
    };
    let row = |name: &str, price, resource, new, affordable| {
        (name.to_string(), price, resource, new, affordable)
    };
    let top = [
        row("Gold Mine", 150, Elixir, true, true),
        row("Elixir Collector", 150, Gold, true, true),
        row("Builder's Hut", 500, Gems, true, false),
        row("Mortar", 5000, Gold, true, true),
        row("Bomb", 400, Gold, true, true),
    ];
    let first = short("list-top");
    assert_eq!(first[..5], top);
    // New walls are free.
    let others = [
        row("Wall", 0, Gold, true, true),
        row("Army Camp", 2000, Elixir, false, true),
        row("Gold Mine", 300, Elixir, false, true),
        row("Gold Storage", 1500, Elixir, false, true),
    ];
    assert_eq!(first[5..], others);
    let scrolled = [
        row("Gold Storage", 1500, Elixir, false, true),
        row("Gold Storage", 750, Elixir, false, true),
        row("Clan Castle", 10000, Elixir, false, false),
        row("Barracks", 20000, Elixir, false, false),
        row("Elixir Collector", 300, Gold, false, true),
        row("Elixir Storage", 3000, Gold, false, true),
        row("Elixir Storage", 750, Gold, false, true),
        row("Archer Tower", 2000, Gold, false, true),
        row("Cannon", 1000, Gold, false, true),
        row("Wall", 1000, Gold, false, true),
    ];
    assert_eq!(short("list-scrolled"), scrolled);

    // Each window only confirms its own upgrade.
    let one = |file: &str, name: &str, price: u32| {
        let mut offers = list(file).into_iter();
        offers
            .find(|o| (o.name.as_str(), o.price) == (name, price))
            .unwrap()
    };
    let camp = &one("list-top", "Army Camp", 2000);
    let mine = &one("list-full-storages", "Gold Mine", 300);
    let (for_camp, for_mine) = (open("confirm-army-camp"), open("confirm-gold-mine"));
    assert!(upgrades::confirm(&for_camp, &lettering, camp).is_some());
    assert!(upgrades::confirm(&for_mine, &lettering, mine).is_some());
    assert!(upgrades::confirm(&for_camp, &lettering, mine).is_none());
    assert!(upgrades::confirm(&for_mine, &lettering, camp).is_none());
    let mut dearer = mine.clone();
    dearer.price = 800;
    assert!(upgrades::confirm(&for_mine, &lettering, &dearer).is_none());
    let mut other = mine.clone();
    other.resource = Gold;
    assert!(upgrades::confirm(&for_mine, &lettering, &other).is_none());

    // While they're cheaper, the usual price is crossed out below the real one.
    for (file, name, price, resource) in [
        ("confirm-sale-gold", "X-Bow", 2_750_000, Gold),
        ("confirm-sale-elixir", "Grand Warden", 5_200_000, Elixir),
        ("confirm-sale-dark", "Archer Queen", 65_000, DarkElixir),
    ] {
        let mut offer = camp.clone();
        (offer.name, offer.price, offer.resource) = (name.into(), price, resource);
        let window = open(file);
        let asks = |offer: &_| upgrades::confirm(&window, &lettering, offer).is_some();
        assert!(asks(&offer), "{file}");
        offer.price = price * 3;
        assert!(!asks(&offer), "{file}");
        (offer.price, offer.resource) = (price, Gems);
        assert!(!asks(&offer), "{file}");
    }

    // A goblin who wants gems isn't a free laboratory.
    let goblin = open("goblin-researcher");
    assert_eq!(upgrades::free(&goblin, &lettering, List::Army), Some(1));
    assert!(upgrades::wants_gems(&goblin, &lettering));
    for file in ["confirm-sale-dark", "confirm-army-camp", "list-top"] {
        assert!(!upgrades::wants_gems(&open(file), &lettering), "{file}");
    }

    // His face is on the tab of the laboratory then.
    for entry in std::fs::read_dir(&screens).unwrap() {
        let file = entry.unwrap().path();
        let name = file.file_stem().unwrap().to_str().unwrap().to_string();
        let frame = common::read(&file);
        if upgrades::free(&frame, &lettering, List::Buildings).is_none() {
            continue;
        }
        let there = [
            "goblin-researcher",
            "running-lab",
            "running-heroes",
            "lab-golem",
        ];
        let expected = there.contains(&name.as_str());
        assert_eq!(upgrades::has_goblin(&frame, List::Army), expected, "{name}");
        assert!(!upgrades::has_goblin(&frame, List::Buildings), "{name}");
    }

    // Upgraded equipment is celebrated over its window, which shows the next level already.
    let mut worn = camp.clone();
    for (file, name) in [
        ("equipment-done", "Henchmen Puppet"),
        ("equipment-done-2", "Dark Orb"),
    ] {
        let frame = common::read(&screens.join(format!("{file}.png")));
        worn.name = name.into();
        assert!(upgrades::is_celebrated(&frame, &lettering, &worn), "{file}");
        worn.name = "Royal Gem".into();
        assert!(
            !upgrades::is_celebrated(&frame, &lettering, &worn),
            "{file}"
        );
    }
    let window = open("confirm-equipment");
    assert!(!upgrades::is_celebrated(&window, &lettering, &worn));

    // An upgrade that runs already isn't one that failed. The other button takes gems.
    let mut spell = camp.clone();
    spell.name = "Lightning Spell".into();
    let frame = common::read(&screens.join("started-lightning.png"));
    assert!(upgrades::is_started(&frame, &lettering, &spell));
    assert!(upgrades::confirm(&frame, &lettering, &spell).is_none());
    spell.name = "Healing Spell".into();
    assert!(!upgrades::is_started(&frame, &lettering, &spell));
    assert!(!upgrades::is_started(
        &open("confirm-army-camp"),
        &lettering,
        camp
    ));

    // Each thing about what's crafted has a button of its own, and only one is the right one.
    let craft = common::read(&screens.join("confirm-craft.png"));
    let mut part = camp.clone();
    (part.name, part.price, part.resource) = ("Crafting Station".into(), 50_000, DarkElixir);
    let (_, y) = upgrades::confirm(&craft, &lettering, &part).unwrap();
    assert!((y / craft.height as f64 - 0.26).abs() < 0.02, "{y}");
    part.price = 3_000_000;
    assert!(upgrades::confirm(&craft, &lettering, &part).is_none());

    // Before the Town Hall the game recommends other upgrades. The list is behind that.
    let before = open("before-upgrade");
    assert!(upgrades::anyway(&before, &lettering).is_some());
    assert!(!upgrades::is_open(&before, &lettering, List::Buildings));
    for (file, is_open) in [
        ("list-top", true),
        ("list-town-hall", true),
        ("list-no-builder", true),
        ("confirm-army-camp", false),
        ("confirm-sale-dark", false),
        ("goblin-researcher", false),
    ] {
        let frame = open(file);
        assert!(upgrades::anyway(&frame, &lettering).is_none(), "{file}");
        let shown = upgrades::is_open(&frame, &lettering, List::Buildings);
        assert_eq!(shown, is_open, "{file}");
    }

    // Gems stay gems, even if an update moves their picture a bit.
    let frame = open("list-top");
    let mut huts = 0;
    for right in -9..=9 {
        let from = |x: usize| (x as i32 - right).clamp(0, frame.width as i32 - 1) as usize;
        let places = (0..frame.height).flat_map(|y| (0..frame.width).map(move |x| (x, y)));
        let pixels = places.flat_map(|(x, y)| frame.pixel(from(x), y));
        let moved = Frame::new(frame.width, frame.height, pixels.collect());
        for offer in upgrades::read(&moved, &lettering, &names) {
            if offer.name == "Builder's Hut" {
                huts += 1;
                assert_eq!(offer.resource, Gems, "{right}: {offer:?}");
            }
        }
    }
    assert!(huts > 0);

    // The Town Hall's row is taller, and walls have a button in between.
    let frame = open("list-town-hall");
    let offers = upgrades::read(&frame, &lettering, &names);
    let hall = offers
        .iter()
        .find(|offer| offer.name == "Town Hall")
        .unwrap();
    assert_eq!((hall.price, hall.affordable), (25000, false));
    let wall = offers.iter().find(|offer| offer.name == "Wall").unwrap();
    assert_eq!((wall.price, wall.affordable), (1000, true));
    let selected = open("wall-selected");
    let (x, y) = upgrades::button(&selected, &lettering, Gold).unwrap();
    assert!(
        (x - 535.0).abs() < 5.0 && (y - 632.0).abs() < 5.0,
        "{x} {y}"
    );
    assert_eq!(upgrades::button(&selected, &lettering, Elixir), None);
    assert_eq!(upgrades::button(&frame, &lettering, Gold), None);
    let window = open("confirm-wall");
    assert!(upgrades::confirm(&window, &lettering, wall).is_some());

    // The laboratory's list and window look the same.
    let names = known::upgrades(&data.join("assets"), List::Army).unwrap();
    let frame = open("lab-list");
    assert_eq!(upgrades::free(&frame, &lettering, List::Buildings), Some(0));
    assert_eq!(upgrades::free(&frame, &lettering, List::Army), Some(1));
    let army = upgrades::read(&frame, &lettering, &names);
    let short: Vec<_> = army
        .iter()
        .map(|o| (o.name.as_str(), o.price, o.affordable))
        .collect();
    let expected = [
        ("Barbarian", 10000, true),
        ("Archer", 20000, false),
        ("Goblin", 45000, false),
    ];
    assert_eq!(short, expected);
    // There's also a "Wall Breaker Squad".
    let breaker = upgrades::read(&open("lab-wall-breaker"), &lettering, &names);
    let breaker: Vec<_> = breaker.iter().map(|o| (&*o.name, o.price)).collect();
    assert_eq!(breaker, [("Wall Breaker", 80000)]);
    // And a "Golemite", of which a "Golem" is most.
    let golem = upgrades::read(&open("lab-golem"), &lettering, &names);
    assert!(golem.iter().any(|offer| offer.name == "Golem"));
    assert!(golem.iter().all(|offer| offer.name != "Golemite"));
    let window = open("confirm-barbarian");
    assert!(upgrades::confirm(&window, &lettering, &army[0]).is_some());
    assert!(upgrades::confirm(&window, &lettering, &army[1]).is_none());
}

#[test]
fn finds_the_buttons_over_a_new_building() {
    let screens = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/screens");
    if !screens.join("upgrades").exists() {
        return;
    }
    let place = |file: &str| upgrades::place(&common::read(&screens.join(file)));
    for (file, x, y, apart) in [
        ("place-bomb", 702.0, 353.0, 35.0),
        ("placed-bomb", 701.0, 353.0, 35.0),
        ("place-wall", 700.0, 353.0, 35.0),
        ("place-collector", 517.0, 299.0, 35.0),
        ("place-zoomed", 929.0, 429.0, 105.0),
    ] {
        let ((yes, line), (no, _)) = place(&format!("upgrades/{file}.png")).expect(file);
        println!("{file}: {yes} {no} {line}");
        assert!((yes - x).abs() < 4.0 && (line - y).abs() < 4.0, "{file}");
        assert!((yes - no - apart).abs() < 6.0, "{file}");
    }
    // On top of others, where it can't stay.
    let taken = common::read(&screens.join("upgrades/place-taken.png"));
    assert!(upgrades::place(&taken).is_none() && upgrades::misplaced(&taken).is_some());
    for file in [
        "bubbles/th13",
        "bubbles/th3",
        "upgrades/list-top",
        "upgrades/lab-list",
        "upgrades/confirm-gold-mine",
    ] {
        assert_eq!(place(&format!("{file}.png")), None, "{file}");
    }
}

#[test]
fn reads_free_walls() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let file = data.join("screens/upgrades/free-walls.png");
    if !file.exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let names = known::upgrades(&data.join("assets"), List::Buildings).unwrap();
    let offers = upgrades::read(&common::read(&file), &lettering, &names);
    let wall = offers.iter().find(|offer| offer.name == "Wall").unwrap();
    assert_eq!((wall.price, wall.new, wall.affordable), (0, true, true));
    let free = offers.iter().filter(|offer| offer.price == 0).count();
    assert_eq!((offers.len(), free), (8, 1), "{offers:#?}");
}

#[test]
fn finds_what_stands_nowhere() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/unplaced");
    if !screens.exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let read = |name: &str| common::read(&screens.join(format!("{name}.png")));
    let (home, taken, free) = (read("home"), read("taken"), read("free"));
    assert!(upgrades::unplaced(&home, &lettering).is_some());
    let none = common::read(&data.join("screens/home/loot-cart.png"));
    assert!(upgrades::unplaced(&none, &lettering).is_none());

    let near = |found: Option<((f64, f64), (f64, f64))>, x: f64, y: f64| {
        let ((a, b), _) = found.expect("no buttons");
        assert!((a - x).abs() < 6.0 && (b - y).abs() < 6.0, "{a} {b}");
    };
    // Between buildings it's gray, on open ground green.
    assert_eq!(upgrades::place(&taken), None);
    near(upgrades::misplaced(&taken), 657.0, 314.0);
    near(upgrades::place(&free), 421.0, 490.0);
    assert_eq!(upgrades::misplaced(&home), None);
}

#[test]
fn reads_what_runs() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/upgrades");
    if !screens.exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let names = known::upgrades(&data.join("assets"), List::Buildings).unwrap();
    let read = |file: &str| {
        let frame = common::read(&screens.join(format!("{file}.png")));
        let running = upgrades::running(&frame, &lettering, &names);
        running
            .into_iter()
            .map(|one| (one.name, one.seconds))
            .collect::<Vec<_>>()
    };
    let both = [
        ("Army Camp".to_string(), 13 * 60 + 24),
        ("Barracks".to_string(), 109 * 60),
    ];
    assert_eq!(read("list-no-builder"), both);
    assert!(read("list-top").is_empty());
    // Someone can work in the Forge, too, and not every name is known. All of them are busy.
    let (minutes, hours) = (60, 60 * 60);
    let heroes = [
        ("Forge", 5 * hours + 36 * minutes),
        ("Royal Champion", 9 * hours + 34 * minutes),
        ("Minion Prince", 33 * hours),
        ("Grand Warden", 33 * hours),
        ("Barbarian King", 45 * hours),
        ("Archer Queen", 45 * hours),
    ];
    assert_eq!(
        read("running-heroes"),
        heroes.map(|(name, time)| (name.to_string(), time))
    );
    let unknown = [("Upgrade".to_string(), 45 * hours)];
    assert_eq!(read("running-lab")[..1], unknown);
    let frame = common::read(&screens.join("list-no-builder.png"));
    let total = |list| upgrades::free_and_total(&frame, &lettering, list);
    assert_eq!(total(List::Buildings), Some((0, 2)));
    assert_eq!((total(List::Army), total(List::Pets)), (Some((1, 1)), None));
}
