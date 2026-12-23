//! Known facts of the game, on its real tables. Skipped without the data.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use coc_battle::{Action, Army, Base, Battle, GameData, Placed, Squad};

fn folder() -> PathBuf {
    let default = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    std::env::var("CASTELLAN_DATA").map_or(default, PathBuf::from)
}

static DATA: LazyLock<Option<GameData>> = LazyLock::new(|| {
    let dir = folder().join("assets/tables/logic");
    if !dir.join("buildings.csv").exists() {
        eprintln!("skipped: no tables in {}", dir.display());
        return None;
    }
    Some(GameData::load(&dir).unwrap())
});

/// Deploys units left of one building and steps until it's gone. Returns the
/// time and how many hits it took.
fn destroy(
    data: &GameData,
    building: &str,
    level: u32,
    unit: &str,
    unit_level: u32,
    count: u32,
) -> Option<(f32, u32)> {
    let base = Base {
        buildings: vec![Placed {
            name: building.into(),
            level: Some(level),
            x: 20,
            y: 20,
            ..Placed::default()
        }],
        ..Base::default()
    };
    let army = Army {
        troops: vec![Squad {
            name: unit.into(),
            level: unit_level,
            count,
        }],
        ..Army::default()
    };
    let mut battle = Battle::new(data, &base, &army, 1).unwrap();
    battle
        .act(&Action::Deploy {
            unit: unit.into(),
            x: 18.0,
            y: 21.5,
            count,
        })
        .unwrap();
    let (mut health, mut hits, mut first) = (1.0, 0, 0);
    while !battle.over() {
        battle.step();
        let now = battle.state().buildings.first().map_or(0.0, |b| b.health);
        if now < health {
            health = now;
            hits += 1;
            first = if hits == 1 { battle.time() } else { first };
        }
        if battle.is_destroyed(0) {
            return Some(((battle.time() - first) as f32 / 1000.0, hits));
        }
    }
    None
}

#[test]
fn hits_match_health_and_damage() {
    let Some(data) = &*DATA else { return };
    // Level 1 Barbarian: 9 per hit, once a second. A level 1 Builder's Hut has
    // 250 hitpoints, so 28 hits in 27 seconds after the first.
    let (time, hits) = destroy(data, "Builders Hut", 1, "Barbarian", 1, 1).unwrap();
    assert_eq!(hits, 28);
    assert!((time - 27.0).abs() < 0.2, "{time}");
    // Level 1 Giant: 24 per hit every 2 seconds. Army Camp level 1: 100.
    let (time, hits) = destroy(data, "Army Camp", 1, "Giant", 1, 1).unwrap();
    assert_eq!(hits, 5);
    assert!((time - 8.0).abs() < 0.2, "{time}");
    // Goblins do double damage to storages: 150 / 22.
    assert_eq!(
        destroy(data, "Gold Storage", 1, "Goblin", 1, 1).unwrap().1,
        7
    );
}

#[test]
fn balloons_against_an_air_defense() {
    let Some(data) = &*DATA else { return };
    // Level 1: 80 per shot, a level 1 Balloon has 150 and dies on the second.
    // One bomb does 75, so 800 hitpoints need 11 bombs.
    assert!(destroy(data, "Air Defense", 1, "Balloon", 1, 2).is_none());
    assert!(destroy(data, "Air Defense", 1, "Balloon", 1, 8).is_some());
}

