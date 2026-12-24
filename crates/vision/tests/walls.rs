//! Several walls that are selected, on real screens: how many they are, and what the button
//! says they cost. Skipped without `data/`.

mod common;

use coc_vision::{Lettering, Resource, upgrades, walls};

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
}
