//! Ranked battles in the battle menu.

mod common;

use coc_vision::Lettering;
use coc_vision::screens::ranked::{Ranked, state};
use coc_vision::screens::windows::JOIN_TOURNAMENT;

#[test]
fn knows_when_to_sign_up() {
    let screens = common::root().join("data/screens/capital");
    if !screens.join("rk21.png").exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let font = Lettering::new(font.unwrap()).unwrap();
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let open = state(&read("ranked-join"), &font);
    let Some(Ranked::Open((x, y))) = open else {
        panic!("{open:?}")
    };
    assert!(
        (x - 556.0).abs() < 8.0 && (y - 531.0).abs() < 12.0,
        "{x} {y}"
    );
    assert_eq!(state(&read("rk21"), &font), Some(Ranked::Joined));
    // Locked, gray while it's explained, behind the window, and at home.
    for other in ["battle-menu", "rk7", "rk19", "home"] {
        assert_eq!(state(&read(other), &font), None, "{other}");
    }
    let button = JOIN_TOURNAMENT.button(&read("rk19"), &font);
    assert!(button.is_some_and(|(x, y)| (x - 874.0).abs() < 8.0 && (y - 580.0).abs() < 14.0));
}
