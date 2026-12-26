//! The Builder Base on the game's real tables. Skipped without the data.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use coc_battle::{
    Base, BuilderArmy, BuilderBase, BuilderBattle, Camp, CardState, GameData, Move, Placed,
    TimedMove,
};

static DATA: LazyLock<Option<GameData>> = LazyLock::new(|| {
    let default = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let data = std::env::var("CASTELLAN_DATA").map_or(default, PathBuf::from);
    let tables = data.join("assets/tables/logic");
    if !tables.join("buildings.csv").exists() {
        eprintln!("skipped: no tables in {}", tables.display());
        return None;
    }
    Some(GameData::load(&tables).unwrap())
});

fn at(name: &str, level: u32, x: i32, y: i32) -> Placed {
    Placed {
        name: format!("BB {name}"),
        level: Some(level),
        x,
        y,
        ..Placed::default()
    }
}

fn camp(name: &str, level: u32) -> Camp {
    Camp {
        name: format!("BB {name}"),
        level,
    }
}

fn one(buildings: Vec<Placed>) -> BuilderBase {
    two(buildings, None)
}

fn two(first: Vec<Placed>, second: Option<Vec<Placed>>) -> BuilderBase {
    let village = |buildings| Base {
        buildings,
        ..Base::default()
    };
    BuilderBase {
        villages: [Some(first), second]
            .into_iter()
            .flatten()
            .map(village)
            .collect(),
    }
}

fn camps(list: &[(&str, u32)]) -> BuilderArmy {
    BuilderArmy {
        camps: list.iter().map(|c| camp(c.0, c.1)).collect(),
        ..BuilderArmy::default()
    }
}

fn hero(name: &str, level: u32) -> BuilderArmy {
    BuilderArmy {
        hero: Some(camp(name, level)),
        ..BuilderArmy::default()
    }
}

fn land(card: usize, x: f32, y: f32) -> Move {
    Move::Deploy { card, x, y }
}

/// Taps until nobody is left on the card.
fn land_all(battle: &mut BuilderBattle, card: usize, x: f32, y: f32) {
    battle.act(&land(card, x, y)).unwrap();
    while battle.act(&land(card, x, y)).is_ok() {}
}

fn pass(battle: &mut BuilderBattle, ms: i32) {
    let end = battle.village().time() + ms;
    while battle.village().time() < end && !battle.over() {
        battle.step();
    }
}

/// What a building loses at each hit, as (ms, points).
fn hits(battle: &mut BuilderBattle, id: usize, full: f32, ms: i32) -> Vec<(i32, f32)> {
    let health = |b: &BuilderBattle| b.village().state().buildings[id].health * full;
    let (mut hits, mut before) = (Vec::new(), health(battle));
    let end = battle.village().time() + ms;
    while battle.village().time() < end && !battle.over() {
        battle.step();
        let now = health(battle);
        if now < before - 0.5 {
            hits.push((battle.village().time(), (before - now).round()));
        }
        before = now;
    }
    hits
}

fn unit(battle: &BuilderBattle, name: &str) -> coc_battle::UnitState {
    let units = battle.village().state().units;
    let name = format!("BB {name}");
    units.into_iter().find(|u| u.name == name).unwrap()
}

