//! Runs attacks from JSON files. See docs/battle.md.

mod compare;
mod probes;

use std::path::{Path, PathBuf};
use std::time::Instant;

use coc_battle::{
    Action, Army, Base, Battle, BuilderArmy, BuilderBase, BuilderBattle, GameData, Hero, Loot,
    Placed, Plan, Replay, Squad, Timed, TimedMove,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const HELP: &str = "coc-battle run SCENARIO [--seed N] [--replay FILE]   play it, write a replay for viewer.html
                                                     the Builder Base writes FILE for each village
coc-battle bench SCENARIO... [--runs N]              attacks per second on one core
coc-battle example BASE OUT [--army NAME]            a scenario from a scouted base, with troops all around it
                                                     armies: farm, giants, balloons, dragons, heroes
coc-battle compare RECORDING... [--runs N] [--brief] real attacks against simulated ones,
                                                     after training/recording.py
coc-battle probes RECORDING... [--runs N] [--brief]  single troops one by one, after training/probes.py
coc-battle list TABLE                                names and levels in a table, like characters
The game's tables are in $CASTELLAN_DATA/assets/tables/logic, `data` is the default.";

type Fail = Box<dyn std::error::Error>;

#[derive(Serialize, Deserialize)]
struct Scenario {
    base: Base,
    army: Army,
    plan: Plan,
}

/// The same in the Builder Base, whose base has "villages".
#[derive(Serialize, Deserialize)]
struct BuilderScenario {
    base: BuilderBase,
    army: BuilderArmy,
    #[serde(default)]
    plan: Vec<TimedMove>,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Fail> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut option = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.remove(at);
        (at < args.len()).then(|| args.remove(at))
    };
    let seed: u64 = option("--seed").map_or(Ok(1), |s| s.parse())?;
    let runs: Option<u64> = option("--runs").map(|s| s.parse()).transpose()?;
    let replay = option("--replay");
    let army = option("--army").unwrap_or("farm".into());
    let brief = args.iter().position(|a| a == "--brief");
    let brief = brief.map(|at| args.remove(at)).is_some();
    let dir = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let data = || GameData::load(&dir.join("assets/tables/logic"));
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["run", file] => {
            let out = replay.map_or(dir.join("sim/battle.js"), PathBuf::from);
            let json = json(file)?;
            if json["base"]["villages"].is_null() {
                let s: Scenario = parse(file, json)?;
                let (outcome, film) = Battle::record(&data()?, &s.base, &s.army, &s.plan, seed)?;
                println!("{}", serde_json::to_string_pretty(&outcome)?);
                save(&out, &film)?;
            } else {
                let s: BuilderScenario = parse(file, json)?;
                let (outcome, films) =
                    BuilderBattle::record(&data()?, &s.base, &s.army, &s.plan, seed)?;
                println!("{}", serde_json::to_string_pretty(&outcome)?);
                save(&out, &films[0])?;
                if let Some(second) = films.get(1) {
                    let name = out.file_stem().and_then(|name| name.to_str());
                    let end = out.extension().and_then(|end| end.to_str());
                    let name = format!("{}-2.{}", name.unwrap_or("battle"), end.unwrap_or("json"));
                    save(&out.with_file_name(name), second)?;
                }
            }
        }
        ["bench", ref files @ ..] if !files.is_empty() => {
            let data = data()?;
            for file in files {
                bench(&data, file, runs.unwrap_or(500))?;
            }
        }
        ["compare", ref folders @ ..] if !folders.is_empty() => {
            compare::compare(&data()?, folders, runs.unwrap_or(40), brief)?;
        }
        ["probes", ref folders @ ..] if !folders.is_empty() => {
            probes::compare(&data()?, folders, runs.unwrap_or(20), brief)?;
        }
        ["example", base, out] => {
            let scenario = example(&data()?, Path::new(base), &army)?;
            std::fs::write(out, serde_json::to_string_pretty(&scenario)?)?;
        }
        ["list", table] if GameData::FILES.contains(&table) => {
            let data = data()?;
            for name in data.names(table) {
                println!("{name}: {}", data.levels(table, name));
            }
        }
        _ => println!("{HELP}"),
    }
    Ok(())
}

fn json(file: &str) -> Result<Value, Fail> {
    let text = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    parse(file, serde_json::from_slice(&text)?)
}

fn parse<T: serde::de::DeserializeOwned>(file: &str, json: Value) -> Result<T, Fail> {
    Ok(serde_json::from_value(json).map_err(|e| format!("{file}: {e}"))?)
}

fn read(file: &str) -> Result<Scenario, Fail> {
    parse(file, json(file)?)
}

fn save(out: &Path, film: &Replay) -> Result<(), Fail> {
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string(film)?;
    // A script can be loaded by a page without a server.
    let script = out.extension().is_some_and(|e| e == "js");
    let text = if script {
        format!("window.REPLAY={json};")
    } else {
        json
    };
    std::fs::write(out, text)?;
    eprintln!("replay: {}", out.display());
    Ok(())
}

fn bench(data: &GameData, file: &str, runs: u64) -> Result<(), Fail> {
    let s = read(file)?;
    Battle::run(data, &s.base, &s.army, &s.plan, 0)?;
    let start = Instant::now();
    let (mut percent, mut stars, mut time) = (0, 0, 0);
    for seed in 0..runs {
        let o = Battle::run(data, &s.base, &s.army, &s.plan, seed)?;
        percent += o.percent;
        stars += o.stars;
        time += o.time / 1000;
    }
    let (n, took) = (runs as f32, start.elapsed().as_secs_f32());
    println!(
        "{file}: {:.0} attacks/s, on average {:.0}%, {:.1} stars, {:.0} s",
        n / took,
        percent as f32 / n,
        stars as f32 / n,
        time as f32 / n,
    );
    Ok(())
}

