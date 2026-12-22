//! Runs the bot against the simulator and records what happened.

use crate::bot::{Act, Bot, Goal, Known};
use crate::camera::Camera;
use crate::frame::{NORMAL_H, Rgb};
use crate::geom::{Rect, Vec2};
use crate::gesture::Gesture;
use crate::layout;
use crate::rng::Rng;
use crate::sim::{Rules, Sim, TapHit};
use crate::village::{Building, INSET, Kind, MAP, generate};
use crate::vision::detect;
use serde::Serialize;

/// Screens to test on, from an old phone to a tablet.
pub const SCREENS: [(&str, f64, f64); 6] = [
    ("800x480, old 5:3 phone", 800.0, 480.0),
    ("1280x720, 16:9", 1280.0, 720.0),
    ("1920x1080, 16:9", 1920.0, 1080.0),
    ("2400x1080, 20:9", 2400.0, 1080.0),
    ("2048x1536, 4:3 tablet", 2048.0, 1536.0),
    ("3200x1440, 20:9", 3200.0, 1440.0),
];

#[derive(Serialize)]
pub struct Step {
    pub goal: usize,
    /// The true camera when the bot looked.
    pub cam: Camera,
    /// The bot's camera, in device pixels.
    pub est: Option<Camera>,
    pub gesture: Option<Gesture>,
    pub hit: Option<TapHit>,
}

#[derive(Serialize, Debug, Default)]
pub struct Summary {
    pub goals: usize,
    pub done: usize,
    pub gestures: usize,
    pub taps_right: usize,
    pub taps_wrong: usize,
    pub hud_taps: usize,
    pub lost_frames: usize,
}

#[derive(Serialize)]
pub struct Trace {
    pub name: String,
    pub w: f64,
    pub h: f64,
    pub map: u32,
    pub ratio: f64,
    pub inset: f64,
    pub colors: Vec<(Kind, Rgb)>,
    pub hud: [Rect; 4],
    pub buildings: Vec<Building>,
    /// For each goal, the building a tap should hit.
    pub targets: Vec<Option<usize>>,
    pub steps: Vec<Step>,
    pub summary: Summary,
}

/// Runs `goals` in order, giving each at most `max_steps` gestures.
pub fn run(
    name: &str,
    sim: &mut Sim,
    bot: &mut Bot,
    goals: &[(Goal, Option<usize>)],
    learn: bool,
    max_steps: usize,
) -> Trace {
    let mut steps = Vec::new();
    let mut sum = Summary {
        goals: goals.len(),
        ..Summary::default()
    };
    for (gi, (goal, target)) in goals.iter().enumerate() {
        for _ in 0..max_steps {
            let (frame, s) = sim.render().normalized(NORMAL_H);
            bot.observe(&detect(&frame), frame.h as f64, learn);
            if bot.cam.is_none() {
                sum.lost_frames += 1;
            }
            let est = bot.cam.map(|c| Camera {
                zoom: c.zoom * s,
                offset: c.offset * s,
            });
            let cam = sim.cam;
            match bot.act(goal, frame.w as f64, frame.h as f64) {
                Act::Done => {
                    steps.push(Step {
                        goal: gi,
                        cam,
                        est,
                        gesture: None,
                        hit: None,
                    });
                    sum.done += 1;
                    break;
                }
                Act::Do(g) => {
                    let g = g.scaled(s);
                    let hit = sim.apply(g);
                    sum.gestures += 1;
                    steps.push(Step {
                        goal: gi,
                        cam,
                        est,
                        gesture: Some(g),
                        hit,
                    });
                    if let Some(hit) = hit {
                        match hit {
                            TapHit::Hud => sum.hud_taps += 1,
                            TapHit::Building(i) if Some(i) == *target => sum.taps_right += 1,
                            _ => sum.taps_wrong += 1,
                        }
                        sum.done += 1;
                        break;
                    }
                }
            }
        }
    }
    Trace {
        name: name.to_string(),
        w: sim.w,
        h: sim.h,
        map: MAP,
        ratio: sim.rules.iso.ratio,
        inset: INSET,
        colors: Kind::ALL.iter().map(|k| (*k, k.color())).collect(),
        hud: layout::hud(sim.w, sim.h),
        buildings: sim.buildings.clone(),
        targets: goals.iter().map(|(_, t)| *t).collect(),
        steps,
        summary: sum,
    }
}

/// The bot knows the village and taps every building in a random order,
/// starting from a random camera.
pub fn tap_all(name: &str, w: f64, h: f64, seed: u64) -> Trace {
    let mut rng = Rng::new(seed);
    let rules = Rules::default();
    let buildings = generate(&mut rng);
    let zoom = rng.range(rules.zoom_min, rules.zoom_max) * h;
    let start = Vec2::new(rng.range(0.0, MAP as f64), rng.range(0.0, MAP as f64));
    let cam = Camera::looking_at(rules.iso, zoom, start, Vec2::new(w / 2.0, h / 2.0));
    let map = buildings
        .iter()
        .map(|b| Known {
            kind: b.kind,
            center: b.center(),
        })
        .collect();
    let mut order: Vec<usize> = (0..buildings.len()).collect();
    rng.shuffle(&mut order);
    let goals: Vec<_> = order.iter().map(|&i| (Goal::Tap(i), Some(i))).collect();
    let mut sim = Sim::new(rules, w, h, buildings, cam);
    let mut bot = Bot::new(rules, map, seed ^ 0xB07);
    run(name, &mut sim, &mut bot, &goals, false, 25)
}

/// The bot only knows where the town hall is. It looks around the village
/// zoomed out and maps every other building. Returns the trace and the map.
pub fn explore(name: &str, w: f64, h: f64, seed: u64) -> (Trace, Vec<Known>) {
    let mut rng = Rng::new(seed);
    let rules = Rules::default();
    let buildings = generate(&mut rng);
    let th = buildings[0];
    let cam = Camera::looking_at(
        rules.iso,
        rules.zoom_min * h,
        th.center(),
        Vec2::new(w / 2.0, h / 2.0),
    );
    let mut goals = Vec::new();
    for (row, y) in [8.0, 22.0, 36.0].into_iter().enumerate() {
        let xs = if row % 2 == 0 {
            [8.0, 22.0, 36.0]
        } else {
            [36.0, 22.0, 8.0]
        };
        for x in xs {
            goals.push((Goal::Look(Vec2::new(x, y)), None));
        }
    }
    let mut sim = Sim::new(rules, w, h, buildings, cam);
    let mut bot = Bot::new(
        rules,
        vec![Known {
            kind: th.kind,
            center: th.center(),
        }],
        seed ^ 0xB07,
    );
    let trace = run(name, &mut sim, &mut bot, &goals, true, 25);
    (trace, bot.map)
}
