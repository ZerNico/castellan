//! Super troops on real screens. Skipped without `data/`.

mod common;

use coc_vision::Lettering;
use coc_vision::screens::supers;

#[test]
fn finds_the_way_to_a_super_troop() {
    let screens = common::root().join("data/screens/super");
    if !screens.exists() {
        return;
    }
    let font = |file: &str| {
        let font = common::root().join("data/assets/font").join(file);
        Lettering::new(std::fs::read(font).unwrap()).unwrap()
    };
    let (font, signs) = (font("Supercell-Magic.ttf"), font("CCBackBeat-Light.ttf"));
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let near = |found: Option<(f64, f64)>, x: f64, y: f64| {
        let (a, b) = found.expect("not found");
        assert!((a - x).abs() < 25.0 && (b - y).abs() < 25.0, "{a} {b}");
    };
    near(supers::sign(&read("home"), &signs), 271.0, 176.0);
    near(supers::sign(&read("home-moved"), &signs), 271.0, 43.0);
    for other in ["../home/shop-free", "../home/shop-nothing", "list-top"] {
        assert_eq!(supers::sign(&read(other), &signs), None, "{other}");
    }

    let active = |file: &str| supers::active(&read(file), &font);
    assert_eq!(active("list-top"), Some(0));
    assert_eq!(active("one-tapped"), Some(1));
    assert_eq!(active("list-3"), Some(0));
    assert_eq!((active("home"), active("page")), (None, None));
    assert_eq!(supers::sign(&read("home-one"), &signs), None);

    let card = |file: &str, name: &str| supers::card(&read(file), &font, name);
    near(card("list-top", "Super Barbarian"), 277.0, 420.0);
    near(card("list-top", "Super Wall Breaker"), 994.0, 412.0);
    near(card("list-2", "Super Yeti"), 995.0, 485.0);
    assert_eq!(card("list-top", "Super Yeti"), None);
    assert_eq!(card("home", "Super Barbarian"), None);

    let all = ["Super Barbarian", "Super Archer", "Sneaky Goblin"].map(String::from);
    let activate =
        |file: &str, name: &str, price| supers::activate(&read(file), &font, &all, name, price);
    // Never the one for a potion, which is on the left.
    near(activate("page", "Super Barbarian", 25_000), 878.0, 640.0);
    assert_eq!(activate("page", "Super Barbarian", 28_000), None);
    assert_eq!(activate("page", "Super Archer", 25_000), None);
    assert_eq!(activate("list-top", "Super Barbarian", 25_000), None);
    assert_eq!(activate("confirm", "Super Barbarian", 25_000), None);

    near(
        supers::confirm(&read("confirm"), &font, 25_000),
        594.0,
        543.0,
    );
    assert_eq!(supers::confirm(&read("confirm"), &font, 28_000), None);
    assert_eq!(supers::confirm(&read("confirm"), &font, 2500), None);
    assert_eq!(supers::confirm(&read("page"), &font, 25_000), None);
}