#[test]
fn everything_fights_without_anything_unknown() {
    let Some(data) = &*DATA else { return };
    let troops = data.names("characters").into_iter();
    let troops = troops.filter(|name| name.starts_with("BB "));
    for name in troops.chain(["BB Battle Machine", "BB Battle Copter"]) {
        if ["Bat", "Zappy", "Skeleton", "Secondary"]
            .iter()
            .any(|n| name.contains(n))
            && !name.contains("Battle")
        {
            continue;
        }
        let last = data.builder_level(name, 10).unwrap();
        let army = BuilderArmy {
            camps: vec![Camp {
                name: name.into(),
                level: last,
            }],
            ..BuilderArmy::default()
        };
        let base = one(vec![
            at("Builder Hall", 1, 20, 20),
            at("Guard Post", 10, 26, 20),
            at("Wall", 5, 18, 20),
        ]);
        let moves = [(9000, Move::Ability { card: 0 })].into_iter();
        let plan: Vec<_> = moves
            .chain((0..4).map(|_| (0, land(0, 15.0, 22.0))))
            .map(|(at, action)| TimedMove {
                village: 1,
                at,
                action,
            })
            .collect();
        let outcome = BuilderBattle::run(data, &base, &army, &plan, 1).unwrap();
        let village = &outcome.villages[0];
        let unknown: Vec<_> = village
            .warnings
            .iter()
            .filter(|w| w.contains("simulated"))
            .collect();
        assert!(unknown.is_empty(), "{name}: {unknown:?}");
        assert!(outcome.percent >= 50, "{name}: {village:?}");
    }
    let names = data
        .names("buildings")
        .into_iter()
        .map(|n| (n, "buildings"));
    let traps = data.names("traps").into_iter().map(|n| (n, "traps"));
    for (name, table) in names.chain(traps).filter(|n| n.0.starts_with("BB ")) {
        let name = &name[3..];
        let level = data.levels(table, &format!("BB {name}"));
        for alt in [false, true] {
            let mut odd = at(name, level, 20, 20);
            odd.alt = alt;
            let base = one(vec![odd, at("Gold Mine", 1, 25, 20)]);
            let army = camps(&[("Raged Barbarian", 20), ("Beta Minion", 20)]);
            let plan = [0, 1].map(|card| TimedMove {
                village: 1,
                at: 0,
                action: land(card, 16.0, 21.0),
            });
            let outcome = BuilderBattle::run(data, &base, &army, &plan, 1).unwrap();
            let warnings = &outcome.villages[0].warnings;
            assert!(warnings.is_empty(), "{name}: {warnings:?}");
        }
    }
}

/// Damage per second of level 10 defenses, as in docs/battle.md.
#[test]
fn defenses_do_what_the_wiki_says() {
    let Some(data) = &*DATA else { return };
    for (name, wiki) in [
        ("Cannon", 165.0),
        ("Double Cannon", 220.0),
        ("Crusher", 296.0),
        ("Roaster", 143.0),
        ("Multi Mortar", 62.0),
    ] {
        // A Giant hits something else that can't defend itself.
        let far = name == "Multi Mortar";
        let defense = at(name, 10, if far { 26 } else { 20 }, 23);
        let base = one(vec![at("Air Bombs", 10, 20, 20), defense]);
        let army = camps(&[("Boxer Giant", 3)]);
        let mut battle = BuilderBattle::new(data, &base, &army, 1).unwrap();
        battle.act(&land(0, 18.9, 21.6)).unwrap();
        let (mut lost, mut before) = (Vec::new(), 1.0);
        while !battle.over() && battle.cards()[0].state == CardState::Fighting {
            battle.step();
            let now = battle.cards()[0].health;
            if now < before {
                lost.push((battle.village().time(), (before - now) * 2530.0));
            }
            before = now;
        }
        // From the first volley to the last whole one. There's a pause between them.
        let starts = (1..lost.len()).filter(|&n| lost[n].0 - lost[n - 1].0 > 700);
        let starts: Vec<usize> = starts.collect();
        let (&first, &last) = (starts.first().unwrap(), starts.last().unwrap());
        let damage: f32 = lost[first..last].iter().map(|l| l.1).sum();
        let dps = damage / (lost[last].0 - lost[first].0) as f32 * 1000.0;
        eprintln!("{name}: {dps:.1}, wiki {wiki}");
        let near = (dps / wiki - 1.0).abs() < 0.03;
        assert!(starts.len() > 1 && near, "{name}: {dps}, not {wiki}");
    }
}

#[test]
fn every_tap_places_one_of_a_camp() {
    let Some(data) = &*DATA else { return };
    let base = one(vec![at("Builder Hall", 10, 20, 20)]);
    let army = camps(&[("Raged Barbarian", 12)]);
    let mut battle = BuilderBattle::new(data, &base, &army, 1).unwrap();
    for n in 1..=4 {
        assert_eq!(battle.cards()[0].state, CardState::Ready);
        battle.act(&land(0, 17.0, 21.5)).unwrap();
        assert_eq!(battle.village().state().units.len(), n);
    }
    assert_eq!(battle.cards()[0].state, CardState::Fighting);
    assert!(battle.act(&land(0, 17.0, 21.5)).is_err());
}

