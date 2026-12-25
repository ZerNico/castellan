//! Ranked battles in the battle menu.

mod common;

use coc_vision::screens::ranked::{Ranked, state};
use coc_vision::screens::windows::{CONFIRM_ATTACK, JOIN_TOURNAMENT};
use coc_vision::{Lettering, Word, Words};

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
    // While it runs, and the usual battles beside it.
    let words = Words::new(&font, 720);
    for file in ["ranked-running", "ranked-one"] {
        let frame = read(file);
        let Some(Ranked::Ready((x, y))) = state(&frame, &font) else {
            panic!("{file}")
        };
        assert!(
            (x - 556.0).abs() < 8.0 && (y - 521.0).abs() < 12.0,
            "{x} {y}"
        );
        let usual = words.find(&frame).into_iter();
        let usual = usual
            .filter(|seen| seen.word == Word::FindMatch)
            .map(|seen| seen.at.0);
        assert!(
            usual.clone().count() == 1 && usual.clone().all(|x| x < 300),
            "{file}"
        );
    }
    let button = CONFIRM_ATTACK.button(&read("ranked-confirm"), &font);
    assert!(button.is_some_and(|(x, y)| (x - 764.0).abs() < 8.0 && (y - 477.0).abs() < 14.0));
    assert!(CONFIRM_ATTACK.button(&read("ranked-army"), &font).is_none());
    // Locked, gray while it's explained, behind the window, and at home.
    for other in ["battle-menu", "rk7", "rk19", "home"] {
        assert_eq!(state(&read(other), &font), None, "{other}");
    }
    let button = JOIN_TOURNAMENT.button(&read("rk19"), &font);
    assert!(button.is_some_and(|(x, y)| (x - 874.0).abs() < 8.0 && (y - 580.0).abs() < 14.0));
}
