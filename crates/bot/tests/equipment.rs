//! Equipment and walls in the lists of upgrades. Skipped without `data/`.

use std::path::Path;

use coc_bot::known;
use coc_vision::screens::upgrades::{self, List, Offer};
use coc_vision::screens::walls::{self, More};
use coc_vision::screens::windows::UPGRADE_WALLS;
use coc_vision::{Lettering, Resource};

#[path = "../../vision/tests/common/mod.rs"]
mod common;

#[test]
fn reads_equipment_and_walls() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/upgrades");
    if !screens.join("equipment-top.png").exists() {
        return;
    }
    let assets = data.join("assets");
    let font = std::fs::read(assets.join("font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let names = known::upgrades(&assets, List::Equipment).unwrap();
    let open = |name: &str| common::read(&screens.join(format!("{name}.png")));
    let read = |name: &str| upgrades::read_equipment(&open(name), &lettering, &names);
    let short = |all: &[Offer]| -> Vec<(String, u32, bool, bool)> {
        let one = |o: &Offer| (o.name.clone(), o.price, o.affordable, o.spare);
        all.iter().map(one).collect()
    };
    let row = |name: &str, price, affordable, spare| (name.to_string(), price, affordable, spare);
    let top = read("equipment-top");
    let expected = [
        row("Barbarian Puppet", 2000, true, false),
        row("Rage Vial", 2000, true, false),
        row("Archer Puppet", 2100, true, false),
        row("Henchmen Puppet", 120, true, false),
        row("Dark Orb", 120, true, false),
        row("Eternal Tome", 1900, true, false),
        row("Life Gem", 1900, true, false),
        row("Seeking Shield", 120, true, false),
        row("Royal Gem", 120, true, false),
    ];
    assert_eq!(short(&top), expected);
    let end = short(&read("equipment-end"));
    assert!(end.contains(&row("Vampstache", 120, true, true)), "{end:?}");
    assert!(
        end.contains(&row("Action Figure", 2400, false, true)),
        "{end:?}"
    );

    let window = open("confirm-equipment");
    let confirm = |offer| upgrades::confirm_equipment(&window, &lettering, offer);
    let (x, y) = confirm(&top[4]).unwrap();
    assert!(
        (x - 1001.0).abs() < 15.0 && (y - 622.0).abs() < 25.0,
        "{x} {y}"
    );
    assert!(confirm(&top[0]).is_none() && confirm(&top[8]).is_none());

    let level = |name: &str| walls::level(&open(name), &lettering);
    assert_eq!(level("walls-selected"), Some(13));
    assert_eq!(level("wall-selected"), Some(1));
    assert_eq!(level("list-town-hall"), None);
    let names = known::upgrades(&assets, List::Buildings).unwrap();
    let all = upgrades::read(&open("list-many-walls"), &lettering, &names);
    let wall = all.iter().find(|offer| offer.name == "Wall").unwrap();
    assert_eq!((wall.price, wall.resource), (1_000_000, Resource::Elixir));
    let button = |paid| upgrades::button(&open("walls-selected"), &lettering, paid);
    let ((gold, _), (elixir, _)) = (
        button(Resource::Gold).unwrap(),
        button(Resource::Elixir).unwrap(),
    );
    assert!(gold < elixir, "{gold} {elixir}");
    let costs = |name: &str, paid, price| {
        let frame = open(name);
        let button = upgrades::button(&frame, &lettering, paid).unwrap();
        walls::costs(&frame, &lettering, button, price)
    };
    for (name, paid, price) in [
        ("walls-three", Resource::Gold, 3000),
        ("wall-selected", Resource::Gold, 1000),
        ("walls-selected", Resource::Elixir, 1_000_000),
    ] {
        assert!(costs(name, paid, price), "{name}");
        for other in [price * 2, price * 8, price * 10, price + price / 10] {
            assert!(!costs(name, paid, other), "{name} {other}");
        }
    }

    // Several at once.
    let three = open("walls-three");
    assert_eq!(walls::count(&three, &lettering, 1), Some(3));
    assert_eq!(walls::count(&three, &lettering, 2), None);
    assert_eq!(walls::level(&three, &lettering), None);
    let near = |name: &str, more, x: f64, y: f64| {
        let (a, b) = walls::more(&open(name), &lettering, more).unwrap();
        assert!(
            (a - x).abs() < 30.0 && (b - y).abs() < 60.0,
            "{name} {more:?} {a} {b}"
        );
    };
    near("wall-one-of-many", More::Several, 397.0, 632.0);
    near("walls-selected", More::Several, 604.0, 505.0);
    near("walls-three", More::One, 397.0, 632.0);
    near("walls-three", More::Ten, 545.0, 505.0);
    assert!(
        UPGRADE_WALLS
            .button(&open("confirm-walls"), &lettering)
            .is_some()
    );
    assert!(UPGRADE_WALLS.button(&three, &lettering).is_none());
}
