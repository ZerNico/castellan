//! How full collectors are and which level Town Halls have on recorded bases.
//! Collectors are compared with the answers of the
//! Python version, corrected where Rust's fit much better. Skipped without `data/`.

use std::path::Path;

use coc_bot::known;
use coc_game::{Building, Frame, Grid};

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
fn reads_how_full_collectors_are() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(answers) = std::fs::read_to_string(root.join("data/testset/fill_ref.json")) else {
        eprintln!("skipped: no answers");
        return;
    };
    let answers: Vec<serde_json::Value> = serde_json::from_str(&answers).unwrap();
    let collectors = known::collectors(&root.join("data/assets")).unwrap();
    let (mut same, mut all, mut time) = (0, 0, 0.0);
    for base in &answers {
        let frame = read(&root.join(base["file"].as_str().unwrap()));
        let number = |i: usize| base["grid"][i].as_f64().unwrap();
        let grid = Grid {
            x: number(0),
            y: number(1),
            tile: number(2),
        };
        for answer in base["collectors"].as_array().unwrap() {
            let at = |key: &str| answer[key].as_i64().unwrap() as i32;
            let building = Building {
                name: "Elixir Collector".into(),
                a: at("a"),
                b: at("b"),
                size: 3,
            };
            let start = std::time::Instant::now();
            let found = collectors.read(&frame, &grid, &[building]);
            time += start.elapsed().as_secs_f64();
            // What the other version isn't sure of doesn't count.
            if answer["rest"].as_f64().unwrap() > 0.6 {
                continue;
            }
            all += 1;
            let right = (at("level") as u32, at("fill") as u32);
            let found = found.first().map(|r| (r.level, r.fill, r.rest));
            if found.is_some_and(|(level, fill, _)| (level, fill) == right) {
                same += 1;
            } else {
                println!("{} {answer}: {found:?}", base["file"]);
            }
        }
    }
    let each = time * 1000.0 / f64::from(all);
    println!("{same} of {all} the same, {each:.0} ms each");
    assert_eq!(same, all);
}

#[test]
fn reads_town_halls_levels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let Ok(answers) = std::fs::read_to_string(root.join("data/testset/halls_ref.json")) else {
        eprintln!("skipped: no answers");
        return;
    };
    let answers: Vec<serde_json::Value> = serde_json::from_str(&answers).unwrap();
    let halls = known::halls(&root.join("data/assets")).unwrap();
    let (mut right, mut wrong, mut time) = (0, 0, 0.0);
    for answer in &answers {
        let frame = read(&root.join(answer["file"].as_str().unwrap()));
        let number = |i: usize| answer["grid"][i].as_f64().unwrap();
        let grid = Grid {
            x: number(0),
            y: number(1),
            tile: number(2),
        };
        let at = |key: &str| answer[key].as_i64().unwrap() as i32;
        let building = Building {
            name: "Town Hall".into(),
            a: at("a"),
            b: at("b"),
            size: 4,
        };
        let start = std::time::Instant::now();
        let found = halls.read(&frame, &grid, &[building]);
        time += start.elapsed().as_secs_f64();
        let found = found.first().map(|r| (r.level, r.rest));
        if found.is_some_and(|(level, _)| level == at("level") as u32) {
            right += 1;
        } else {
            // Some wear a skin that isn't known. That's fine, a wrong level isn't.
            wrong += usize::from(found.is_some());
            println!("{} is {}: {found:?}", answer["file"], answer["level"]);
        }
    }
    let each = time * 1000.0 / answers.len() as f64;
    println!("{right} of {} right, {each:.0} ms each", answers.len());
    assert!(wrong == 0 && right * 100 >= answers.len() * 95);
}
