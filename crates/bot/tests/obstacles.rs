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
    // Trees, stones, trunks and mushrooms all around, looked at by eye. Then the map's middle
    // and half its size.
    let winter = [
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
    // Here more things stand outside of the map.
    let grown = [
        (700, 135),
        (708, 212),
        (833, 208),
        (408, 283),
        (512, 285),
        (293, 366),
        (366, 362),
        (243, 378),
        (293, 423),
        (356, 445),
        (367, 481),
        (946, 312),
        (1018, 377),
        (977, 386),
        (1060, 383),
        (926, 436),
        (988, 439),
    ];
    let villages = [
        ("obstacles/th3-winter", &winter[..], (645.0, 315.0)),
        ("obstacles/winter-th5", &grown[..], (640.0, 370.0)),
    ];
    for (file, real, middle) in villages {
        let things = obstacles::things(&open(file));
        println!("{file}: {} {things:.0?}", things.len());
        let near = |(x, y): (i32, i32)| {
            let apart = |t: &(f64, f64)| (t.0 - f64::from(x)).hypot(t.1 - f64::from(y)) < 22.0;
            things.iter().any(apart)
        };
        let found = real.iter().filter(|place| near(**place)).count();
        println!("{found} of {}", real.len());
        assert!(found * 10 >= real.len() * 8, "{file}");
        // Hardly any outside of the map, where a tap does nothing.
        let outside = |(x, y): &&(f64, f64)| {
            ((x - middle.0) / 510.0).abs() + ((y - middle.1) / 350.0).abs() > 1.0
        };
        let outside = things.iter().filter(outside).count();
        assert!(outside * 10 <= things.len(), "{file}: {outside}");
    }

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
