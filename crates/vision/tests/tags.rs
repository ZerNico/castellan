//! Finds heroes by the level and bar above them. Skipped without `data/`.

mod common;

use coc_game::Frame;
use coc_vision::screens::cards::{self, Kind};
use coc_vision::text::tags::Tag;
use coc_vision::{Lettering, gray};

fn screen(name: &str) -> Option<Frame> {
    let path = common::root().join("data").join(name);
    path.exists().then(|| common::read(&path))
}

fn font(name: &str) -> Lettering {
    let file = common::root().join("data/assets/font").join(name);
    Lettering::new(std::fs::read(file).unwrap()).unwrap()
}

#[test]
fn heroes_have_their_level_above_them() {
    let Some(frame) = screen("units/real/1798034745-0300.png") else {
        return;
    };
    let signs = font("CCBackBeat-Light.ttf");
    let gray = gray(&frame);
    let whole = ((100.0, 60.0), (1180.0, 560.0));
    let found = |level| signs.tags(&gray, level, whole.0, whole.1);
    // The Barbarian King and the Archer Queen.
    for (level, x, y) in [(71, 471.0, 331.0), (70, 599.0, 157.0)] {
        // Similar levels fit each other's tags a little, so there can be more.
        let near = |tag: &Tag| (tag.x - x).hypot(tag.y - y) < 4.0;
        assert!(found(level).iter().any(near), "no {level}");
    }
    assert!(found(45).is_empty());
}

#[test]
fn reads_levels_on_cards() {
    let Some(frame) = screen("units/real/1798034745-before.png") else {
        return;
    };
    let (lettering, signs) = (font("Supercell-Magic.ttf"), font("CCBackBeat-Light.ttf"));
    let gray = gray(&frame);
    let cards = cards::read(&frame, &lettering);
    let levels = cards
        .iter()
        .map(|card| cards::level(&gray, &signs, card.left));
    let levels: Vec<_> = levels.map(Option::unwrap_or_default).collect();
    assert_eq!(levels, [9, 7, 4, 71, 70, 6, 7]);
    assert_eq!(cards.iter().filter(|c| c.kind == Kind::Hero).count(), 2);
}
