//! Troop cards before and during attacks.

mod common;

use coc_vision::{Lettering, cards};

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
            card.left.abs_diff(truth.0) <= 3 && card.count == truth.1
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
