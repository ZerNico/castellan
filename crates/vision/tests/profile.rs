//! The profile's badge and rewards on real screens. Skipped without `data/`.

mod common;

use coc_vision::{Lettering, profile};

#[test]
fn finds_rewards_to_claim() {
    let screens = common::root().join("data/screens");
    if !screens.join("profile").exists() {
        return;
    }
    let font = common::root().join("data/assets/font/Supercell-Magic.ttf");
    let lettering = Lettering::new(std::fs::read(font).unwrap()).unwrap();
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    assert!(profile::has_news(&read("profile/home")));
    assert!(!profile::has_news(&read("menus/helpers")));
    let claims = |file: &str| {
        let all = profile::claims(&read(file), &lettering);
        all.iter().map(|(_, y)| *y as u32 / 20).collect::<Vec<_>>()
    };
    assert_eq!(claims("profile/top"), [23, 27, 31]);
    assert_eq!(claims("profile/claims"), [9, 13, 17, 21]);
    assert!(claims("profile/none").is_empty() && claims("profile/home").is_empty());
    let (x, y) = profile::tab(&read("profile/top"), &lettering).unwrap();
    assert!((x - 217.0).abs() < 8.0 && (y - 61.0).abs() < 8.0, "{x} {y}");
    assert!(profile::tab(&read("profile/home"), &lettering).is_none());
}
