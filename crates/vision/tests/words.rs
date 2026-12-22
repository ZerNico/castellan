//! Buttons on every kind of screen we have. Any word too many counts as wrong.

mod common;

use coc_vision::{Lettering, Words};

#[test]
fn finds_the_buttons_and_nothing_else() {
    let Some(screens) = common::answers("words_ref.json") else {
        return;
    };
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let words = Words::new(&Lettering::new(font.unwrap()).unwrap(), 720);
    let (mut wrong, mut weakest) = (Vec::new(), 1.0_f32);
    for screen in &screens {
        let file = screen["file"].as_str().unwrap();
        let mut found = words.find(&common::read(&common::root().join(file)));
        found.retain(|f| f.lit);
        let mut names: Vec<String> = found.iter().map(|f| format!("{:?}", f.word)).collect();
        let list = screen["words"].as_array().unwrap();
        let mut truth: Vec<&str> = list.iter().map(|w| w.as_str().unwrap()).collect();
        names.sort();
        truth.sort_unstable();
        if names == truth {
            weakest = found.iter().map(|f| f.fit).fold(weakest, f32::min);
        } else {
            wrong.push(format!("{file}: {found:?}, not {truth:?}"));
        }
    }
    println!(
        "{} of {} screens right, weakest word {weakest:.2}",
        screens.len() - wrong.len(),
        screens.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}
