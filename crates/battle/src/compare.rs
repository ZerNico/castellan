//! Plays recorded attacks and says how far the simulator is off. The input
//! comes from `training/recording.py` and `training/attacks.py`. Recordings of the
//! Builder Base are described in docs/battle.md.

use coc_battle::{
    Action, Base, Battle, BuilderArmy, BuilderBase, BuilderBattle, CardState, GameData, Loot, Move,
    TimedMove,
};
use serde::Deserialize;

use crate::{Fail, Scenario};

/// What really happened. Times are ms since the first deploy.
#[derive(Deserialize)]
struct Truth {
    percent: u32,
    end: i32,
    /// The attacker gave up at the end, with an army that could go on.
    #[serde(default)]
    left: bool,
    /// Loot taken so far, whenever it changed.
    #[serde(default)]
    taken: Taken,
    /// When, and which building of the base's list.
    destroyed: Vec<(i32, usize)>,
    /// Buildings behind the cards. When they fell isn't known, so they don't
    /// count, not even in the percentage.
    #[serde(default)]
    unseen: Vec<usize>,
    /// When the last unit of each card fell, in the Builder Base. Nothing if it lived or
    /// can't be seen.
    #[serde(default)]
    cards: Vec<Option<i32>>,
    /// What the cards showed: for each the ms and the health in percent.
    #[serde(default)]
    health: Vec<Vec<(i32, f32)>>,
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

/// An attack in the Builder Base, with a truth for each village that was attacked.
/// Times count from the first landing in that village.
#[derive(Deserialize)]
struct BuilderRecording {
    base: BuilderBase,
    army: BuilderArmy,
    plan: Vec<TimedMove>,
    truth: Vec<Truth>,
}

/// One simulated battle.
#[derive(Default)]
struct Run {
    end: f32,
    loot: Loot,
    /// When each building fell, in seconds.
    fell: Vec<Option<f32>>,
    /// Gold plus elixir every second.
    curve: Vec<f32>,
    /// When each card's last unit fell.
    cards: Vec<Option<f32>>,
    /// The health of every card in percent, every [`LOOK`] ms.
    health: Vec<Vec<f32>>,
}

const LOOK: i32 = 500;

/// Mean errors of one recording.
#[derive(Clone, Copy, Default)]
struct Errors {
    percent: f32,
    loot: f32,
    curve: f32,
    end: f32,
    times: f32,
    /// The same between two simulated battles. If the real one isn't further off
    /// than this, the rest is chance.
    chance: f32,
    set: f32,
    order: f32,
    /// How much later half and all of the really destroyed number of buildings
    /// are down. Negative is too early.
    half: f32,
    last: f32,
    /// How far the health on the cards is off, in percent.
    health: f32,
    stars: f32,
}

/// How far a tap is moved at most, in tiles and ms. A battle can depend on that
/// little, so one run says nothing.
const SHAKE: (f32, i32) = (0.25, 150);

/// A number from -1 to 1 that only depends on the run and the action.
fn chance(run: u64, action: usize, part: u64) -> f32 {
    let mut z = (run << 32 | (action as u64) << 2 | part).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 40) as f32 / (1 << 23) as f32 - 1.0
}

fn seconds(ms: i32) -> f32 {
    ms as f32 / 1000.0
}

fn mean(v: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = v.fold((0.0, 0), |(sum, n), x| (sum + x, n + 1));
    if n == 0 { 0.0 } else { sum / n as f32 }
}

/// How far a tap is moved in a run. The first run plays them as they are.
fn shake(run: u64, action: usize, part: u64) -> f32 {
    if run == 0 {
        0.0
    } else {
        chance(run, action, part)
    }
}

/// How far two runs are apart on average, so what chance alone does.
fn apart(runs: &[f32]) -> f32 {
    let pairs = runs.iter().enumerate();
    mean(pairs.flat_map(|(n, a)| runs[n + 1..].iter().map(move |b| (a - b).abs())))
}

/// Watches when buildings fall.
fn watch(battle: &Battle, fell: &mut [Option<f32>]) {
    let now = seconds(battle.time());
    for (id, at) in fell.iter_mut().enumerate() {
        if at.is_none() && battle.is_destroyed(id) {
            *at = Some(now);
        }
    }
}

