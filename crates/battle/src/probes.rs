//! Plays troops that were placed one at a time and says where the simulated
//! ones do something else. The input comes from `training/probes.py`.

use coc_battle::{Action, Base, Battle, GameData};
use serde::Deserialize;

use crate::{Fail, Scenario};

/// What one real troop did. Times are ms since the first deploy.
#[derive(Deserialize)]
struct Probe {
    at: i32,
    /// The building it picked first.
    target: Option<usize>,
    /// When it hit what first.
    hit: Option<(i32, usize)>,
    /// When it first lost health.
    hurt: Option<i32>,
    died: Option<i32>,
    /// No other troop was in the battle.
    alone: bool,
    /// Tiles walked up to the first hit.
    walked: Option<f32>,
    /// When it was where.
    path: Vec<(i32, f32, f32)>,
}

#[derive(Deserialize)]
struct Truth {
    destroyed: Vec<(i32, usize)>,
}

#[derive(Deserialize)]
struct Recording {
    #[serde(flatten)]
    scenario: Scenario,
    truth: Truth,
}

/// One simulated troop. Times are ms since it landed.
#[derive(Default)]
struct Run {
    target: Option<usize>,
    hit: Option<(i32, usize)>,
    /// When it first lost health.
    hurt: Option<i32>,
    died: Option<i32>,
    walked: f32,
    path: Vec<(i32, f32, f32)>,
}

/// Sums up differences: how many, the sum with sign and without.
#[derive(Clone, Copy, Default)]
struct Sum {
    n: usize,
    signed: f32,
    size: f32,
}

impl Sum {
    fn add(&mut self, v: f32) {
        self.n += 1;
        self.signed += v;
        self.size += v.abs();
    }

    fn join(&mut self, o: Sum) {
        self.n += o.n;
        self.signed += o.signed;
        self.size += o.size;
    }
}

#[derive(Clone, Copy, Default)]
struct Score {
    /// Troops, and how many picked the same building first.
    target: (usize, f32),
    /// Troops that hit something, and how many hit a wall first in both or neither.
    wall: (usize, f32),
    walked: Sum,
    gap: Sum,
    hit: Sum,
    hurt: Sum,
    died: Sum,
}

fn play(data: &GameData, base: &Base, s: &Scenario, n: usize, seed: u64) -> Result<Run, Fail> {
    let mut battle = Battle::new(data, base, &s.army, seed)?;
    let deploy = &s.plan.0[n].action;
    let Action::Deploy { x, y, .. } = deploy else {
        return Err("the plan has more than troops".into());
    };
    battle.act(deploy)?;
    let mut run = Run {
        path: vec![(0, *x, *y)],
        ..Run::default()
    };
    while battle.time() < 25_000 {
        battle.step();
        let state = battle.state();
        let Some(me) = state.units.iter().find(|u| !u.defends) else {
            run.died = Some(state.time);
            break;
        };
        run.target = run.target.or(me.target);
        if run.hurt.is_none() && me.health < 1.0 {
            run.hurt = Some(state.time);
        }
        if run.hit.is_none() {
            let last = run.path[run.path.len() - 1];
            run.walked += (me.x - last.1).hypot(me.y - last.2);
            let hurt = state.buildings.iter().find(|b| b.health < 1.0);
            run.hit = hurt.map(|b| (state.time, b.id));
        }
        run.path.push((state.time, me.x, me.y));
    }
    Ok(run)
}

fn mean(v: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, n) = v.fold((0.0, 0), |(sum, n), x| (sum + x, n + 1));
    (n > 0).then(|| sum / n as f32)
}

/// How far apart they are on average until the real one hits or dies.
fn gap(real: &Probe, run: &Run) -> Option<f32> {
    let end = real.hit.map(|h| h.0).or(real.died)?;
    let on_way = real.path.iter().filter(|p| p.0 >= real.at && p.0 <= end);
    mean(on_way.filter_map(|&(t, x, y)| {
        let p = run.path.iter().rfind(|p| p.0 <= t - real.at)?;
        Some((p.1 - x).hypot(p.2 - y))
    }))
}

