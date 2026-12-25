//! Raids in the Clan Capital.

mod common;

use coc_vision::Lettering;
use coc_vision::screens::raid::{self, Raid, Ready};
use coc_vision::screens::windows::{NEW_RAID, START_RAID};

#[test]
fn finds_the_way_through_a_raid() {
    let screens = common::root().join("data/screens/capital");
    if !screens.join("raid-battle.png").exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let font = Lettering::new(font.unwrap()).unwrap();
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let near = |(x, y): (f64, f64), at: (f64, f64), what: &str| {
        assert!((x - at.0).hypot(y - at.1) < 16.0, "{what} {x} {y}");
    };
    let state = |file| raid::state(&read(file), &font).map(|(state, _)| state);
    assert_eq!(state("raid-map"), Some(Raid::Closed));
    assert_eq!(state("x2"), Some(Raid::Open(4)));
    assert_eq!(state("raid-used"), Some(Raid::Open(0)));
    assert_eq!(state("raid-4"), None);
    near(
        START_RAID.button(&read("raid-1"), &font).unwrap(),
        (668.0, 611.0),
        "start",
    );
    near(
        NEW_RAID.button(&read("raid-3"), &font).unwrap(),
        (639.0, 543.0),
        "go",
    );

    let map = read("raid-map2");
    assert!(raid::is_enemy(&map, &font) && !raid::is_enemy(&read("x2"), &font));
    let found = raid::districts(&map, &font);
    let shares: Vec<_> = found.iter().map(|one| (one.name, one.share)).collect();
    println!("{found:?}");
    assert_eq!(shares[0], ("Barbarian Camp", 19));
    assert!(shares.contains(&("Wizard Valley", 0)));
    assert_eq!(shares.len(), 4);
    assert!(shares.iter().all(|(name, _)| *name != "Capital Peak"));
    assert!(
        shares[1..].iter().all(|(_, share)| *share == 0),
        "{shares:?}"
    );
    near(
        raid::attack(&read("raid-5"), &font).unwrap(),
        (756.0, 638.0),
        "attack",
    );
    assert!(raid::attack(&map, &font).is_none());

    assert!(matches!(
        raid::ready(&read("raid-attack"), &font),
        Some(Ready::Edit(_))
    ));
    let Some(Ready::Attack(at)) = raid::ready(&read("raid-ready"), &font) else {
        panic!("not ready")
    };
    near(at, (1055.0, 412.0), "now");
    let raid::Change { unit, save } = raid::change(&read("raid-army"), &font).unwrap();
    near(unit.unwrap(), (215.0, 465.0), "unit");
    near(save, (845.0, 304.0), "save");
    assert_eq!(
        raid::change(&read("raid-army-full"), &font).unwrap().unit,
        None
    );

    let (share, at) = raid::done(&read("raid-end"), &font).unwrap();
    assert_eq!(share, Some(19));
    near(at, (639.0, 620.0), "map");
    assert!(raid::done(&read("raid-late"), &font).is_none());
}

#[test]
fn lands_at_the_side_of_the_district() {
    let file = common::root().join("data/screens/capital/raid-battle.png");
    if !file.exists() {
        return;
    }
    let front = raid::front(&common::read(&file)).unwrap();
    println!("{front:?}");
    // Up to the left, not along the end of the map.
    assert!(front.ahead.0 < 0.0 && front.ahead.1 < 0.0);
    assert!(front.to.0 - front.from.0 > 120.0);
    let places = front.places(6, 12.0);
    let inside = |(x, y): &(f64, f64)| (420.0..800.0).contains(x) && (205.0..400.0).contains(y);
    assert!(places.iter().all(inside), "{places:?}");
    // Later there's more than one zone.
    let file = common::root().join("data/screens/capital/raid-battle2.png");
    let front = raid::front(&common::read(&file)).unwrap();
    println!("{front:?} {:?}", front.places(4, 10.0));
}