/// Lands one camp left of a hall with much health.
fn against_a_hall<'a>(data: &'a GameData, army: &BuilderArmy) -> BuilderBattle<'a> {
    let base = one(vec![at("Builder Hall", 10, 20, 20)]);
    let mut battle = BuilderBattle::new(data, &base, army, 1).unwrap();
    land_all(&mut battle, 0, 18.9, 22.0);
    battle
}

const HALL: f32 = 2750.0;

fn damages(battle: &mut BuilderBattle, ms: i32) -> Vec<f32> {
    hits(battle, 0, HALL, ms).into_iter().map(|h| h.1).collect()
}

#[test]
fn a_hero_charges_three_times() {
    let Some(data) = &*DATA else { return };
    // One hit at level 35, after so many seconds. The wiki rounds the first to 716.
    let level = 35;
    let mut battle = against_a_hall(data, &hero("Battle Machine", level));
    battle.act(&Move::Ability { card: 0 }).unwrap();
    assert!(battle.act(&Move::Ability { card: 0 }).is_err());
    assert_eq!(damages(&mut battle, 4500), [720.0; 3]);
    for (seconds, charges) in [(13, 1), (15, 2), (29, 3), (60, 3)] {
        // Many mines keep it busy.
        let mut base = vec![at("Builder Hall", 10, 38, 38)];
        base.extend((0..40).map(|n| at("Gold Mine", 10, 3 * (n % 10), 3 * (n / 10))));
        let army = hero("Battle Machine", level);
        let mut battle = BuilderBattle::new(data, &one(base), &army, 1).unwrap();
        battle.act(&land(0, 15.0, 14.0)).unwrap();
        pass(&mut battle, seconds * 1000);
        assert_eq!(battle.cards()[0].charges, charges, "after {seconds} s");
        battle.act(&Move::Ability { card: 0 }).unwrap();
        assert_eq!(battle.cards()[0].charges, 0);
        // From the second charge on a single hit is enough for a whole mine.
        let health = |b: &BuilderBattle| b.village().state().buildings;
        let (end, mut before, mut one_hit) =
            (battle.village().time() + 6000, health(&battle), false);
        while battle.village().time() < end {
            battle.step();
            let now = health(&battle);
            let mut both = before.iter().zip(&now);
            one_hit |= both.any(|(b, a)| b.health == 1.0 && a.health == 0.0);
            before = now;
        }
        assert_eq!(one_hit, charges > 1, "after {seconds} s");
    }
}

#[test]
fn a_hero_heals_itself_before_it_falls() {
    let Some(data) = &*DATA else { return };
    let ring = [(16, 16), (24, 16), (16, 24), (24, 24)];
    let mut base: Vec<Placed> = ring.iter().map(|&(x, y)| at("Roaster", 10, x, y)).collect();
    base.push(at("Builder Hall", 10, 20, 20));
    let army = hero("Battle Copter", 15);
    let mut battle = BuilderBattle::new(data, &one(base), &army, 1).unwrap();
    battle.act(&land(0, 21.0, 14.0)).unwrap();
    let (mut before, mut healed) = (1.0, 0.0);
    while !battle.over() {
        battle.step();
        let now = battle.cards()[0].health;
        healed = f32::max(healed, now - before);
        before = now;
    }
    // 550 of 2857 or more.
    assert!(healed > 0.15, "{healed}");
}