fn recording(data: &GameData, folder: &str, runs: u64, brief: bool) -> Result<Score, Fail> {
    let read = |name: &str| {
        std::fs::read(format!("{folder}/{name}")).map_err(|e| format!("{folder}/{name}: {e}"))
    };
    let Recording { scenario, truth } = serde_json::from_slice(&read("sim.json")?)?;
    let probes: Vec<Probe> = serde_json::from_slice(&read("probes.json")?)?;
    let mut score = Score::default();
    let is_wall = |id: usize| scenario.base.buildings[id].name == "Wall";
    let name = |id: Option<usize>| match id {
        Some(id) => {
            let b = &scenario.base.buildings[id];
            format!("{} {},{}", b.name, b.x, b.y)
        }
        None => "-".into(),
    };
    for (n, real) in probes.iter().enumerate() {
        // Only what still stands, with its place in the full list.
        let fallen = |id: usize| {
            let mut all = truth.destroyed.iter();
            all.any(|d| d.1 == id && d.0 < real.at)
        };
        let (mut base, mut ids) = (scenario.base.clone(), Vec::new());
        base.buildings.clear();
        for (id, b) in scenario.base.buildings.iter().enumerate() {
            if !fallen(id) {
                base.buildings.push(b.clone());
                ids.push(id);
            }
        }
        let played: Vec<Run> = (0..runs)
            .map(|seed| play(data, &base, &scenario, n, seed))
            .collect::<Result<_, _>>()?;
        let share = |f: &dyn Fn(&Run) -> bool| {
            played.iter().filter(|r| f(r)).count() as f32 / played.len() as f32
        };
        let since = |t: i32| (t - real.at) as f32 / 1000.0;
        let same = share(&|r| r.target.map(|t| ids[t]) == real.target);
        if real.target.is_some() {
            score.target.0 += 1;
            score.target.1 += same;
        }
        let breaks = share(&|r| r.hit.is_some_and(|h| is_wall(ids[h.1])));
        if let Some(hit) = real.hit {
            score.wall.0 += 1;
            score.wall.1 += if is_wall(hit.1) { breaks } else { 1.0 - breaks };
        }
        // Ways and times only mean something with the same target.
        let fit = || {
            let same = |r: &&Run| r.target.map(|t| ids[t]) == real.target;
            played.iter().filter(same)
        };
        let far = mean(fit().filter_map(|r| gap(real, r)));
        let hits = fit().filter_map(|r| Some((r.hit?, r.walked)));
        let hits: Vec<(f32, f32)> = hits.map(|(h, w)| (h.0 as f32 / 1000.0, w)).collect();
        let hit = mean(hits.iter().map(|h| h.0));
        let walked = mean(hits.iter().map(|h| h.1));
        let hurt = mean(fit().filter_map(|r| Some(r.hurt? as f32 / 1000.0)));
        let died = mean(fit().filter_map(|r| Some(r.died? as f32 / 1000.0)));
        if let Some(far) = far {
            score.gap.add(far);
        }
        if let (Some(real), Some(sim)) = (real.walked, walked) {
            score.walked.add(sim - real);
        }
        if let (Some(real), Some(sim)) = (real.hit, hit) {
            score.hit.add(sim - since(real.0));
        }
        if let (true, Some(real), Some(sim)) = (real.alone, real.hurt, hurt) {
            score.hurt.add(sim - since(real));
        }
        if let (true, Some(real), Some(sim)) = (real.alone, real.died, died) {
            score.died.add(sim - since(real));
        }
        if !brief {
            let show = |v: Option<f32>| v.map_or("-".into(), |v| format!("{v:.1}"));
            let picks = played.iter().map(|r| name(r.target.map(|t| ids[t])));
            let mut others: Vec<String> = picks.filter(|p| *p != name(real.target)).collect();
            others.sort();
            others.dedup();
            println!(
                "{:2} {:24} {:3.0}% {:28} wall {} {:3.0}% walked {:>4} {:>4} gap {:>4} hit {:>4} {:>4} hurt {:>4} {:>4} died {:>4} {:>4}{}",
                n,
                name(real.target),
                same * 100.0,
                others.join(" or "),
                if real.hit.is_some_and(|h| is_wall(h.1)) {
                    "yes"
                } else {
                    "no "
                },
                breaks * 100.0,
                show(real.walked),
                show(walked),
                show(far),
                show(real.hit.map(|h| since(h.0))),
                show(hit),
                show(real.hurt.map(since)),
                show(hurt),
                show(real.died.map(since)),
                show(died),
                if real.alone { "" } else { "  not alone" },
            );
        }
    }
    Ok(score)
}

/// All recordings, then how often the simulated troops do the same.
pub fn compare(data: &GameData, folders: &[&str], runs: u64, brief: bool) -> Result<(), Fail> {
    if !brief {
        println!("columns: first target, how many simulated ones agree and what the others pick,");
        println!(
            "then real and simulated: hits a wall first, tiles walked, how far apart they are,"
        );
        println!("and the seconds until it hits, is hurt and dies");
    }
    let mut all = Vec::new();
    for folder in folders {
        let name = folder.trim_end_matches('/').rsplit('/').next();
        if !brief {
            println!("{}", name.unwrap_or(""));
        }
        all.push((
            name.unwrap_or("").to_string(),
            recording(data, folder, runs, brief)?,
        ));
    }
    let mut total = Score::default();
    for (_, s) in &all {
        total.target = (total.target.0 + s.target.0, total.target.1 + s.target.1);
        total.wall = (total.wall.0 + s.wall.0, total.wall.1 + s.wall.1);
        total.walked.join(s.walked);
        total.gap.join(s.gap);
        total.hit.join(s.hit);
        total.hurt.join(s.hurt);
        total.died.join(s.died);
    }
    all.push(("all".into(), total));
    println!("\nmean error, simulated minus real in brackets, number of troops");
    println!(
        "{:20} {:>13} {:>13} {:>20} {:>11} {:>20} {:>20} {:>20}",
        "",
        "same target",
        "same at walls",
        "walked tiles",
        "gap tiles",
        "first hit s",
        "first hurt s",
        "death s"
    );
    for (name, s) in &all {
        let share =
            |(n, sum): (usize, f32)| format!("{:.0}% of {n}", sum * 100.0 / n.max(1) as f32);
        let error = |s: Sum| {
            let n = s.n.max(1) as f32;
            format!("{:.2} ({:+.2}) {}", s.size / n, s.signed / n, s.n)
        };
        println!(
            "{name:20} {:>13} {:>13} {:>20} {:>11} {:>20} {:>20} {:>20}",
            share(s.target),
            share(s.wall),
            error(s.walked),
            format!("{:.2} {}", s.gap.size / s.gap.n.max(1) as f32, s.gap.n),
            error(s.hit),
            error(s.hurt),
            error(s.died),
        );
    }
    Ok(())
}
