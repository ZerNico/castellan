//! What's free in the shop, on real screens. Skipped without `data/`.

mod common;

use coc_vision::screens::shop;
use coc_vision::screens::upgrades::Offer;
use coc_vision::{Lettering, Resource};

#[test]
fn only_what_says_free_is_free() {
    let screens = common::root().join("data/screens");
    if !screens.join("home").exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let font = Lettering::new(font.unwrap()).unwrap();
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let near = |found: Option<(f64, f64)>, x: f64, y: f64| {
        let (a, b) = found.expect("nothing is free");
        assert!((a - x).abs() < 8.0 && (b - y).abs() < 8.0, "{a} {b}");
    };
    near(shop::gift(&read("home/shop-free"), &font), 1212.0, 362.0);
    // Two are, and it's the one that's easier to read.
    near(shop::free(&read("play/shop-offers"), &font), 1152.0, 487.0);
    near(shop::free(&read("play/shop-gift"), &font), 835.0, 487.0);
    // There are offers for money beside it.
    near(
        shop::free(&read("home/shop-gift-later"), &font),
        1016.0,
        480.0,
    );
    for file in ["home/shop-nothing", "upgrades/list-top", "play/s1"] {
        assert_eq!(shop::gift(&read(file), &font), None, "{file}");
    }
    // Walls in the list of upgrades can be free, too.
    for file in ["home/shop-free", "home/shop-nothing", "upgrades/free-walls"] {
        assert_eq!(shop::free(&read(file), &font), None, "{file}");
    }
}

#[test]
fn finds_the_card_of_a_new_building() {
    let screens = common::root().join("data/screens/play");
    if !screens.join("shop-building.png").exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let font = Lettering::new(font.unwrap()).unwrap();
    let find = |file: &str, name: &str, price| {
        let offer = Offer {
            name: name.into(),
            price,
            resource: Resource::Gold,
            spare: false,
            new: true,
            affordable: true,
            at: (0.0, 0.0),
        };
        let frame = common::read(&screens.join(format!("{file}.png")));
        shop::building(&frame, &font, &offer)
    };
    let (x, y) = find("shop-building", "Air Defense", 22_000).expect("no card");
    assert!((970.0..1250.0).contains(&x) && (300.0..560.0).contains(&y));
    assert_eq!(find("shop-building", "Air Defense", 28_000), None);
    assert_eq!(find("shop-building", "Mortar", 22_000), None);
    assert_eq!(find("shop-offers", "Air Defense", 22_000), None);
}
