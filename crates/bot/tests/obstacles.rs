//! Finds obstacles in villages, and only removes ordinary ones. Skipped without
//! `data/`.

use std::path::Path;

use coc_bot::known;
use coc_game::Frame;
use coc_vision::{Lettering, obstacles};

fn read(path: &Path) -> Frame {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    let pixels = data.chunks_exact(info.color_type.samples());
    let pixels = pixels.flat_map(|p| [p[0], p[1], p[2]]).collect();
    Frame::new(info.width as usize, info.height as usize, pixels)
}

#[test]
fn finds_things_and_removes_ordinary_ones() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens");
    if !screens.join("obstacles").exists() {
        eprintln!("skipped: no {}", screens.display());
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let ordinary = known::obstacles(&data.join("assets")).unwrap();
    println!("{ordinary:?}");
    let open = |file: &str| read(&screens.join(format!("{file}.png")));
    let village = open("obstacles/th3-winter");
    let start = std::time::Instant::now();
    let things = obstacles::things(&village);
    println!("{} in {:?}: {things:.0?}", things.len(), start.elapsed());
    // Looked at by eye: trees, stones, trunks and mushrooms all around.
    let real = [
        (482, 112),
        (407, 165),
        (417, 212),
        (472, 174),
        (550, 95),
        (633, 52),
        (862, 135),
        (795, 93),
        (297, 298),
        (297, 360),
        (363, 220),
        (363, 383),
        (374, 298),
        (448, 445),
        (460, 498),
        (524, 525),
        (558, 562),
        (645, 543),
        (731, 543),
        (797, 510),
        (830, 477),
        (895, 440),
        (959, 373),
        (981, 243),
        (1059, 311),
        (1024, 377),
        (809, 290),
    ];
    let near = |(x, y): (i32, i32)| {
        let apart = |t: &(f64, f64)| (t.0 - f64::from(x)).hypot(t.1 - f64::from(y)) < 22.0;
        things.iter().any(apart)
    };
    let found = real.iter().filter(|place| near(**place)).count();
    println!("{found} of {}", real.len());
    assert!(found * 10 >= real.len() * 8);
    // Hardly any outside of the map, where a tap does nothing.
    let outside =
        |(x, y): &&(f64, f64)| ((x - 645.0) / 510.0).abs() + ((y - 315.0) / 350.0).abs() > 1.0;
    let outside = things.iter().filter(outside).count();
    assert!(outside * 10 <= things.len(), "{outside}");

    let removal = |file: &str| obstacles::removal(&open(file), &lettering, &ordinary);
    for (file, name) in [
        ("tree", "Tree"),
        ("stone", "Stone"),
        ("mushrooms", "Mushroom"),
    ] {
        let (found, (x, y)) = removal(&format!("obstacles/{file}-selected")).expect(file);
        assert_eq!(found, name);
        assert!((x - 640.0).abs() < 5.0 && (y - 562.0).abs() < 8.0);
    }
    // One of a kind, and nothing selected.
    for other in [
        "obstacles/xmas-selected",
        "obstacles/th3-winter",
        "upgrades/wall-selected",
    ] {
        assert_eq!(removal(other), None, "{other}");
    }
    assert!(
        !ordinary
            .iter()
            .any(|one| one.price == 25_000 || one.name.contains("Clashmas"))
    );
    let builders = |file: &str| obstacles::builders(&open(file), &lettering);
    assert_eq!(builders("obstacles/th3-winter"), Some(2));
    assert_eq!(builders("bubbles/th13"), Some(1));
}
