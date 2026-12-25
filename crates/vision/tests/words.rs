//! Buttons on every kind of screen we have. Any word too many counts as wrong.

mod common;

use coc_vision::{Lettering, Words};
use serde_json::{Value, json};

const THREADS: usize = 4;

/// How well the weakest word fits, or what's wrong.
fn check(words: &Words, screen: &Value) -> Result<f32, String> {
    let file = screen["file"].as_str().unwrap();
    let mut found = words.find(&common::read(&common::root().join(file)));
    found.retain(|f| f.lit);
    let mut names: Vec<String> = found.iter().map(|f| format!("{:?}", f.word)).collect();
    let list = screen["words"].as_array().unwrap();
    let mut truth: Vec<&str> = list.iter().map(|w| w.as_str().unwrap()).collect();
    names.sort();
    truth.sort_unstable();
    if names != truth {
        return Err(format!("{file}: {found:?}, not {truth:?}"));
    }
    Ok(found.iter().map(|f| f.fit).fold(1.0, f32::min))
}

#[test]
fn finds_the_buttons_and_nothing_else() {
    let Some(mut screens) = common::answers("words_ref.json") else {
        return;
    };
    screens.extend(["crown", "spear"].map(|new| {
        let file = format!("data/screens/home/unlocked-{new}.png");
        json!({ "file": file, "words": ["Unlocked"] })
    }));
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let words = Words::new(&Lettering::new(font.unwrap()).unwrap(), 720);
    // Each screen takes a while, and there are many.
    let words = &words;
    let look = move |screens: &[Value]| -> Vec<Result<f32, String>> {
        screens.iter().map(|screen| check(words, screen)).collect()
    };
    let looked: Vec<_> = std::thread::scope(|scope| {
        let parts = screens.chunks(screens.len().div_ceil(THREADS));
        let parts: Vec<_> = parts.map(|part| scope.spawn(move || look(part))).collect();
        let parts = parts.into_iter();
        parts.flat_map(|part| part.join().unwrap()).collect()
    });
    let weakest = looked.iter().flatten().copied().fold(1.0, f32::min);
    let wrong: Vec<_> = looked.into_iter().filter_map(Result::err).collect();
    println!(
        "{} of {} screens right, weakest word {weakest:.2}",
        screens.len() - wrong.len(),
        screens.len()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}