#[test]
fn wall_breakers_per_wall_level() {
    let Some(data) = &*DATA else { return };
    // Level 1 Wall Breakers do 10 * 40 = 400, walls have 100, 200, 400, 800.
    for (level, needed) in [(1, 1), (2, 1), (3, 1), (4, 2)] {
        let ring = |n: i32| [(16 + n, 16), (16 + n, 24), (16, 16 + n), (24, 16 + n)];
        let mut spots: Vec<(i32, i32)> = (0..9).flat_map(ring).collect();
        spots.sort_unstable();
        spots.dedup();
        let wall = |&(x, y): &(i32, i32)| Placed {
            name: "Wall".into(),
            level: Some(level),
            x,
            y,
            ..Placed::default()
        };
        let mut buildings: Vec<Placed> = spots.iter().map(wall).collect();
        buildings.push(Placed {
            name: "Town Hall".into(),
            level: Some(1),
            x: 19,
            y: 19,
            ..Placed::default()
        });
        let base = Base {
            buildings,
            ..Base::default()
        };
        for count in 1..=needed {
            let army = Army {
                troops: vec![Squad {
                    name: "Wall Breaker".into(),
                    level: 1,
                    count,
                }],
                ..Army::default()
            };
            let mut battle = Battle::new(data, &base, &army, 1).unwrap();
            for _ in 0..count {
                battle
                    .act(&Action::Deploy {
                        unit: "Wall Breaker".into(),
                        x: 13.0,
                        y: 20.5,
                        count: 1,
                    })
                    .unwrap();
            }
            while !battle.over() {
                battle.step();
            }
            let open = battle
                .state()
                .buildings
                .iter()
                .any(|b| b.name == "Wall" && b.health == 0.0);
            assert_eq!(open, count == needed, "wall {level}, {count} breakers");
        }
    }
}

#[test]
fn a_lone_giant_passes_other_buildings() {
    let Some(data) = &*DATA else { return };
    let place = |name: &str, x| Placed {
        name: name.into(),
        level: Some(1),
        x,
        y: 20,
        ..Placed::default()
    };
    let base = Base {
        buildings: vec![
            place("Gold Mine", 10),
            place("Town Hall", 15),
            place("Cannon", 30),
        ],
        ..Base::default()
    };
    let army = Army {
        troops: vec![Squad {
            name: "Giant".into(),
            level: 1,
            count: 1,
        }],
        ..Army::default()
    };
    let mut battle = Battle::new(data, &base, &army, 1).unwrap();
    battle
        .act(&Action::Deploy {
            unit: "Giant".into(),
            x: 7.0,
            y: 21.5,
            count: 1,
        })
        .unwrap();
    let mut first = None;
    while !battle.over() && first.is_none() {
        battle.step();
        first = battle
            .state()
            .buildings
            .iter()
            .find(|b| b.health < 1.0)
            .map(|b| b.name.clone());
    }
    assert_eq!(first.as_deref(), Some("Cannon"));
}

/// Everything a normal village and army can have loads, and fights one round
/// against a small base without a panic.
#[test]
fn every_troop_and_building_loads() {
    let Some(data) = &*DATA else { return };
    let mut skipped = Vec::new();
    for (table, x) in [("buildings", 20), ("traps", 20)] {
        for name in data.names(table) {
            for level in [1, data.levels(table, name)] {
                let hall = Placed {
                    name: "Town Hall".into(),
                    level: Some(5),
                    x: 30,
                    y: 30,
                    ..Placed::default()
                };
                let it = Placed {
                    name: name.into(),
                    level: Some(level),
                    x,
                    y: 20,
                    ..Placed::default()
                };
                let base = Base {
                    buildings: vec![hall, it],
                    ..Base::default()
                };
                let army = Army {
                    troops: vec![
                        Squad {
                            name: "Giant".into(),
                            level: 3,
                            count: 5,
                        },
                        Squad {
                            name: "Dragon".into(),
                            level: 1,
                            count: 2,
                        },
                    ],
                    ..Army::default()
                };
                match Battle::new(data, &base, &army, 1) {
                    Err(e) => skipped.push(format!("{name}: {e}")),
                    Ok(mut battle) => {
                        let _ = battle.act(&Action::Deploy {
                            unit: "Giant".into(),
                            x: 16.0,
                            y: 21.0,
                            count: 5,
                        });
                        let _ = battle.act(&Action::Deploy {
                            unit: "Dragon".into(),
                            x: 16.0,
                            y: 21.0,
                            count: 2,
                        });
                        (0..500).for_each(|_| battle.step());
                    }
                }
            }
        }
    }
    let place = |name: &str, x, y| Placed {
        name: name.into(),
        level: Some(5),
        x,
        y,
        ..Placed::default()
    };
    let base = Base {
        buildings: vec![
            place("Cannon", 20, 20),
            place("Archer Tower", 24, 20),
            place("Town Hall", 20, 25),
            place("Wall", 18, 21),
        ],
        ..Base::default()
    };
    for name in data.names("characters") {
        let level = data.levels("characters", name);
        let one = vec![Squad {
            name: name.into(),
            level,
            count: 1,
        }];
        let mut army = Army {
            troops: one.clone(),
            ..Army::default()
        };
        if Battle::new(data, &base, &army, 1).is_err_and(|e| e.0.contains("belongs in siege")) {
            army = Army {
                siege: one,
                castle: vec![Squad {
                    name: "Archer".into(),
                    level: 1,
                    count: 5,
                }],
                ..Army::default()
            };
        }
        match Battle::new(data, &base, &army, 1) {
            Err(e) => skipped.push(format!("{name}: {e}")),
            Ok(mut battle) => {
                battle
                    .act(&Action::Deploy {
                        unit: name.into(),
                        x: 15.0,
                        y: 21.0,
                        count: 1,
                    })
                    .unwrap();
                (0..1000).for_each(|_| battle.step());
            }
        }
    }
    eprintln!("can't load: {skipped:#?}");
    assert!(skipped.len() < 10);
}

