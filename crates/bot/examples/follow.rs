//! Follows every unit through a recorded attack and prints where they are, as JSON for
//! `training/`. It looks every half second, or every so many milliseconds. If the
//! places in some pictures are known, their numbers make it look at those moments too:
//!
//!     follow MODEL CORES ASSETS RECORDING [EVERY [PICTURE...]]
//!
//! It can also be a recording of the Builder Base, with the model for that. The recording is a
//! folder with `events.jsonl`, `pictures.txt` and `battle.h264`,
//! which needs `ffmpeg`.

use std::collections::HashMap;
use std::error::Error;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use coc_bot::attack::follow::Follow;
use coc_bot::known;
use coc_game::{Frame, Grid};
use coc_vision::models::fighters::Finds;
use coc_vision::screens::builder::{self, State};
use coc_vision::screens::cards;
use coc_vision::{Fighters, Lettering, gray};
use serde_json::{Value, json};

/// Taps of one group follow each other after about this long.
const TAPS: f64 = 200.0;
/// The same card is at most this many pixels from where it was.
const SAME: f64 = 30.0;

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}

/// What was placed from a card of the Builder Base.
struct Camp {
    at: f64,
    card: usize,
    middle: f64,
    names: Vec<String>,
    count: u32,
    on: (f64, f64),
}

fn camps(events: &[Value]) -> Vec<Camp> {
    let army = events.iter().find(|e| e["what"] == "army");
    let cards = army.and_then(|e| e["is"]["cards"].as_array());
    let cards = cards.cloned().unwrap_or_default();
    let placed = events.iter().filter(|e| e["what"] == "place");
    let camp = |event: &Value| {
        let is = &event["is"];
        let far = |card: &Value| (number(&card[0]) - number(&is["card"])).abs();
        let own = cards.iter().enumerate();
        let (mut card, own) = own.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
        let (mut own, middle) = (own.clone(), number(&is["card"]));
        if far(&own) > SAME {
            // Reinforcements that weren't in view yet when it was noted.
            (card, own) = (middle as usize, Value::Null);
        }
        let names = match own[2].as_str() {
            Some(name) => vec![name.to_string()],
            None if own[1] == true => ["Battle Machine", "Battle Copter"]
                .map(|name| format!("BB {name}"))
                .to_vec(),
            None => Vec::new(),
        };
        Some(Camp {
            at: number(&event["at"]),
            card,
            middle,
            names,
            count: is["units"].as_u64().unwrap_or(1) as u32,
            on: (number(&is["at"][0]), number(&is["at"][1])),
        })
    };
    placed.filter_map(camp).collect()
}

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fighters = Fighters::open(args[0].as_ref(), args[1].parse()?)?;
    let folder = Path::new(&args[3]);
    let every: f64 = args.get(4).map_or(Ok(500.0), |v| v.parse())?;
    let events = std::fs::read_to_string(folder.join("events.jsonl"))?;
    let events: Vec<Value> = events
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    let base = &events[0]["is"];
    // Only the Builder Base's say where the middle is.
    let away = base["middle"].is_array();
    let [x, y, tile] = if away {
        [&base["middle"][0], &base["middle"][1], &base["tile"]].map(number)
    } else {
        [0, 1, 2].map(|i| number(&base["grid"][i]))
    };
    let grid = Grid { x, y, tile };
    let mut camps = if away { camps(&events) } else { Vec::new() };
    camps.reverse();
    let (w, h) = (number(&base["screen"][0]), number(&base["screen"][1]));
    let (w, h) = (w as usize, h as usize);
    let mut placed = Vec::new();
    for event in events.iter().filter(|e| e["what"] == "place" && !away) {
        let on = event["is"]["on"].as_array().ok_or("no places")?;
        for (i, at) in on.iter().enumerate() {
            let when = number(&event["at"]) - TAPS * (on.len() - 1 - i) as f64;
            let name = event["is"]["unit"].as_str().ok_or("no unit")?;
            placed.push((when, name, (number(&at[0]), number(&at[1]))));
        }
    }
    let first = events.iter().find(|e| e["what"] == "place");
    let first = first.ok_or("nothing was placed")?;
    let taps = first["is"]["on"].as_array().map_or(1, Vec::len);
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
    let font = |name: &str| std::fs::read(Path::new(&args[2]).join("font").join(name));
    let lettering = Lettering::new(font("Supercell-Magic.ttf")?)?;
    let signs = Lettering::new(font("CCBackBeat-Light.ttf")?)?;
    let units = known::units(args[2].as_ref())?;
    let mut heroes = HashMap::new();
    let mut cards_at = HashMap::new();
    let mut follow = None;
    let known: Vec<f64> = args
        .iter()
        .skip(5)
        .map(|n| Ok(times[n.parse::<usize>()?]))
        .collect::<Result<_, std::num::ParseIntError>>()?;
    // The next look after one. A known moment takes the place of the nearest.
    let after = |time: f64| {
        let next = known
            .iter()
            .find(|t| **t > time && **t < time + every * 1.5);
        next.copied().unwrap_or(time + every)
    };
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
            let gray = gray(&frame);
            for card in cards::read(&frame, &lettering) {
                let name = units
                    .name(&frame, &card)
                    .filter(|_| card.kind == cards::Kind::Hero);
                let level = cards::level(&gray, &signs, card.left);
                if let (Some((name, _)), Some(level)) = (name, level) {
                    heroes.insert(name.to_string(), level);
                }
            }
            eprintln!("heroes: {heroes:?}");
            follow = Some(Follow::new(grid, &frame, &kinds, walks.clone()));
        }
        let Some(follow) = &mut follow else {
            continue;
        };
        // Those that weren't read when it was recorded.
        for camp in camps.iter_mut().filter(|camp| camp.names.is_empty()) {
            let name = units.builder_name(&frame, camp.middle);
            camp.names.extend(name.map(String::from));
        }
        let at = |ms: f64| Duration::from_secs_f64(ms.max(0.0) / 1000.0);
        if i == calm || *time < due {
            if (due - 560.0..due - 440.0).contains(time) || *time >= due - 260.0 {
                follow.glance(&frame, at(*time));
            }
            continue;
        }
        due = after(*time);
        while let Some((when, name, place)) = placed.get(next).filter(|p| p.0 <= *time) {
            follow.placed(name, *place, at(*when));
            next += 1;
        }
        while let Some(camp) = camps.pop_if(|camp| camp.at <= *time) {
            let place = grid.tile(camp.on.0, camp.on.1);
            let names: Vec<&str> = camp.names.iter().map(String::as_str).collect();
            follow.placed_card(camp.card, &names, camp.count, place, at(camp.at));
            cards_at.insert(camp.card, camp.middle);
        }
        let shown = if away {
            builder::cards(&frame)
        } else {
            Vec::new()
        };
        for card in shown {
            let near = |(_, x): &(&usize, &f64)| (**x - card.at.0).abs() < 0.03 * h as f64;
            if let Some((own, _)) = cards_at.iter().find(near) {
                follow.card(*own, card.state != State::Gone);
            }
        }
        let start = Instant::now();
        follow.find_tags(&signs, &frame, &heroes, at(*time));
        let field = follow.look(&mut fighters, &frame, at(*time))?;
        let took = start.elapsed().as_secs_f64() * 1000.0;
        let units = field.units.iter();
        let units: Vec<Value> = units
            .map(|u| json!([u.name, u.ours, u.place.0, u.place.1, u.sure, u.card]))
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