#[test]
fn abilities_that_work_by_themselves() {
    let Some(data) = &*DATA else { return };
    // 7 strong shots at level 20, then the usual ones.
    let mut minions = against_a_hall(data, &camps(&[("Beta Minion", 20)]));
    let all = damages(&mut minions, 2500);
    assert!(
        all.iter().all(|d| d % 150.0 == 0.0) && !all.is_empty(),
        "{all:?}"
    );
    let mut giant = against_a_hall(data, &camps(&[("Boxer Giant", 20)]));
    assert_eq!(damages(&mut giant, 6000), [1400.0, 258.0, 258.0]);
    // 108.8 with 70% more.
    let mut barbarians = against_a_hall(data, &camps(&[("Raged Barbarian", 20)]));
    let first = damages(&mut barbarians, 1500)[0];
    assert!((first / 184.96).fract() < 0.01, "{first}");
}

#[test]
fn abilities_that_are_tapped() {
    let Some(data) = &*DATA else { return };
    let tapped = |name: &str, ms| {
        let mut battle = against_a_hall(data, &camps(&[(name, 20)]));
        battle.act(&Move::Ability { card: 0 }).unwrap();
        assert!(battle.act(&Move::Ability { card: 0 }).is_err(), "{name}");
        damages(&mut battle, ms)
    };
    assert!(tapped("Power PEKKA", 1000).contains(&1500.0));
    assert!(tapped("Drop Ship", 1500).contains(&900.0));
    // Alone it does twice as much.
    let sneeze = tapped("Baby Dragon", 500)[0];
    assert!((1000.0..=1100.0).contains(&sneeze), "{sneeze}");
    assert_eq!(tapped("Bomber", 1500)[0], 240.0);
}

#[test]
fn a_cart_changes_its_mode() {
    let Some(data) = &*DATA else { return };
    let mut battle = against_a_hall(data, &camps(&[("Cannon Cart", 20)]));
    // Not right after it landed.
    assert!(battle.act(&Move::Ability { card: 0 }).is_err());
    pass(&mut battle, 900);
    battle.act(&Move::Ability { card: 0 }).unwrap();
    pass(&mut battle, 900);
    let shells = hits(&mut battle, 0, HALL, 9000);
    assert!(shells.iter().all(|h| h.1 == 360.0), "{shells:?}");
    assert!((shells[1].0 - shells[0].0 - 2500).abs() <= 64, "{shells:?}");
    pass(&mut battle, 900);
    battle.act(&Move::Ability { card: 0 }).unwrap();
    pass(&mut battle, 3200);
    assert_eq!(damages(&mut battle, 1300)[0], 288.0);
}

#[test]
fn the_wizard_changes_from_fire_to_lightning() {
    let Some(data) = &*DATA else { return };
    let mut battle = against_a_hall(data, &camps(&[("Electrofire Wizard", 20)]));
    pass(&mut battle, 1600);
    battle.act(&Move::Ability { card: 0 }).unwrap();
    pass(&mut battle, 64);
    let bolts = hits(&mut battle, 0, HALL, 7500);
    assert_eq!(bolts.iter().map(|b| b.1).collect::<Vec<_>>(), [819.0; 2]);
}

/// In 1798238003 its first ball hits 0.6 s after it landed, and the next 1.2 s later.
#[test]
fn a_cannon_cart_shoots_soon_after_landing() {
    let Some(data) = &*DATA else { return };
    let mut battle = against_a_hall(data, &camps(&[("Cannon Cart", 18)]));
    let times: Vec<i32> = hits(&mut battle, 0, HALL, 2500)
        .iter()
        .map(|h| h.0)
        .collect();
    assert!((400..800).contains(&times[0]), "{times:?}");
    assert!((1100..1300).contains(&(times[1] - times[0])), "{times:?}");
}

/// In 1798236529 a Giant without health left fights on for the 7.5 s of its block.
#[test]
fn a_block_saves_a_giant_until_it_ends() {
    let Some(data) = &*DATA else { return };
    let mut buildings = vec![at("Builder Hall", 10, 20, 20)];
    buildings.extend([12, 28].map(|y| at("Double Cannon", 10, 20, y)));
    let mut battle =
        BuilderBattle::new(data, &one(buildings), &camps(&[("Boxer Giant", 18)]), 1).unwrap();
    battle.act(&land(0, 18.0, 18.0)).unwrap();
    let mut saved = None;
    while battle.cards()[0].state == CardState::Fighting {
        battle.step();
        if saved.is_none() && battle.cards()[0].health < 0.001 {
            saved = Some(battle.village().time());
        }
    }
    let lasted = battle.village().time() - saved.unwrap();
    assert!((7400..9000).contains(&lasted), "{lasted}");
}