/// Reads a scouted base (`data/testset/truth`), whose tiles count from anywhere,
/// or a list of `{type, level, x, y}`, and surrounds it with troops.
fn example(data: &GameData, file: &Path, army: &str) -> Result<Scenario, Fail> {
    let json: Value = serde_json::from_slice(&std::fs::read(file)?)?;
    let list = json["buildings"].as_array().ok_or("no buildings")?;
    let tile =
        |b: &Value, new: &str, old: &str| b[new].as_i64().or(b[old].as_i64()).unwrap_or(0) as i32;
    let scouted = list.iter().any(|b| b["x"].is_null());
    let mut buildings: Vec<Placed> = list
        .iter()
        .map(|b| Placed {
            name: b["type"].as_str().unwrap_or("").into(),
            level: b["level"].as_u64().map(|l| l as u32),
            x: tile(b, "x", "a"),
            y: tile(b, "y", "b"),
            ..Placed::default()
        })
        .collect();
    if scouted {
        let middle =
            |v: Vec<i32>| (v.iter().min().unwrap_or(&0) + v.iter().max().unwrap_or(&0)) / 2;
        let mx = middle(buildings.iter().map(|b| b.x).collect());
        let my = middle(buildings.iter().map(|b| b.y).collect());
        for b in &mut buildings {
            b.x += 21 - mx;
            b.y += 21 - my;
        }
    }
    let base = Base {
        buildings,
        loot: Loot {
            gold: 100_000.0,
            elixir: 100_000.0,
            dark: 0.0,
        },
        ..Base::default()
    };
    let squad = |name: &str, level, count| Squad {
        name: name.into(),
        level,
        count,
    };
    let mut kit = Army::default();
    match army {
        "farm" => {
            kit.troops = vec![
                squad("Giant", 3, 8),
                squad("Wall Breaker", 3, 4),
                squad("Barbarian", 4, 40),
                squad("Archer", 4, 40),
                squad("Goblin", 4, 20),
            ]
        }
        "giants" => {
            kit.troops = vec![
                squad("Giant", 5, 20),
                squad("Wall Breaker", 4, 8),
                squad("Wizard", 4, 10),
                squad("Healer", 2, 2),
            ];
            kit.spells = vec![squad("Healing", 3, 1), squad("Rage", 3, 1)];
        }
        "balloons" => {
            kit.troops = vec![squad("Balloon", 5, 30), squad("Minion", 3, 20)];
            kit.spells = vec![squad("Rage", 4, 2)];
        }
        "dragons" => {
            kit.troops = vec![squad("Dragon", 4, 9), squad("Balloon", 6, 6)];
            kit.spells = vec![squad("Lightning", 6, 6), squad("Rage", 5, 2)];
        }
        "heroes" => {
            kit.troops = vec![
                squad("PEKKA", 5, 4),
                squad("Wizard", 7, 12),
                squad("Healer", 4, 4),
                squad("Bowler", 3, 10),
            ];
            kit.spells = vec![squad("Rage", 5, 2), squad("Freeze", 4, 2)];
            let hero = |name: &str, level| Hero {
                name: name.into(),
                level,
                items: None,
                pet: None,
            };
            kit.heroes = vec![
                hero("Barbarian King", 40),
                hero("Archer Queen", 40),
                hero("Grand Warden", 20),
            ];
        }
        _ => return Err(format!("no army {army}").into()),
    }
    let battle = Battle::new(data, &base, &kit, 0)?;
    // Spots right outside the no-deploy zone, one per direction.
    let spots: Vec<[f32; 2]> = (0..36)
        .filter_map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 36.0).sin_cos();
            let at = |r: f32| [22.0 + cos * r, 22.0 + sin * r];
            let edge = (0..320).rev().map(|r| r as f32 / 10.0).find(|r| {
                let [x, y] = at(*r);
                (-3.0..47.0).contains(&x)
                    && (-3.0..47.0).contains(&y)
                    && battle.can_deploy([x, y]).is_err()
            });
            Some(at(edge? + 0.6))
        })
        .collect();
    let mut plan = Vec::new();
    let mut at = 0;
    let mut deploy = |unit: &str, count: u32, side: Option<usize>, plan: &mut Vec<Timed>| {
        for n in 0..count as usize {
            let spot = side.map_or(n * 7 % spots.len(), |s| (s + n % 5) % spots.len());
            let [x, y] = spots[spot];
            plan.push(Timed {
                at,
                action: Action::Deploy {
                    unit: unit.into(),
                    x,
                    y,
                    count: 1,
                },
            });
            at += 150;
        }
        at += 1000;
    };
    for s in &kit.troops {
        deploy(&s.name, s.count, (army != "farm").then_some(0), &mut plan);
    }
    for h in &kit.heroes {
        deploy(&h.name, 1, Some(0), &mut plan);
        plan.push(Timed {
            at: 45_000,
            action: Action::Ability {
                unit: h.name.clone(),
            },
        });
    }
    let mut casts = 0.0;
    for s in &kit.spells {
        for _ in 0..s.count {
            casts += 1.0;
            let x = 36.0 - 3.0 * casts;
            plan.push(Timed {
                at: 12_000 + casts as i32 * 5000,
                action: Action::Spell {
                    spell: s.name.clone(),
                    x,
                    y: 22.0,
                },
            });
        }
    }
    Ok(Scenario {
        base,
        army: kit,
        plan: Plan(plan),
    })
}
