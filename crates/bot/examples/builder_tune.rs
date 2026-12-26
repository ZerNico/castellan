//! Plays scripts for the Builder Base in the simulator against bases of recorded battles, as
//! `training/builder.py` reads them, to compare them:
//!
//!     builder_tune PLANS.json FOLDER [SEEDS]
//!
//! Plans are like those of `builder_drill`, with `levels` for the hero and each troop. Every first
//! village is followed by one of the second ones.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use coc_battle::{Base, BuilderArmy, BuilderBase, Camp, GameData};
use coc_bot::known;
use coc_bot::trial::builder::{Tables, play};
use serde_json::Value;

type Failure = Box<dyn std::error::Error + Send + Sync>;

const THREADS: usize = 4;
/// Of eight places these many are reinforcements.
const MORE: usize = 2;

/// First and second villages.
fn bases(folder: &Path) -> Result<[Vec<Base>; 2], Failure> {
    let mut all = [Vec::new(), Vec::new()];
    let mut folders: Vec<PathBuf> = std::fs::read_dir(folder)?
        .flatten()
        .map(|one| one.path())
        .collect();
    folders.sort();
    for folder in folders {
        let Ok(text) = std::fs::read(folder.join("sim.json")) else {
            continue;
        };
        let read: Value = serde_json::from_slice(&text)?;
        let base: BuilderBase = serde_json::from_value(read["base"].clone())?;
        for village in base.villages {
            let second = village
                .buildings
                .iter()
                .any(|b| b.name == "BB OTTOs Outpost");
            all[usize::from(second)].push(village);
        }
    }
    Ok(all)
}

fn army(plan: &Value) -> Result<BuilderArmy, Failure> {
    let level = |name: &str| plan["levels"][name].as_u64().unwrap_or(18) as u32;
    let camp = |name: &str| Camp {
        name: name.into(),
        level: level(name),
    };
    let troops = plan["troops"].as_array().ok_or("no troops")?;
    let names: Vec<&str> = troops.iter().filter_map(Value::as_str).collect();
    let last = names.last().ok_or("no troops")?;
    let mut camps: Vec<Camp> = (0..8).map(|i| camp(names.get(i).unwrap_or(last))).collect();
    let reinforcements = camps.split_off(camps.len() - MORE);
    Ok(BuilderArmy {
        hero: Some(camp(plan["hero"].as_str().ok_or("no hero")?)),
        camps,
        reinforcements,
        other_hero: plan["other"].as_str().map(camp),
        healing_hut: 2,
        ..BuilderArmy::default()
    })
}

fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [plans, folder, ..] = &args[..] else {
        return Err("builder_tune PLANS.json FOLDER [SEEDS]".into());
    };
    let seeds: usize = args.get(2).map_or(Ok(3), |seeds| seeds.parse())?;
    let plans: Vec<Value> = serde_json::from_slice(&std::fs::read(plans)?)?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let assets = data.join("assets");
    let game = GameData::load(&assets.join("tables/logic"))?;
    let (facts, abilities) = (known::building_facts(&assets)?, known::abilities(&assets)?);
    let walks = known::walks(&assets)?;
    let [first, second] = bases(Path::new(folder))?;
    println!("{} first and {} second villages", first.len(), second.len());
    for plan in &plans {
        let army = army(plan)?;
        let script = match plan["script"].as_str() {
            Some(file) => std::fs::read_to_string(file)?,
            None => String::new(),
        };
        let next = AtomicUsize::new(0);
        let results = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..THREADS {
                scope.spawn(|| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .expect("a runtime");
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= first.len() * seeds {
                            break;
                        }
                        let at = i % first.len();
                        let mut villages = vec![first[at].clone()];
                        villages.extend(second.get(i % second.len().max(1)).cloned());
                        let base = BuilderBase { villages };
                        let tables = Tables {
                            facts: &facts,
                            walks: &walks,
                            abilities: &abilities,
                        };
                        let trial = play(&game, tables, &script, &base, &army, i as u64 + 1);
                        let done = runtime.block_on(trial);
                        results.lock().expect("no panic").push(done);
                    }
                });
            }
        });
        let results = results.into_inner()?;
        let (mut percent, mut stars, mut there, mut problem) = (0, 0, 0, None);
        for result in &results {
            match result {
                Ok(trial) => {
                    percent += trial.percent;
                    stars += trial.stars;
                    there += usize::from(trial.percent >= 100);
                    problem = problem.or(trial.problem.clone());
                }
                Err(e) => problem = Some(e.to_string()),
            }
        }
        let n = results.len() as f64;
        println!(
            "{:6.1}%  {:.2} stars  second village {:3.0}%  {}  {} {}",
            f64::from(percent) / n,
            f64::from(stars) / n,
            100.0 * there as f64 / n,
            plan["name"].as_str().unwrap_or("?"),
            plan["script"]
                .as_str()
                .map_or("no script", |f| f.rsplit('/').next().unwrap_or(f)),
            problem.map(|p| format!("({p})")).unwrap_or_default(),
        );
    }
    Ok(())
}