#[test]
fn a_glider_stuns_and_leaves_its_rider() {
    let Some(data) = &*DATA else { return };
    let base = one(vec![at("Cannon", 10, 20, 20), at("Gold Mine", 1, 30, 20)]);
    let mut battle = BuilderBattle::new(data, &base, &camps(&[("Hog Glider", 20)]), 1).unwrap();
    land_all(&mut battle, 0, 17.0, 21.5);
    pass(&mut battle, 3000);
    let units = battle.village().state().units;
    assert!(
        units.iter().all(|u| u.name == "BB Hog Rider") && units.len() == 2,
        "{units:?}"
    );
    // They're at full health, because the Cannon can't shoot for 6 s.
    pass(&mut battle, 2500);
    assert_eq!(unit(&battle, "Hog Rider").health, 1.0);
    assert_eq!(battle.cards()[0].state, CardState::Fighting);
}

#[test]
fn the_other_hero_comes_for_one_that_fell() {
    let Some(data) = &*DATA else { return };
    let mut first = vec![at("Builder Hall", 1, 20, 20)];
    first.extend([14, 17, 24, 27].map(|x| at("Cannon", 10, x, 20)));
    let second = vec![at("OTTOs Outpost", 10, 20, 20)];
    let base = two(first, Some(second));
    let army = BuilderArmy {
        hero: Some(camp("Battle Machine", 1)),
        other_hero: Some(camp("Battle Copter", 18)),
        camps: vec![camp("Power PEKKA", 20); 6],
        ..BuilderArmy::default()
    };
    for (falls, expected) in [(true, "BB Battle Copter"), (false, "BB Battle Machine")] {
        let mut battle = BuilderBattle::new(data, &base, &army, 1).unwrap();
        if falls {
            battle.act(&land(0, 25.0, 18.5)).unwrap();
            for _ in 0..1500 {
                if battle.cards()[0].state == CardState::Gone {
                    break;
                }
                battle.step();
            }
            assert_eq!(battle.cards()[0].state, CardState::Gone);
        }
        for card in 1..7 {
            battle
                .act(&land(card, 12.0 + 2.0 * card as f32, 18.0))
                .unwrap();
        }
        while !battle.over() {
            battle.step();
        }
        assert!(battle.go_on().unwrap());
        let hero = &battle.cards()[0];
        assert_eq!((hero.unit.as_str(), hero.health), (expected, 1.0));
        assert!(hero.hero && hero.state == CardState::Ready);
    }
}

#[test]
fn who_survives_goes_on_to_the_second_village() {
    let Some(data) = &*DATA else { return };
    let first = vec![at("Builder Hall", 1, 20, 20), at("Cannon", 10, 25, 20)];
    let second = vec![at("OTTOs Outpost", 10, 20, 20), at("Gold Mine", 1, 30, 20)];
    let army = BuilderArmy {
        hero: Some(camp("Battle Machine", 35)),
        camps: vec![
            camp("Power PEKKA", 20),
            camp("Bomber", 20),
            camp("Night Witch", 20),
        ],
        reinforcements: vec![camp("Raged Barbarian", 20)],
        healing_hut: 5,
        ..BuilderArmy::default()
    };
    let base = two(first, Some(second));
    let mut battle = BuilderBattle::new(data, &base, &army, 1).unwrap();
    assert_eq!(battle.cards().len(), 4);
    for card in 0..3 {
        battle.act(&land(card, 24.0, 18.0)).unwrap();
    }
    battle.act(&Move::Ability { card: 0 }).unwrap();
    battle.act(&Move::Ability { card: 1 }).unwrap();
    pass(&mut battle, 1500);
    assert!(!battle.go_on().unwrap());
    while !battle.over() {
        battle.step();
    }
    assert_eq!((battle.percent(), battle.stars()), (100, 3));
    let before = battle.cards();
    assert!(battle.go_on().unwrap());
    let after = battle.cards();
    assert_eq!((battle.number(), after.len()), (2, 5));
    assert!(after.iter().all(|card| card.state == CardState::Ready));
    for card in 0..5 {
        battle.act(&land(card, 18.0, 18.0)).unwrap();
    }
    let after = battle.cards();
    // Troops get 20% back, a hero nothing, but its next ability is there.
    for card in 1..3 {
        let healed = (before[card].health + 0.2).min(1.0);
        assert!(
            (after[card].health - healed).abs() < 0.01,
            "{before:?} {after:?}"
        );
    }
    assert_eq!(after[0].charges, 1);
    // What works once doesn't come back.
    assert!(!after[1].usable && after[2].usable && after[3].usable);
    while !battle.over() {
        battle.step();
    }
    let zappies = battle.village().state().units;
    assert!(zappies.iter().filter(|u| u.name == "BB Zappy").count() <= 5);
    let (outcome, films) = battle.finish().unwrap();
    assert_eq!((outcome.percent, outcome.stars, films.len()), (200, 6, 2));
}