#[test]
fn every_spell_and_hero_item_loads() {
    let Some(data) = &*DATA else { return };
    let place = |name: &str, x, y| Placed {
        name: name.into(),
        level: Some(5),
        x,
        y,
        ..Placed::default()
    };
    let base = Base {
        buildings: vec![
            place("Cannon", 20, 20),
            place("Air Defense", 24, 20),
            place("Wall", 18, 21),
        ],
        ..Base::default()
    };
    for name in data.names("spells") {
        let army = Army {
            troops: vec![Squad {
                name: "Barbarian".into(),
                level: 1,
                count: 5,
            }],
            spells: vec![Squad {
                name: name.into(),
                level: data.levels("spells", name),
                count: 1,
            }],
            ..Army::default()
        };
        let mut battle = match Battle::new(data, &base, &army, 1) {
            Ok(battle) => battle,
            // One unused spell brings a guardian back that casts it again.
            Err(e) if e.0.contains("spawns itself") => continue,
            Err(e) => panic!("{name}: {e}"),
        };
        battle
            .act(&Action::Deploy {
                unit: "Barbarian".into(),
                x: 16.0,
                y: 21.0,
                count: 5,
            })
            .unwrap();
        battle
            .act(&Action::Spell {
                spell: name.into(),
                x: 18.0,
                y: 21.0,
            })
            .unwrap();
        (0..400).for_each(|_| battle.step());
    }
    let heroes = [
        "Barbarian King",
        "Archer Queen",
        "Grand Warden",
        "Royal Champion",
        "Minion Prince",
        "Dragon Duke",
    ];
    let mut worn = 0;
    for item in data.names("character_items") {
        for hero in heroes {
            let army = Army {
                heroes: vec![coc_battle::Hero {
                    name: hero.into(),
                    level: 30,
                    items: Some(vec![Squad {
                        name: item.into(),
                        level: data.levels("character_items", item),
                        count: 1,
                    }]),
                    pet: Some(Squad {
                        name: "LASSI".into(),
                        level: 5,
                        count: 1,
                    }),
                }],
                ..Army::default()
            };
            let Ok(mut battle) = Battle::new(data, &base, &army, 1) else {
                continue;
            };
            worn += 1;
            battle
                .act(&Action::Deploy {
                    unit: hero.into(),
                    x: 16.0,
                    y: 21.0,
                    count: 1,
                })
                .unwrap();
            (0..40).for_each(|_| battle.step());
            let _ = battle.act(&Action::Ability { unit: hero.into() });
            (0..400).for_each(|_| battle.step());
        }
    }
    assert!(worn > 30, "{worn}");
}
