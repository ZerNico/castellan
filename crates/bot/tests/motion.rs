//! Finds units and standing buildings in a recorded battle with nine Electro
//! Dragons and some Balloons. Skipped without `data/`.

use std::path::Path;

use coc_bot::known::{Folders, Known};
use coc_game::Frame;
use coc_vision::{base, motion::Before};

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
fn finds_units_and_what_still_stands() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let folder = data.join("screens/motion");
    if !folder.exists() {
        eprintln!("skipped: no {}", folder.display());
        return;
    }
    let open = |name: &str| read(&folder.join(format!("{name}.png")));
    let calm: Vec<Frame> = (0..6).map(|i| open(&format!("calm-{i}"))).collect();
    let mut known = Known::load(&Folders::within(&data), 720).unwrap();
    let found = known.detector.find(&calm[0], 0.5, 0.6).unwrap();
    let base = base::read(&calm[0], &found, &known.kinds).unwrap();
    let before = Before::new(calm, &base.hud).unwrap();
    let mut left = usize::MAX;
    // Seconds, and where the groups are, looked at by eye.
    for (time, groups) in [
        (28, vec![(295, 235), (640, 500), (765, 455)]),
        (38, vec![(335, 330), (540, 400), (615, 540), (755, 530)]),
        (52, vec![(410, 475), (530, 525)]),
    ] {
        let frames = [0, 1, 2].map(|i| open(&format!("battle-{time}-{i}")));
        let start = std::time::Instant::now();
        let motion = before
            .motion([&frames[0], &frames[1], &frames[2]], &base.grid, &[])
            .unwrap();
        let seen = motion.groups(4.0 * base.grid.tile, 4);
        println!("{time} s: {seen:.0?} in {:?}", start.elapsed());
        let near = |(x, y): (f64, f64)| {
            let apart = |(gx, gy): &(i32, i32)| {
                (x - f64::from(*gx)).hypot(y - f64::from(*gy)) < 3.5 * base.grid.tile
            };
            groups.iter().any(apart)
        };
        assert!(near(seen[0]), "{time}: {seen:?}");
        let stand = base.buildings.iter();
        let stand = stand
            .filter(|b| before.stands(&frames[1], &base.grid, b))
            .count();
        println!("{stand} of {} stand", base.buildings.len());
        assert!(stand < left);
        left = stand;
    }
}
