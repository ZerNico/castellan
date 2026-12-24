//! The list of accounts.

mod common;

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
    for other in [
        "accounts/settings.png",
        "bubbles/th3.png",
        "supercell-id/12-login-email.png",
    ] {
        assert!(read(other).is_empty(), "{other}");
    }
}
