//! The list of accounts.

mod common;

use coc_game::Frame;
use coc_vision::pixels::resize;
use coc_vision::screens::accounts;

#[test]
fn finds_accounts_by_their_pictures() {
    let screens = common::root().join("data/screens");
    if !screens.join("accounts").exists() {
        return;
    }
    let read = |file: &str| accounts::read(&common::read(&screens.join(file)));
    let list = read("accounts/list.png");
    assert_eq!(list.len(), 3);
    // The same accounts at another time, and before the third was there.
    let before = [
        read("supercell-id/26-three-accounts.png"),
        read("supercell-id/24-quick-switch.png"),
    ];
    for (i, cards) in before.iter().enumerate() {
        for (j, card) in cards.iter().enumerate() {
            let all: Vec<_> = list
                .iter()
                .map(|c| accounts::differ(&c.picture, &card.picture))
                .collect();
            println!("{i} {j} {all:.3?}");
        }
    }
    assert_eq!(before[0].len(), 3);
    for (i, card) in list.iter().enumerate() {
        assert_eq!(accounts::find(&before[0], &card.picture), Some(i));
        // It isn't mistaken for another one if it's gone.
        let mut others = read("accounts/list.png");
        others.remove(i);
        assert_eq!(accounts::find(&others, &card.picture), None);
    }
    // On a device with another screen.
    let small = common::read(&screens.join("accounts/list.png"));
    for size in [(1920, 1080), (1600, 900), (2560, 1440)] {
        let pixels = resize::shrink(&small, (small.width, small.height), size);
        let there = accounts::read(&Frame::new(size.0, size.1, pixels));
        assert_eq!(there.len(), 3, "{size:?}");
        for (i, card) in there.iter().enumerate() {
            for (j, own) in before[0].iter().enumerate() {
                let similar = accounts::similar(&own.picture, &card.picture);
                assert_eq!(similar, i == j, "{size:?} {i} {j}");
            }
        }
    }
    for other in [
        "accounts/settings.png",
        "bubbles/th3.png",
        "supercell-id/12-login-email.png",
    ] {
        assert!(read(other).is_empty(), "{other}");
    }
}

#[test]
fn finds_the_button_to_switch() {
    let root = common::root();
    let Ok(font) = std::fs::read(root.join("data/assets/font/Supercell-Magic.ttf")) else {
        return;
    };
    let lettering = coc_vision::Lettering::new(font).unwrap();
    let open = |name: &str| common::read(&root.join(format!("data/screens/{name}.png")));
    let (x, y) = accounts::switch(&open("accounts/settings"), &lettering).unwrap();
    assert!(
        (x - 842.0).abs() < 8.0 && (y - 137.0).abs() < 8.0,
        "{x} {y}"
    );
    for other in ["accounts/list", "profile/top", "profile/claims"] {
        assert!(
            accounts::switch(&open(other), &lettering).is_none(),
            "{other}"
        );
    }
}