/// One run for each village, empty if it never gets there.
fn play_builder(data: &GameData, r: &BuilderRecording, seed: u64) -> Result<Vec<Run>, Fail> {
    let mut battle = BuilderBattle::new(data, &r.base, &r.army, seed)?;
    let mut runs = Vec::new();
    for (village, base) in r.base.villages.iter().enumerate() {
        let mut run = Run {
            fell: vec![None; base.buildings.len()],
            ..Run::default()
        };
        if battle.number() != village + 1 {
            runs.push(run);
            continue;
        }
        let truth = r.truth.get(village).filter(|truth| truth.left);
        let end = truth.map_or(i32::MAX, |truth| truth.end);
        let moves = r.plan.iter().enumerate();
        let moves = moves.filter(|(_, m)| m.village == village + 1);
        let mut moves: Vec<_> = moves
            .map(|(n, m)| {
                let at = m.at + (shake(seed, n, 0) * SHAKE.1 as f32) as i32;
                (at, n, &m.action)
            })
            .collect();
        moves.sort_by_key(|m| m.0);
        let last = moves.iter().rev().find_map(|m| match *m.2 {
            Move::Deploy { x, y, .. } => Some((x, y)),
            Move::Ability { .. } => None,
        });
        let mut moves = moves.into_iter().peekable();
        while !battle.over() && battle.village().time() < end {
            while let Some((_, n, action)) = moves.next_if(|m| m.0 <= battle.village().time()) {
                let mut moved = action.clone();
                if let Move::Deploy { x, y, .. } = &mut moved {
                    *x += shake(seed, n, 1) * SHAKE.0;
                    *y += shake(seed, n, 2) * SHAKE.0;
                }
                if battle.act(&moved).is_err() {
                    let _ = battle.act(action);
                }
            }
            // Others than in the recording can have survived the first village. They land, too.
            if let (1.., None, Some((x, y))) = (village, moves.peek(), last) {
                let cards = battle.cards();
                let waits = (0..cards.len()).filter(|&card| cards[card].state == CardState::Ready);
                for card in waits {
                    let _ = battle.act(&Move::Deploy { card, x, y });
                }
            }
            battle.step();
            watch(battle.village(), &mut run.fell);
            let now = seconds(battle.village().time());
            let cards = battle.cards();
            run.cards.resize(cards.len(), None);
            if battle.village().time() >= run.health.len() as i32 * LOOK {
                let health = cards.iter().map(|card| card.health * 100.0);
                run.health.push(health.collect());
            }
            for (at, card) in run.cards.iter_mut().zip(&cards) {
                if at.is_none() && card.state == CardState::Gone {
                    *at = Some(now);
                }
            }
        }
        run.end = seconds(battle.village().time());
        runs.push(run);
        battle.go_on()?;
    }
    Ok(runs)
}

fn play(data: &GameData, s: &Scenario, seed: u64, end: i32) -> Result<Run, Fail> {
    let mut battle = Battle::new(data, &s.base, &s.army, seed)?;
    let mut fell = vec![None; s.base.buildings.len()];
    let mut curve = Vec::new();
    let shake = |n: usize, part| shake(seed, n, part);
    let plan = s.plan.0.iter().enumerate();
    let mut plan: Vec<_> = plan
        .map(|(n, a)| (a.at + (shake(n, 0) * SHAKE.1 as f32) as i32, n, &a.action))
        .collect();
    plan.sort_by_key(|p| p.0);
    let mut plan = plan.into_iter().peekable();
    while !battle.over() && battle.time() < end {
        while let Some((_, n, action)) = plan.next_if(|p| p.0 <= battle.time()) {
            let mut moved = action.clone();
            if let Action::Deploy { x, y, .. } = &mut moved {
                *x += shake(n, 1) * SHAKE.0;
                *y += shake(n, 2) * SHAKE.0;
            }
            if battle.act(&moved).is_err() {
                // Too close to a building, or a hero that already fell.
                let _ = battle.act(action);
            }
        }
        battle.step();
        watch(&battle, &mut fell);
        let now = seconds(battle.time());
        if now >= curve.len() as f32 {
            curve.push(battle.loot().gold + battle.loot().elixir);
        }
    }
    let loot = battle.loot();
    Ok(Run {
        end: seconds(battle.time()),
        loot,
        fell,
        curve,
        cards: Vec::new(),
        health: Vec::new(),
    })
}

