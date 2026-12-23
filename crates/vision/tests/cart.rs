//! The loot cart on real villages. Skipped without `data/`.

mod common;

use coc_vision::Lettering;
use coc_vision::cart::cart;

#[test]
fn finds_the_loot_cart() {
    let screens = common::root().join("data/screens");
    if !screens.join("home").exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/CCBackBeat-Light.ttf"));
    let signs = Lettering::new(font.unwrap()).unwrap();
    let find = |file: &str| cart(&common::read(&screens.join(format!("{file}.png"))), &signs);
    for file in ["home/loot-cart", "builder/home-th13", "bubbles/th13"] {
        let (x, y) = find(file).unwrap_or_else(|| panic!("{file}"));
        assert!(
            (x - 160.0).abs() < 8.0 && (y - 252.0).abs() < 8.0,
            "{file}: {x} {y}"
        );
    }
    for file in [
        "bubbles/th3",
        "obstacles/th3-winter",
        "builder/village",
        "play/scout-dark",
    ] {
        assert_eq!(find(file), None, "{file}");
    }
}
