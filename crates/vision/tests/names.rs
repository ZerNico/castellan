//! Whose village is open.

mod common;

use coc_vision::screens::name::{self, Match};

/// Pictures of the same village, on different days.
const VILLAGES: [&[&str]; 3] = [
    &[
        "hud_home_16x9.png",
        "bubbles/th3.png",
        "home/shop-free.png",
        "home/storages-full.png",
    ],
    &[
        "home/loot-cart.png",
        "bubbles/th13.png",
        "home/clan-games-done.png",
        "home/hero-challenge.png",
    ],
    &["hud_redroid_16x9.png"],
];

#[test]
fn tells_villages_apart() {
    let screens = common::root().join("data/screens");
    if !screens.join("home").exists() {
        return;
    }
    let names = VILLAGES.iter().enumerate().flat_map(|(village, files)| {
        let read = |file| name::read(&common::read(&screens.join(file))).unwrap();
        files.iter().map(move |file| (village, file, read(file)))
    });
    let names: Vec<_> = names.collect();
    for (village, file, name) in &names {
        for (other, against, seen) in &names {
            let wanted = if village == other {
                Match::Same
            } else {
                Match::Other
            };
            assert_eq!(name::compare(name, seen), wanted, "{file} {against}");
        }
    }
}
