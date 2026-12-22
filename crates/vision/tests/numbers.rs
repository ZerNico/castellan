//! The loot of every base the prototype scouted.

mod common;

use coc_vision::{Field, Lettering, gray};

#[test]
fn reads_loot_like_the_prototype() {
    let Some(bases) = common::answers("loot_ref.json") else {
        return;
    };
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let numbers = Lettering::new(font.unwrap()).unwrap();
    let field = |x, top| Field {
        x,
        baseline: top + 0.81 * 14.0,
        size: 14.0,
        from_right: false,
    };
    let (mut wrong, mut time) = (Vec::new(), 0.0);
    for base in &bases {
        let file = base["file"].as_str().unwrap();
        let frame = common::read(&common::root().join(file));
        let start = std::time::Instant::now();
        let gray = gray(&frame);
        let gold = numbers.number(&gray, field(60.4, 81.5));
        let elixir = numbers.number(&gray, field(59.4, 117.5));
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