/// Prints one recording and returns its errors, for each village if it's from the
/// Builder Base.
fn recording(
    data: &GameData,
    folder: &str,
    runs: u64,
    brief: bool,
) -> Result<Vec<(String, Errors)>, Fail> {
    let text = std::fs::read(format!("{folder}/sim.json")).map_err(|e| format!("{folder}: {e}"))?;
    let name = folder.trim_end_matches('/').rsplit('/').next();
    let name = name.unwrap_or("");
    let json: serde_json::Value = serde_json::from_slice(&text)?;
    if !json["base"]["villages"].is_null() {
        let recording: BuilderRecording = serde_json::from_value(json)?;
        let played = (0..runs).map(|seed| play_builder(data, &recording, seed));
        let mut played: Vec<Vec<Run>> = played.collect::<Result<_, _>>()?;
        let mut all = Vec::new();
        let villages = recording.base.villages.iter().zip(&recording.truth);
        for (n, (base, truth)) in villages.enumerate() {
            let name = format!("{name}, {}", n + 1);
            let played: Vec<Run> = played
                .iter_mut()
                .map(|runs| std::mem::take(&mut runs[n]))
                .collect();
            all.push((
                name.clone(),
                judge(data, &name, base, truth, &played, brief),
            ));
        }
        return Ok(all);
    }
    let Recording { scenario, truth } = serde_json::from_value(json)?;
    let end = if truth.left { truth.end } else { i32::MAX };
    let played: Vec<Run> = (0..runs)
        .map(|seed| play(data, &scenario, seed, end))
        .collect::<Result<_, _>>()?;
    let errors = judge(data, name, &scenario.base, &truth, &played, brief);
    Ok(vec![(name.into(), errors)])
}

