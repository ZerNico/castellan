//! Phones with a notch, where the game moves its buttons in. Skipped without `data/`.

mod common;

use coc_game::Frame;
use coc_vision::screens::{battle, shop};
use coc_vision::text::words::inset;
use coc_vision::{Lettering, Loot, Scene, Stored, Words};

fn open(file: &str) -> Option<Frame> {
    let path = common::root().join("data/screens").join(file);
    path.exists().then(|| common::read(&path))
}

/// The picture as the bot sees it, once it knows about the notch.
fn read(file: &str, lettering: &Lettering) -> Option<Frame> {
    let frame = open(file)?;
    let words = Words::new(lettering, frame.height).find(&frame);
    let inset = inset(frame.layout(), &words).expect("no words at the sides");
    Some(frame.with_inset(inset))
}

#[test]
fn reads_a_phone_with_a_notch() {
    let font = common::root().join("data/assets/font/Supercell-Magic.ttf");
    let Ok(font) = std::fs::read(font) else {
        return;
    };
    let lettering = Lettering::new(font).unwrap();
    let read = |file: &str| read(file, &lettering);

    if let Some(home) = read("pixel9/shot1.png") {
        assert!((148..158).contains(&home.inset), "{}", home.inset);
        let stored = Stored {
            gold: 8_450_035,
            elixir: 5_000_035,
            dark_elixir: Some(50_531),
        };
        let scene = Scene::new(&home, &lettering);
        assert_eq!(battle::stored(&scene), Some(stored));
        let (x, y) = shop::gift(&home, &lettering).unwrap();
        assert!(
            (x - 2169.0).abs() < 15.0 && (y - 545.0).abs() < 25.0,
            "{x} {y}"
        );
    }
    if let Some(base) = open("pixel9/scout.png") {
        // There are clouds over the buttons, but the bot comes from home and knows it by then.
        let base = base.with_inset(81);
        let loot = Loot {
            gold: 455_501,
            elixir: 121_449,
            dark_elixir: Some(5718),
        };
        assert_eq!(battle::loot(&Scene::new(&base, &lettering)), Some(loot));
    }
    for none in [
        "bubbles/th13.png",
        "builder/arrived.png",
        "battle/boosts.png",
    ] {
        let frame = read(none);
        assert!(frame.is_none_or(|frame| frame.inset == 0), "{none}");
    }
}
