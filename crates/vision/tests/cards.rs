//! Troop cards before and during attacks.

mod common;

use coc_vision::Lettering;
use coc_vision::screens::cards;

#[test]
fn reads_the_troops_left() {
    let Some(frames) = common::answers("cards_ref.json") else {
        return;
    };
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let lettering = Lettering::new(font.unwrap()).unwrap();
    let (mut wrong, mut all) = (Vec::new(), 0);
    for answer in &frames {
        let file = answer["file"].as_str().unwrap();
        let found = cards::read(&common::read(&common::root().join(file)), &lettering);
        let truth: Vec<(usize, Option<u32>)> =
            serde_json::from_value(answer["cards"].clone()).unwrap();
        all += truth.len();
        let same = |(card, truth): (&cards::Card, &(usize, Option<u32>))| {
            card.left.abs_diff(truth.0) <= 3
                && card.count == truth.1
                && card.kind == cards::Kind::Troop
        };
        if found.len() != truth.len() || !found.iter().zip(&truth).all(same) {
            wrong.push(format!("{file}: {found:?}, not {truth:?}"));
        }
    }
    println!(
        "{} of {} frames right, {all} cards",
        frames.len() - wrong.len(),
        frames.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A Town Hall 13 army with one of nearly everything, dragged along.
#[test]
fn reads_a_bar_longer_than_the_screen() {
    use cards::Kind::{Hero, Siege, Spell, Troop};
    let root = common::root().join("data/screens/bar");
    if !root.exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let lettering = Lettering::new(font.unwrap()).unwrap();
    let frames: Vec<_> = (0..5)
        .map(|i| common::read(&root.join(format!("bar-{i}.png"))))
        .collect();
    let pushed: Vec<_> = (1..5)
        .map(|i| cards::pushed(&frames[i - 1], &frames[i]))
        .collect();
    assert_eq!(pushed, [Some(523), Some(520), Some(532), Some(111)]);

    let end = [(Siege, None), (Hero, None)];
    let spells = [1, 3, 1, 1, 1, 1, 1, 1].map(|n| (Spell, Some(n)));
    let whole = |frame: &coc_game::Frame| {
        let cards = cards::read(frame, &lettering);
        let whole = |c: &cards::Card| c.left > 60 && c.left + 86 < frame.width;
        let cards = cards.into_iter().filter(whole);
        cards.map(|c| (c.kind, c.count)).collect::<Vec<_>>()
    };
    let last = [&[(Troop, Some(1)); 2][..], &end, &spells].concat();
    assert_eq!(whole(&frames[4]), last);
    for i in 1..=4 {
        let selected = common::read(&root.join(format!("selected-{i}.png")));
        assert_eq!(whole(&selected), last, "selected {i}");
        let cards = cards::read(&selected, &lettering);
        let chosen = cards.iter().filter(|c| cards::selected(&selected, c.left));
        let chosen: Vec<_> = chosen.map(|c| (c.kind, c.count)).collect();
        assert_eq!(chosen, [last[i + 1]], "selected {i}");
    }
}

/// An empty siege machine has a button that hides part of its frame.
#[test]
fn a_card_with_a_button_is_selected_too() {
    let file = common::root().join("data/screens/bar/siege-empty.png");
    if !file.exists() {
        return;
    }
    let frame = common::read(&file);
    let selected: Vec<usize> = [302, 406, 502, 599, 696, 804]
        .into_iter()
        .filter(|left| cards::selected(&frame, *left))
        .collect();
    assert_eq!(selected, [302]);
}
