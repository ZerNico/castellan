//! The loot of every base the prototype scouted.

mod common;

use coc_vision::screens::battle;
use coc_vision::{Lettering, Scene};

#[test]
fn reads_loot_like_the_prototype() {
    let Some(bases) = common::answers("loot_ref.json") else {
        return;
    };
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let numbers = Lettering::new(font.unwrap()).unwrap();
    let (mut wrong, mut time) = (Vec::new(), 0.0);
    for base in &bases {
        let file = base["file"].as_str().unwrap();
        let frame = common::read(&common::root().join(file));
        let start = std::time::Instant::now();
        let loot = battle::loot(&Scene::new(&frame, &numbers));
        let (gold, elixir) = (loot.map(|l| l.gold), loot.map(|l| l.elixir));
        time += start.elapsed().as_secs_f64();
        for (kind, found) in [("gold", gold), ("elixir", elixir)] {
            let truth = base[kind].as_u64().map(|v| v as u32);
            if found != truth {
                wrong.push(format!("{file} {kind}: {found:?}, not {truth:?}"));
            }
        }
    }
    let each = time * 1000.0 / bases.len() as f64;
    println!(
        "{} of {} numbers right, {each:.1} ms a base",
        bases.len() * 2 - wrong.len(),
        bases.len() * 2
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn reads_dark_elixir_a_little_lower() {
    let file = common::root().join("data/screens/play/scout-dark.png");
    if !file.exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let numbers = Lettering::new(font.unwrap()).unwrap();
    let frame = common::read(&file);
    let loot = battle::loot(&Scene::new(&frame, &numbers)).unwrap();
    assert_eq!((loot.gold, loot.elixir), (187_152, 265_238));
    assert_eq!(loot.dark_elixir, Some(8557));
}
