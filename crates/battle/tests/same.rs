//! Attacks on home villages play exactly as before. If a rule for them changes on
//! purpose, take over the numbers this prints.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use coc_battle::{Action, Army, Base, Battle, GameData, Guard, Hero, Placed, Squad};
use serde::Deserialize;

/// The tables the numbers below belong to. With others the test is skipped.
const TABLES: u64 = 0x589d_0322_ea1c_f080;
/// One for each base, over all armies and seeds.
const PLAYED: [u64; 7] = [
    0x268e_cd7e_2474_5e68,
    0x63bf_8efd_a69f_e478,
    0x5fa5_6cc9_6c5d_8c74,
    0x2e5b_57d9_f9da_cb05,
    0xcc27_1bf8_e8fc_85f3,
    0x7faf_d490_ba2d_aff6,
    0xd3b0_76c2_2097_38b4,
];

const SEEDS: u64 = 2;

#[derive(Deserialize)]
struct Made {
    town_hall: u32,
    castle: Vec<(String, u32)>,
    heroes: Vec<(String, i32, i32)>,
    buildings: BTreeMap<String, Vec<(u32, i32, i32)>>,
}

/// FNV-1a
fn mix(hash: u64, bytes: &[u8]) -> u64 {
    let step = |hash: u64, byte: &u8| (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
    bytes.iter().fold(hash, step)
}

fn base(made: &Made) -> Base {
    let guard = |(name, x, y): &(String, i32, i32)| Guard {
        name: name.clone(),
        level: 10,
        x: *x as f32 + 0.5,
        y: *y as f32 + 0.5,
    };
    let castle = made.castle.iter().map(|(name, count)| squad(name, *count));
    let buildings = made.buildings.iter().flat_map(|(name, all)| {
        all.iter().map(|&(level, x, y)| Placed {
            name: name.clone(),
            level: Some(level),
            x,
            y,
            ..Placed::default()
        })
    });
    Base {
        buildings: buildings.collect(),
        castle: castle.collect(),
        heroes: made.heroes.iter().map(guard).collect(),
        ..Base::default()
    }
}

fn squad(name: &str, count: u32) -> Squad {
    Squad {
        name: name.into(),
        level: 3,
        count,
    }
}

fn armies() -> Vec<Army> {
    let army = |troops: &[(&str, u32)], heroes: &[&str]| Army {
        town_hall: Some(12),
        troops: troops.iter().map(|t| squad(t.0, t.1)).collect(),
        spells: [
            "Rage",
            "Freeze",
            "Lightning",
            "Earthquake",
            "Jump",
            "Skeleton Spell",
        ]
        .map(|name| squad(name, 1))
        .into(),
        heroes: heroes
            .iter()
            .map(|name| Hero {
                name: name.to_string(),
                level: 20,
                items: None,
                pet: None,
            })
            .collect(),
        ..Army::default()
    };
    vec![
        army(
            &[
                ("Giant", 8),
                ("Wall Breaker", 4),
                ("Barbarian", 15),
                ("Archer", 15),
                ("Wizard", 6),
                ("Healer", 2),
                ("Bowler", 4),
            ],
            &["Barbarian King", "Archer Queen"],
        ),
        army(
            &[
                ("Electro Dragon", 4),
                ("Balloon", 8),
                ("Baby Dragon", 3),
                ("Super Dragon", 1),
                ("Lava Hound", 1),
            ],
            &["Grand Warden", "Minion Prince"],
        ),
        army(
            &[
                ("Witch", 5),
                ("Golem", 2),
                ("Hog Rider", 8),
                ("Miner", 6),
                ("Super Archer", 2),
                ("Super Wall Breaker", 2),
                ("Inferno Dragon", 2),
                ("Druid", 1),
            ],
            &["Royal Champion"],
        ),
    ]
}

/// Everybody lands in turns on four sides, spells and abilities follow.
fn play(data: &GameData, base: &Base, army: &Army, seed: u64) -> u64 {
    let mut battle = Battle::new(data, base, army, seed).unwrap();
    let spots = [[-1.5, 20.0], [45.5, 24.0], [22.0, -1.5], [18.0, 45.5]];
    let units = army.troops.iter().map(|t| (&t.name, t.count));
    let units = units.chain(army.heroes.iter().map(|h| (&h.name, 1)));
    let mut waves: Vec<Action> = Vec::new();
    for (n, (unit, count)) in units.enumerate() {
        let [x, y] = spots[n % spots.len()];
        let unit = unit.clone();
        waves.push(Action::Deploy { unit, x, y, count });
    }
    for (n, spell) in army.spells.iter().enumerate() {
        let (spell, x) = (spell.name.clone(), 14.0 + 3.0 * n as f32);
        waves.push(Action::Spell { spell, x, y: 21.0 });
    }
    for hero in &army.heroes {
        let unit = hero.name.clone();
        waves.push(Action::Ability { unit });
    }
    let (mut hash, mut waves, mut steps) = (0xcbf2_9ce4_8422_2325, waves.into_iter(), 0);
    while !battle.over() {
        if steps % 20 == 0
            && let Some(action) = waves.next()
        {
            let _ = battle.act(&action);
        }
        battle.step();
        steps += 1;
        if steps % 16 == 0 {
            hash = mix(hash, &serde_json::to_vec(&battle.state()).unwrap());
        }
    }
    mix(hash, &serde_json::to_vec(&battle.outcome()).unwrap())
}

#[test]
fn attacks_at_home_stay_the_same() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = std::env::var("CASTELLAN_DATA").map_or(here.join("../../data"), PathBuf::from);
    let tables = data.join("assets/tables/logic");
    let read = |name: &&str| std::fs::read(tables.join(format!("{name}.csv")));
    let Ok(texts) = GameData::FILES
        .iter()
        .map(read)
        .collect::<Result<Vec<_>, _>>()
    else {
        return eprintln!("skipped: no tables in {}", tables.display());
    };
    let hash = texts.iter().fold(0, |hash, text| mix(hash, text));
    let bases = std::fs::read(here.join("../bot/src/trial/bases.json")).unwrap();
    let bases: Vec<Made> = serde_json::from_slice(&bases).unwrap();
    if hash != TABLES {
        return eprintln!("skipped: the tables changed, they're {hash:#x} now");
    }
    let data = GameData::load(&tables).unwrap();
    let played = bases.iter().map(|made| {
        let base = base(made);
        let battles = armies().into_iter().flat_map(|army| {
            let all = (0..SEEDS).map(|seed| play(&data, &base, &army, seed));
            all.collect::<Vec<_>>()
        });
        let hash = battles.fold(0, |hash, one| mix(hash, &one.to_le_bytes()));
        eprintln!("Town Hall {}: {hash:#x}", made.town_hall);
        hash
    });
    let played: Vec<u64> = played.collect();
    assert_eq!(
        (hash, &played[..]),
        (TABLES, &PLAYED[..]),
        "{hash:#x} {played:#x?}"
    );
}
