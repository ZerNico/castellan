//! Several walls that are selected, on real screens: how many they are, and what the button
//! says they cost. Skipped without `data/`.

mod common;

use coc_vision::screens::upgrades;
use coc_vision::screens::walls::{self, More};
use coc_vision::screens::windows::UPGRADE_WALLS;
use coc_vision::{Lettering, Resource};

#[test]
fn reads_how_many_and_what_they_cost() {
    let screens = common::root().join("data/screens/upgrades");
    if !screens.join("walls-of-2-1.png").exists() {
        return;
    }
    let font = common::root().join("data/assets/font/Supercell-Magic.ttf");
    let lettering = Lettering::new(std::fs::read(font).unwrap()).unwrap();
    let mut wrong = Vec::new();
    for count in [1, 11, 21, 31, 41, 51, 52, 53] {
        let frame = common::read(&screens.join(format!("walls-of-2-{count}.png")));
        let read = walls::count(&frame, &lettering, 2);
        let button = upgrades::button(&frame, &lettering, Resource::Gold);
        let costs =
            |count| button.is_some_and(|at| walls::costs(&frame, &lettering, at, count * 5000));
        if read != Some(count) || !costs(count) || costs(count + 1) {
            wrong.push((count, read, button, costs(count), costs(count + 1)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");

    // Without a button for ten more, the others fit into one row.
    let five = common::read(&screens.join("walls-five-in-a-row.png"));
    assert_eq!(walls::count(&five, &lettering, 1), Some(5));
    assert_eq!(walls::count(&five, &lettering, 2), None);

    let four = common::read(&screens.join("walls-four-no-more.png"));
    assert_eq!(walls::count(&four, &lettering, 1), Some(4));
    let button = upgrades::button(&four, &lettering, Resource::Gold).unwrap();
    assert!(walls::costs(&four, &lettering, button, 4000));
    let one = |file| walls::more(&common::read(&screens.join(file)), &lettering, More::One);
    assert!(one("walls-three-of-four.png").is_some());
    assert_eq!(one("walls-four-no-more.png"), None);
}

#[test]
fn reads_them_in_the_builder_base() {
    let screens = common::root().join("data/screens/upgrades");
    if !screens.join("builder-walls-12.png").exists() {
        return;
    }
    let font = common::root().join("data/assets/font/Supercell-Magic.ttf");
    let lettering = Lettering::new(std::fs::read(font).unwrap()).unwrap();
    let mut wrong = Vec::new();
    for (count, level, price, resource) in [
        (12, 5, 240_000, Resource::Gold),
        (11, 6, 400_000, Resource::Elixir),
        (7, 7, 600_000, Resource::Elixir),
        (3, 8, 800_000, Resource::Gold),
        (3, 8, 800_000, Resource::Elixir),
    ] {
        let frame = common::read(&screens.join(format!("builder-walls-{count}.png")));
        let read = walls::count(&frame, &lettering, level);
        let button = upgrades::button(&frame, &lettering, resource);
        let costs =
            |count| button.is_some_and(|at| walls::costs(&frame, &lettering, at, count * price));
        if read != Some(count) || !costs(count) || costs(count + 1) {
            wrong.push((count, read, button, costs(count), costs(count + 1)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");

    // It asks for a single one, too.
    for number in [1, 2] {
        let frame = common::read(&screens.join(format!("builder-confirm-wall-{number}.png")));
        let okay = UPGRADE_WALLS.button(&frame, &lettering);
        assert!(okay.is_some(), "window {number}");
    }
}

#[test]
fn more_walls_go_where_an_arrow_is() {
    let screens = common::root().join("data/screens/upgrades");
    if !screens.join("place-wall-close.png").exists() {
        return;
    }
    let read = |file| common::read(&screens.join(file));
    let (yes, no) = upgrades::place(&read("place-wall-close.png")).unwrap();
    let (from, to) = walls::extend(&read("wall-ghosts-close.png"), yes, no).unwrap();
    // To the upper right, because the menu is below.
    assert!(
        (from.0 - 655.0).abs() < 8.0 && (from.1 - 347.0).abs() < 8.0,
        "{from:?}"
    );
    assert!(to.0 > 850.0 && to.1 < 200.0, "{to:?}");
    assert_eq!(walls::extend(&read("list-top.png"), yes, no), None);
}