/// Compares runs in one village with what really happened.
fn judge(
    data: &GameData,
    name: &str,
    base: &Base,
    truth: &Truth,
    played: &[Run],
    brief: bool,
) -> Errors {
    let last = |v: &[(i32, f32)]| v.last().map_or(0.0, |l| l.1);
    let at = |v: &[(i32, f32)], t: f32| {
        let before = v.iter().take_while(|c| seconds(c.0) <= t);
        before.last().map_or(0.0, |c| c.1)
    };
    let (gold, elixir) = (last(&truth.taken.gold), last(&truth.taken.elixir));
    let offered = (base.loot.gold + base.loot.elixir).max(1.0);
    let real_end = seconds(truth.end);
    let real_percent = truth.percent as f32;
    let real_at = |id: usize| {
        let hit = truth.destroyed.iter().find(|d| d.1 == id);
        hit.map(|d| seconds(d.0))
    };

    let counts = |&id: &usize| {
        let name = &base.buildings[id].name;
        !["Wall", "BB Wall"].contains(&name.as_str())
            && data.levels("traps", name) == 0
            && !truth.unseen.contains(&id)
    };
    let ids: Vec<usize> = (0..base.buildings.len()).filter(counts).collect();
    let percent = |r: &Run| {
        let fell = ids.iter().filter(|&&id| r.fell[id].is_some()).count();
        (100 * fell).div_ceil(ids.len().max(1)) as f32
    };

    let halls = ["Town Hall", "BB Builder Hall", "BB OTTOs Outpost"];
    let hall = base
        .buildings
        .iter()
        .position(|b| halls.contains(&b.name.as_str()));
    let stars = |percent: f32, hall: bool| {
        let won = [percent >= 50.0, hall, percent >= 100.0];
        won.iter().filter(|&&star| star).count() as f32
    };
    let real_stars = stars(real_percent, hall.is_some_and(|id| real_at(id).is_some()));
    let stars_of = |r: &Run| stars(percent(r), hall.is_some_and(|id| r.fell[id].is_some()));

    let span = |f: &dyn Fn(&Run) -> f32| {
        let low = played.iter().map(f).fold(f32::INFINITY, f32::min);
        let high = played.iter().map(f).fold(0.0, f32::max);
        format!("{:.0} ({low:.0} to {high:.0})", mean(played.iter().map(f)))
    };
    if !brief {
        println!("{name}   real | simulated, mean and range");
        println!(
            "  percent  {real_percent} | {}, two runs {:.1} apart",
            span(&percent),
            apart(&played.iter().map(percent).collect::<Vec<_>>())
        );
        println!("  stars    {real_stars} | {}", span(&stars_of));
        println!("  gold     {gold} | {}", span(&|r| r.loot.gold));
        println!("  elixir   {elixir} | {}", span(&|r| r.loot.elixir));
        println!("  length   {real_end:.1} s | {}", span(&|r| r.end));
    }

    // A run agrees on a building if it falls in both or in neither.
    let mut order: Vec<usize> = ids.clone();
    order.sort_by_key(|&id| real_at(id).map_or(i32::MAX, |t| (t * 1000.0) as i32));
    let (mut off, mut among) = (Vec::new(), Vec::new());
    for id in order {
        let b = &base.buildings[id];
        let times: Vec<f32> = played.iter().filter_map(|r| r.fell[id]).collect();
        let share = times.len() as f32 / played.len() as f32;
        let real = real_at(id);
        if let Some(real) = real {
            off.extend(times.iter().map(|t| (t - real).abs()));
            for (n, a) in times.iter().enumerate() {
                among.extend(times[n + 1..].iter().map(|b| (a - b).abs()));
            }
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
    for (card, real) in truth.cards.iter().enumerate().filter(|_| !brief) {
        let Some(real) = real else { continue };
        let died = || played.iter().filter_map(|r| *r.cards.get(card)?);
        println!(
            "    card {card} gone {:>21.1} s | {:>4.1} s in {:.0}%",
            seconds(*real),
            mean(died()),
            died().count() as f32 / played.len() as f32 * 100.0
        );
    }
    for (card, seen) in truth.health.iter().enumerate().filter(|_| !brief) {
        let told = seen.iter().step_by(4).map(|&(at, real)| {
            let then = |r: &Run| {
                let all = r.health.get((at.max(0) / LOOK) as usize);
                all.and_then(|all| all.get(card)).copied().unwrap_or(0.0)
            };
            format!(
                "{:.0}:{real:.0}|{:.0}",
                seconds(at),
                mean(played.iter().map(then))
            )
        });
        let told: Vec<_> = told.collect();
        if !told.is_empty() {
            println!("    card {card} health {}", told.join(" "));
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
    for r in played {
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
    let mut real: Vec<f32> = truth.destroyed.iter().map(|d| seconds(d.0)).collect();
    real.sort_by(f32::total_cmp);
    // Those that never get that far count as their end.
    let late = |r: &Run, n: usize| {
        let mut fell: Vec<f32> = ids.iter().filter_map(|&id| r.fell[id]).collect();
        fell.sort_by(f32::total_cmp);
        fell.get(n).unwrap_or(&r.end) - real[n]
    };
    let middle = |n: usize| {
        let mut all: Vec<f32> = played.iter().map(|r| late(r, n)).collect();
        all.sort_by(f32::total_cmp);
        all[all.len() / 2]
    };
    // What was read in between counts for itself. Once a run is over, nobody is left.
    let shown = truth.health.iter().enumerate().flat_map(|(card, seen)| {
        seen.iter().flat_map(move |&(at, real)| {
            played.iter().map(move |r| {
                let then = r.health.get((at.max(0) / LOOK) as usize);
                let there = then.and_then(|all| all.get(card));
                (there.copied().unwrap_or(0.0) - real).abs()
            })
        })
    });
    Errors {
        health: mean(shown),
        stars: mean(played.iter().map(|r| (stars_of(r) - real_stars).abs())),
        half: real.len().checked_sub(1).map_or(0.0, |n| middle(n / 2)),
        last: real.len().checked_sub(1).map_or(0.0, middle),
        percent: mean(played.iter().map(|r| (percent(r) - real_percent).abs())),
        loot: mean(played.iter().map(|r| {
            ((r.loot.gold - gold).abs() + (r.loot.elixir - elixir).abs()) / offered * 100.0
        })),
        curve: mean(played.iter().map(gap)),
        end: mean(played.iter().map(|r| (r.end - real_end).abs())),
        times: mean(off.into_iter()),
        chance: mean(among.into_iter()),
        set: mean(played.iter().map(differs)),
        order: mean(pairs.into_iter()) * 100.0,
    }
}

/// All recordings, then a table of the mean absolute errors.
pub fn compare(data: &GameData, folders: &[&str], runs: u64, brief: bool) -> Result<(), Fail> {
    let mut all = Vec::new();
    for folder in folders {
        all.extend(recording(data, folder, runs, brief)?);
    }
    println!(
        "\nmean errors           percent  loot %  loot over time %  length s  fall s  by chance  wrong buildings  wrong order %  half s  last s  health %  stars"
    );
    let line = |name: &str, e: &Errors| {
        println!(
            "{name:20} {:8.1} {:7.1} {:17.1} {:9.1} {:7.1} {:10.1} {:16.1} {:14.0} {:+7.1} {:+7.1} {:9.1} {:6.1}",
            e.percent,
            e.loot,
            e.curve,
            e.end,
            e.times,
            e.chance,
            e.set,
            e.order,
            e.half,
            e.last,
            e.health,
            e.stars,
        );
    };
    for (name, e) in &all {
        line(name, e);
    }
    let of = |f: fn(&Errors) -> f32| mean(all.iter().map(|(_, e)| f(e)));
    let total = Errors {
        percent: of(|e| e.percent),
        loot: of(|e| e.loot),
        curve: of(|e| e.curve),
        end: of(|e| e.end),
        times: of(|e| e.times),
        chance: of(|e| e.chance),
        set: of(|e| e.set),
        order: of(|e| e.order),
        half: of(|e| e.half.abs()),
        last: of(|e| e.last.abs()),
        health: of(|e| e.health),
        stars: of(|e| e.stars),
    };
    line("all", &total);
    Ok(())
}
