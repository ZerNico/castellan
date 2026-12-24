//! Measures every troop and every defense by itself, as tab separated lines, to
//! compare them with the tables and with what's known.
//!
//!     cargo run --release -p coc-battle --example audit
use std::path::Path;

use coc_battle::{Action, Army, Base, Battle, GameData, Hero, Placed, Squad};

fn squad(name: &str, level: u32, count: u32) -> Squad {
    Squad {
        name: name.into(),
        level,
        count,
    }
}
fn at(name: &str, level: u32, x: i32, y: i32) -> Placed {
    Placed {
        name: name.into(),
        level: Some(level),
        x,
        y,
        ..Placed::default()
    }
}

fn main() {
    let dir = std::env::var("CASTELLAN_DATA").unwrap_or("data".into());
    let data = GameData::load(&Path::new(&dir).join("assets/tables/logic")).unwrap();
    let top = |t: &str, n: &str| data.levels(t, n);
    let store = "Gold Storage";
    // Troops against nine storages side by side.
    let block: Vec<Placed> = (0..9)
        .map(|i| {
            at(
                store,
                top("buildings", store),
                20 + 3 * (i % 3),
                20 + 3 * (i / 3),
            )
        })
        .collect();
    for table in ["characters", "heroes", "pets"] {
        for name in data.names(table) {
            let level = top(table, name);
            let mut army = Army {
                troops: vec![squad(name, level, 1)],
                ..Army::default()
            };
            if table == "heroes" {
                army = Army {
                    heroes: vec![Hero {
                        name: name.into(),
                        level,
                        items: Some(vec![]),
                        pet: None,
                    }],
                    ..Army::default()
                };
            }
            if table == "pets" {
                continue;
            }
            let base = Base {
                buildings: block.clone(),
                ..Base::default()
            };
            let mut battle = match Battle::new(&data, &base, &army, 1) {
                Ok(b) => b,
                Err(_) => {
                    let army = Army {
                        siege: vec![squad(name, level, 1)],
                        ..Army::default()
                    };
                    match Battle::new(&data, &base, &army, 1) {
                        Ok(b) => b,
                        Err(e) => {
                            println!("X\t{name}\t{e}");
                            continue;
                        }
                    }
                }
            };
            if battle
                .act(&Action::Deploy {
                    unit: name.into(),
                    x: 17.5,
                    y: 24.5,
                    count: 1,
                })
                .is_err()
            {
                println!("X\t{name}\tcan't land");
                continue;
            }
            let mut last = vec![1.0f32; 9];
            let (mut first, mut events) = (None, Vec::new());
            while battle.time() < 30_000 && !battle.over() {
                battle.step();
                let mut now = vec![0.0f32; 9];
                for b in battle.state().buildings {
                    now[b.id] = b.health;
                }
                let hit: Vec<(usize, f32)> = (0..9)
                    .filter(|&i| last[i] - now[i] > 1e-6)
                    .map(|i| (i, last[i] - now[i]))
                    .collect();
                if !hit.is_empty() {
                    first.get_or_insert(battle.time());
                    events.push((battle.time(), hit));
                }
                last = now;
            }
            let lost: Vec<String> = last.iter().map(|h| format!("{:.4}", 1.0 - h)).collect();
            let head: Vec<String> = events
                .iter()
                .take(14)
                .map(|(t, h)| {
                    format!(
                        "{t}:{}",
                        h.iter()
                            .map(|(i, d)| format!("{i}={d:.5}"))
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                })
                .collect();
            println!(
                "T\t{name}\t{level}\t{}\t{}\t{}\t{}\t{}",
                first.unwrap_or(-1),
                battle.time(),
                lost.join(" "),
                head.join(" "),
                battle.outcome().warnings.join("; ")
            );
        }
    }
    // Defenses against eight ground or air units that stay alive for long.
    let crafted = data.names("seasonal_defense_archetypes");
    for name in data
        .names("buildings")
        .into_iter()
        .chain(crafted.iter().copied())
    {
        if name.starts_with("BB ") {
            continue;
        }
        let level = if crafted.contains(&name) {
            10
        } else {
            top("buildings", name)
        };
        for alt in [false, true] {
            for (unit, n) in [("Golem", 6), ("Lava Hound", 6)] {
                let gun = Placed {
                    alt,
                    ..at(name, level, 20, 20)
                };
                let far = at(store, top("buildings", store), 38, 38);
                let base = Base {
                    buildings: vec![gun, far],
                    ..Base::default()
                };
                let army = Army {
                    troops: vec![squad(unit, top("characters", unit), n)],
                    ..Army::default()
                };
                let Ok(mut battle) = Battle::new(&data, &base, &army, 1) else {
                    continue;
                };
                for i in 0..n {
                    let _ = battle.act(&Action::Deploy {
                        unit: unit.into(),
                        x: 15.5,
                        y: 18.5 + i as f32,
                        count: 1,
                    });
                }
                let mut last: Vec<f32> = vec![1.0; 64];
                let mut events = Vec::new();
                while battle.time() < 15_000 && !battle.over() {
                    battle.step();
                    let mut hit = Vec::new();
                    for u in battle
                        .state()
                        .units
                        .iter()
                        .filter(|u| u.name == unit && u.id < 64)
                    {
                        if last[u.id] - u.health > 1e-6 {
                            hit.push((u.id, last[u.id] - u.health));
                        }
                        last[u.id] = u.health;
                    }
                    if !hit.is_empty() {
                        events.push((battle.time(), hit));
                    }
                }
                if events.is_empty() {
                    continue;
                }
                let head: Vec<String> = events
                    .iter()
                    .take(400)
                    .map(|(t, h)| {
                        format!(
                            "{t}:{}",
                            h.iter()
                                .map(|(i, d)| format!("{i}={d:.5}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    })
                    .collect();
                println!(
                    "D\t{name}\t{level}\t{}\t{unit}\t{}\t{}",
                    if alt { "alt" } else { "main" },
                    head.join(" "),
                    battle.outcome().warnings.join("; ")
                );
            }
        }
    }
}
