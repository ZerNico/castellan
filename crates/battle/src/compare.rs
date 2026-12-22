//! Plays recorded attacks and says how far the simulator is off. The input
//! comes from `training/recording.py`.

use coc_battle::{Battle, GameData, Loot};
use serde::Deserialize;

use crate::{Fail, Scenario};

/// What really happened. Times are ms since the first deploy.
#[derive(Deserialize)]
struct Truth {
    percent: u32,
    end: i32,
    /// Loot taken so far, whenever it changed.
    taken: Taken,
    /// When, and which building of the base's list.
    destroyed: Vec<(i32, usize)>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Taken {
    gold: Vec<(i32, f32)>,
    elixir: Vec<(i32, f32)>,
}

#[derive(Deserialize)]
struct Recording {
    #[serde(flatten)]
    scenario: Scenario,
    truth: Truth,
}

/// One simulated battle.
struct Run {
    percent: f32,
    end: f32,
    loot: Loot,
    /// When each building fell, in seconds.
    fell: Vec<Option<f32>>,
    /// Gold plus elixir every second.
    curve: Vec<f32>,
}

/// Mean errors of one recording.
#[derive(Clone, Copy, Default)]
struct Errors {
    percent: f32,
    loot: f32,
    curve: f32,
    end: f32,
    times: f32,
    set: f32,
    order: f32,
}

fn seconds(ms: i32) -> f32 {
    ms as f32 / 1000.0
}

fn mean(v: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = v.fold((0.0, 0), |(sum, n), x| (sum + x, n + 1));
    if n == 0 { 0.0 } else { sum / n as f32 }
}

fn play(data: &GameData, s: &Scenario, seed: u64) -> Result<Run, Fail> {
    let mut battle = Battle::new(data, &s.base, &s.army, seed)?;
    let mut fell = vec![None; s.base.buildings.len()];
    let mut curve = Vec::new();
    let mut plan = s.plan.0.iter().peekable();
    while !battle.over() {
        while let Some(next) = plan.next_if(|a| a.at <= battle.time()) {
            battle.act(&next.action)?;
        }
        battle.step();
        let now = seconds(battle.time());
        for (id, at) in fell.iter_mut().enumerate() {
            if at.is_none() && battle.is_destroyed(id) {
                *at = Some(now);
            }
        }
        if now >= curve.len() as f32 {
            curve.push(battle.loot().gold + battle.loot().elixir);
        }
    }
    let loot = battle.loot();
    Ok(Run {
        percent: battle.percent() as f32,
        end: seconds(battle.time()),
        loot,
        fell,
        curve,
    })
}

/// Prints one recording and returns its errors.
fn recording(data: &GameData, folder: &str, runs: u64, brief: bool) -> Result<Errors, Fail> {
    let text = std::fs::read(format!("{folder}/sim.json")).map_err(|e| format!("{folder}: {e}"))?;
    let Recording { scenario, truth } = serde_json::from_slice(&text)?;
    let played: Vec<Run> = (0..runs)
        .map(|seed| play(data, &scenario, seed))
        .collect::<Result<_, _>>()?;
    let last = |v: &[(i32, f32)]| v.last().map_or(0.0, |l| l.1);
    let at = |v: &[(i32, f32)], t: f32| {
        let before = v.iter().take_while(|c| seconds(c.0) <= t);
        before.last().map_or(0.0, |c| c.1)
    };
    let (gold, elixir) = (last(&truth.taken.gold), last(&truth.taken.elixir));
    let offered = (scenario.base.loot.gold + scenario.base.loot.elixir).max(1.0);
    let real_end = seconds(truth.end);
    let real_percent = truth.percent as f32;
    let real_at = |id: usize| {
        let hit = truth.destroyed.iter().find(|d| d.1 == id);
        hit.map(|d| seconds(d.0))
    };

    let name = folder
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("");
    let span = |f: &dyn Fn(&Run) -> f32| {
        let low = played.iter().map(f).fold(f32::INFINITY, f32::min);
        let high = played.iter().map(f).fold(0.0, f32::max);
        format!("{:.0} ({low:.0} to {high:.0})", mean(played.iter().map(f)))
    };
    println!("{name}   real | simulated, mean and range");
    println!("  percent  {real_percent} | {}", span(&|r| r.percent));
    println!("  gold     {gold} | {}", span(&|r| r.loot.gold));
    println!("  elixir   {elixir} | {}", span(&|r| r.loot.elixir));
    println!("  length   {real_end:.1} s | {}", span(&|r| r.end));

    // A run agrees on a building if it falls in both or in neither.
    let walls = |id: usize| scenario.base.buildings[id].name == "Wall";
    let ids: Vec<usize> = (0..scenario.base.buildings.len())
        .filter(|&id| !walls(id))
        .collect();
    let mut order: Vec<usize> = ids.clone();
    order.sort_by_key(|&id| real_at(id).map_or(i32::MAX, |t| (t * 1000.0) as i32));
    let mut off = Vec::new();
    for id in order {
        let b = &scenario.base.buildings[id];
        let times: Vec<f32> = played.iter().filter_map(|r| r.fell[id]).collect();
        let share = times.len() as f32 / played.len() as f32;
        let real = real_at(id);
        if let Some(real) = real {
            off.extend(times.iter().map(|t| (t - real).abs()));
        }
        if !brief && (real.is_some() || share >= 0.1) {
            println!(
                "    {:18} {:2},{:<2} {:>7} | {:>6} in {:.0}%",
                b.name,
                b.x,
                b.y,
                real.map_or("stands".into(), |t| format!("{t:.1} s")),
                if times.is_empty() {
                    "-".into()
                } else {
                    format!("{:.1} s", mean(times.iter().copied()))
                },
                share * 100.0
            );
        }
    }
    let differs = |r: &Run| {
        let wrong = ids
            .iter()
            .filter(|&&id| r.fell[id].is_some() != real_at(id).is_some());
        wrong.count() as f32
    };
    // Pairs that fell in both, in the same order.
    let mut pairs = Vec::new();
    for r in &played {
        for (n, a) in truth.destroyed.iter().enumerate() {
            for b in &truth.destroyed[n + 1..] {
                if let (Some(ta), Some(tb)) = (r.fell[a.1], r.fell[b.1])
                    && a.0 != b.0
                {
                    pairs.push(f32::from(u8::from((ta < tb) != (a.0 < b.0))));
                }
            }
        }
    }
    let length = real_end.max(mean(played.iter().map(|r| r.end))) as usize;
    let gap = |r: &Run| {
        mean((0..=length).map(|t| {
            let real = at(&truth.taken.gold, t as f32) + at(&truth.taken.elixir, t as f32);
            let sim = r.curve.get(t).or(r.curve.last()).copied().unwrap_or(0.0);
            (sim - real).abs() / offered * 100.0
        }))
    };
    let errors = Errors {
        percent: mean(played.iter().map(|r| (r.percent - real_percent).abs())),
        loot: mean(played.iter().map(|r| {
            ((r.loot.gold - gold).abs() + (r.loot.elixir - elixir).abs()) / offered * 100.0
        })),
        curve: mean(played.iter().map(gap)),
        end: mean(played.iter().map(|r| (r.end - real_end).abs())),
        times: mean(off.into_iter()),
        set: mean(played.iter().map(differs)),
        order: mean(pairs.into_iter()) * 100.0,
    };
    Ok(errors)
}

/// All recordings, then a table of the mean absolute errors.
pub fn compare(data: &GameData, folders: &[&str], runs: u64, brief: bool) -> Result<(), Fail> {
    let mut all = Vec::new();
    for folder in folders {
        all.push((*folder, recording(data, folder, runs, brief)?));
    }
    println!(
        "\nmean errors           percent  loot %  loot over time %  length s  fall s  wrong buildings  wrong order %"
    );
    let line = |name: &str, e: &Errors| {
        println!(
            "{name:20} {:8.1} {:7.1} {:17.1} {:9.1} {:7.1} {:16.1} {:14.0}",
            e.percent, e.loot, e.curve, e.end, e.times, e.set, e.order
        );
    };
    for (folder, e) in &all {
        let name = folder.trim_end_matches('/').rsplit('/').next();
        line(name.unwrap_or(""), e);
    }
    let of = |f: fn(&Errors) -> f32| mean(all.iter().map(|(_, e)| f(e)));
    let total = Errors {
        percent: of(|e| e.percent),
        loot: of(|e| e.loot),
        curve: of(|e| e.curve),
        end: of(|e| e.end),
        times: of(|e| e.times),
        set: of(|e| e.set),
        order: of(|e| e.order),
    };
    line("all", &total);
    Ok(())
}
