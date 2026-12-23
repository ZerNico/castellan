//! Follows units through a recorded battle and prints what's seen:
//!
//!     track FOLDER CALM START X,Y...
//!
//! The folder has a picture every quarter of a second, `0001.png` and so on.
//! The first CALM ones are before the battle, START is when the last unit had
//! landed, and the places are where, in pixels.

use std::path::Path;
use std::time::Duration;

use coc_bot::{
    config::Goal,
    known::{Folders, Known},
    support,
    track::Track,
};
use coc_game::Frame;
use coc_vision::{base, motion::Before};

fn read(path: &Path) -> Option<Frame> {
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let mut reader = png::Decoder::new(file).read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    let pixels = data.chunks_exact(info.color_type.samples());
    let pixels = pixels.flat_map(|p| [p[0], p[1], p[2]]).collect();
    Some(Frame::new(
        info.width as usize,
        info.height as usize,
        pixels,
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (calm, start): (usize, usize) = (args[1].parse()?, args[2].parse()?);
    let open = |i: usize| read(&Path::new(&args[0]).join(format!("{i:04}.png")));
    let frames: Vec<Frame> = (1..=calm).filter_map(open).collect();
    let mut known = Known::load(&Folders::within(Path::new("data")), 720)?;
    let found = known.detector.find(&frames[0], 0.5, 0.6)?;
    let base = base::read(&frames[0], &found, &known.kinds).ok_or("no base")?;
    let landed = args[3..].iter().filter_map(|place| {
        let (x, y) = place.split_once(',')?;
        Some(base.grid.tile(x.parse().ok()?, y.parse().ok()?))
    });
    let before = Before::new(frames, &base.hud).ok_or("no calm")?;
    let mut track = Track::new(before, landed);
    let mut at = start;
    while let (Some(a), Some(b), Some(c)) = (open(at), open(at + 1), open(at + 2)) {
        let now = Duration::from_millis((at - start) as u64 * 250);
        let scene = track.look(&[a, b, c], &base, now);
        let pixels = |place: (f64, f64)| base.grid.screen(place.0, place.1);
        let spell = |name| {
            support::place(name, Goal::Loot, &scene.groups, &scene.standing, &[]).map(pixels)
        };
        let groups: Vec<_> = scene.groups.iter().map(|g| pixels(*g)).collect();
        let (rage, freeze) = (spell("Rage"), spell("Freeze"));
        println!(
            "{}",
            serde_json::json!({
                "frame": at + 1, "tile": base.grid.tile, "groups": groups,
                "standing": scene.standing.len(), "rage": rage, "freeze": freeze,
            })
        );
        at += 4;
    }
    Ok(())
}