#[test]
fn guards_and_zappies_defend() {
    let Some(data) = &*DATA else { return };
    let far = at("Gold Mine", 10, 36, 36);
    let base = one(vec![
        at("Guard Post", 10, 20, 20),
        at("OTTOs Outpost", 10, 24, 20),
        far,
    ]);
    let mut battle = BuilderBattle::new(data, &base, &camps(&[("Power PEKKA", 20)]), 1).unwrap();
    battle.step();
    let names = |battle: &BuilderBattle| {
        let units = battle
            .village()
            .state()
            .units
            .into_iter()
            .filter(|u| u.defends);
        units.map(|u| u.name).collect::<Vec<_>>()
    };
    assert_eq!(names(&battle), ["BB Raged Barbarian", "BB Sneaky Archer"]);
    battle.act(&land(0, 26.0, 18.5)).unwrap();
    let mut most = 0;
    while !battle.over() {
        battle.step();
        let zappies = names(&battle).iter().filter(|n| *n == "BB Zappy").count();
        most = most.max(zappies);
    }
    assert_eq!(most, 5);
}

#[test]
fn a_push_trap_throws_along_its_way() {
    let Some(data) = &*DATA else { return };
    let mut trap = at("Push Trap", 10, 14, 20);
    trap.facing = 180.0;
    let base = one(vec![at("Builder Hall", 10, 24, 19), trap]);
    let army = camps(&[("Raged Barbarian", 1)]);
    let mut battle = BuilderBattle::new(data, &base, &army, 1).unwrap();
    battle.act(&land(0, 11.0, 21.0)).unwrap();
    let mut most: f32 = 0.0;
    let mut back: f32 = 0.0;
    while battle.village().time() < 3000 {
        battle.step();
        let x = unit(&battle, "Raged Barbarian").x;
        most = most.max(x);
        back = back.max(most - x);
    }
    assert!((5.0..6.5).contains(&back), "{back}");
}

#[test]
fn a_night_witch_calls_bats_every_4_8_seconds() {
    let Some(data) = &*DATA else { return };
    let base = one(vec![at("Builder Hall", 10, 24, 19)]);
    let mut battle = BuilderBattle::new(data, &base, &camps(&[("Night Witch", 20)]), 1).unwrap();
    battle.act(&land(0, 11.0, 21.0)).unwrap();
    let bats = |battle: &BuilderBattle| {
        let units = battle.village().state().units.into_iter();
        units.filter(|u| u.name == "BB Bat").count()
    };
    let (mut before, mut came) = (0, Vec::new());
    while battle.village().time() < 7000 {
        battle.step();
        let now = bats(&battle);
        if now > before {
            came.push(battle.village().time());
        }
        before = now;
    }
    // 0.6 s until she begins, 0.6 s to call them.
    assert_eq!(came.len(), 2, "{came:?}");
    assert!((1150..1350).contains(&came[0]), "{came:?}");
    assert!((4700..4950).contains(&(came[1] - came[0])), "{came:?}");
}
