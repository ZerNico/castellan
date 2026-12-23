//! Follows every unit through a recorded attack and prints where they are, twice a
//! second, as JSON for `training/`:
//!
//!     follow MODEL CORES ASSETS RECORDING
//!
//! The recording is a folder with `events.jsonl`, `pictures.txt` and `battle.h264`,
//! which needs `ffmpeg`.

use std::error::Error;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use coc_bot::follow::Follow;
use coc_bot::known;
use coc_game::{Frame, Grid};
use coc_vision::Fighters;
use coc_vision::fighters::Finds;
use serde_json::{Value, json};

const EVERY: f64 = 500.0;
/// Taps of one group follow each other after about this long.
const TAPS: f64 = 200.0;

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fighters = Fighters::open(args[0].as_ref(), args[1].parse()?)?;
    let folder = Path::new(&args[3]);
    let events = std::fs::read_to_string(folder.join("events.jsonl"))?;
    let events: Vec<Value> = events
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    let base = &events[0]["is"];
    let number = |v: &Value| v.as_f64().unwrap_or_default();
    let grid = Grid {
        x: number(&base["grid"][0]),
        y: number(&base["grid"][1]),
        tile: number(&base["grid"][2]),
    };
    let (w, h) = (number(&base["screen"][0]), number(&base["screen"][1]));
    let (w, h) = (w as usize, h as usize);
    let mut placed = Vec::new();
    for event in events.iter().filter(|e| e["what"] == "place") {
        let on = event["is"]["on"].as_array().ok_or("no places")?;
        for (i, at) in on.iter().enumerate() {
            let when = number(&event["at"]) - TAPS * (on.len() - 1 - i) as f64;
            let name = event["is"]["unit"].as_str().ok_or("no unit")?;
            placed.push((when, name, (number(&at[0]), number(&at[1]))));
        }
    }
    let first = events.iter().find(|e| e["what"] == "place");
    let first = first.ok_or("nothing was placed")?;
    let taps = first["is"]["on"].as_array().map_or(0, Vec::len);
    let first = number(&first["at"]) - 250.0 * taps as f64;
    let times = std::fs::read_to_string(folder.join("pictures.txt"))?;
    let times: Vec<f64> = times
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    let calm = times.iter().rposition(|t| *t < first - 700.0).unwrap_or(0);

    let mut video = Command::new("ffmpeg")
        .args(["-v", "quiet", "-threads", "1", "-i"])
        .arg(folder.join("battle.h264"))
        .args(["-fps_mode", "passthrough", "-f", "rawvideo"])
        .args(["-pix_fmt", "rgb24", "-"])
        .stdout(Stdio::piped())
        .spawn()?;
    let mut pictures = video.stdout.take().ok_or("no video")?;
    let walks = known::walks(args[2].as_ref())?;
    let mut follow = None;
    let mut due = first;
    let mut next = 0;
    for (i, time) in times.iter().enumerate() {
        let mut pixels = vec![0; w * h * 3];
        if pictures.read_exact(&mut pixels).is_err() {
            break;
        }
        let frame = Frame::new(w, h, pixels);
        if i == calm {
            let kinds = fighters.kinds().to_vec();
            follow = Some(Follow::new(grid, &frame, &kinds, walks.clone()));
        }
        let Some(follow) = &mut follow else {
            continue;
        };
        let at = |ms: f64| Duration::from_secs_f64(ms.max(0.0) / 1000.0);
        if i == calm || *time < due {
            if *time >= due - 260.0 {
                follow.glance(&frame, at(*time));
            }
            continue;
        }
        due = (due + EVERY).max(time + EVERY / 2.0);
        while let Some((when, name, place)) = placed.get(next).filter(|p| p.0 <= *time) {
            follow.placed(name, *place, at(*when));
            next += 1;
        }
        let start = Instant::now();
        let field = follow.look(&mut fighters, &frame, at(*time))?;
        let took = start.elapsed().as_secs_f64() * 1000.0;
        let units = field.units.iter();
        let units: Vec<Value> = units
            .map(|u| json!([u.name, u.ours, u.place.0, u.place.1, u.sure]))
            .collect();
        let groups = field.groups.iter();
        let groups: Vec<Value> = groups
            .map(|g| json!([g.place.0, g.place.1, g.counts]))
            .collect();
        println!(
            "{}",
            json!({ "at": time, "ms": took, "units": units, "groups": groups })
        );
    }
    video.kill()?;
    video.wait()?;
    Ok(())
}
