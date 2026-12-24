//! Rewards for achievements and of the season on real screens. Skipped without `data/`.

mod common;

use coc_vision::Lettering;
use coc_vision::screens::rewards::Rewards::{self, Achievements, Journey, Season};

#[test]
fn finds_rewards_to_claim() {
    let screens = common::root().join("data/screens");
    if !screens.join("profile").exists() {
        return;
    }
    let font = common::root().join("data/assets/font/Supercell-Magic.ttf");
    let lettering = Lettering::new(std::fs::read(font).unwrap()).unwrap();
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let news = |file: &str| {
        [Achievements, Season, Journey].map(|one| one.news(&read(file), &lettering).is_some())
    };
    assert_eq!(news("profile/home"), [true, true, false]);
    assert_eq!(news("profile/home-season"), [false, true, false]);
    assert!(!news("home/storages-full")[2]);

    // In steps of 20 pixels.
    let claims = |one: Rewards, file: &str| {
        let all = one.claims(&read(file), &lettering);
        let step = |(x, y): &(f64, f64)| (*x as u32 / 20, *y as u32 / 20);
        all.iter().map(step).collect::<Vec<_>>()
    };
    let rows = |file| {
        claims(Achievements, file)
            .iter()
            .map(|(_, y)| *y)
            .collect::<Vec<_>>()
    };
    assert_eq!(rows("profile/top"), [23, 27, 31]);
    assert_eq!(rows("profile/claims"), [9, 13, 17, 21]);
    assert!(rows("profile/none").is_empty() && rows("profile/home").is_empty());
    assert_eq!(claims(Season, "profile/season-one"), [(31, 31)]);
    assert_eq!(claims(Season, "profile/season-two"), [(38, 31)]);
    for none in ["season-start", "challenges", "home-season", "claims"] {
        assert!(
            claims(Season, &format!("profile/{none}")).is_empty(),
            "{none}"
        );
    }

    let near = |one: Rewards, file: &str, x: f64, y: f64| {
        let (a, b) = one.tab(&read(file), &lettering).unwrap();
        assert!((a - x).abs() < 8.0 && (b - y).abs() < 8.0, "{file} {a} {b}");
    };
    near(Achievements, "profile/top", 217.0, 61.0);
    near(Season, "profile/challenges", 581.0, 48.0);
    assert!(
        Achievements
            .tab(&read("profile/home"), &lettering)
            .is_none()
    );
    assert!(Season.tab(&read("profile/top"), &lettering).is_none());

    near(Journey, "home/heroes", 822.0, 104.0);

    let (x, y) = Journey
        .news(&read("home/hero-challenge"), &lettering)
        .unwrap();
    assert!(
        (x - 1078.0).abs() < 8.0 && (y - 514.0).abs() < 8.0,
        "{x} {y}"
    );
    let journey = [(25, 12), (56, 12), (13, 14), (44, 14)];
    assert_eq!(claims(Journey, "home/journey"), journey);
    // A skin's is higher.
    assert_eq!(claims(Journey, "home/journey-skin"), [(51, 10)]);
    for none in [
        "home/heroes",
        "home/storage-full",
        "introductions/claim-rewards",
    ] {
        assert!(claims(Journey, none).is_empty(), "{none}");
    }
}
