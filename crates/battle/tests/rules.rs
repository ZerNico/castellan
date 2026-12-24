//! One test per rule, on small made-up tables.

use coc_battle::{
    Action, Army, Base, Battle, GameData, Guard, Loot, Outcome, Placed, Plan, Squad, Timed,
    stealable,
};

/// Columns: name, then `column=value` pairs. A second type row isn't needed by
/// the tests, so it's just filled in.
fn table(rows: &[&str]) -> Vec<u8> {
    let parsed: Vec<Vec<(&str, &str)>> = rows
        .iter()
        .map(|r| r.split(' ').map(|c| c.split_once('=').unwrap()).collect())
        .collect();
    let mut head: Vec<&str> = vec!["Name"];
    for (key, _) in parsed.iter().flatten() {
        if !head.contains(key) {
            head.push(key);
        }
    }
    let line = |cells: Vec<String>| cells.join(",") + "\n";
    let mut text = line(head.iter().map(|h| h.to_string()).collect());
    text += &line(head.iter().map(|_| "String".to_string()).collect());
    for row in &parsed {
        let cell = |h: &&str| {
            row.iter()
                .find(|c| c.0 == *h)
                .map_or("", |c| c.1)
                .replace('_', " ")
        };
        text += &line(head.iter().map(cell).collect());
    }
    text.into_bytes()
}

fn data() -> GameData {
    GameData::new(|name| {
        Ok(match name {
            "buildings" => table(&[
                "Name=Town_Hall BuildingClass=Town_Hall SecondaryTargetingClass=Resource Width=4 BuildingW=3 Hitpoints=400 LootOnDestruction=TRUE MaxStoredGold=1000",
                "Name=Hut BuildingClass=Worker Width=2 BuildingW=1 Hitpoints=100",
                "Name=Cannon BuildingClass=Defense Width=3 BuildingW=2 Hitpoints=400 AttackRange=900 AttackSpeed=1000 DPS=10 GroundTargets=TRUE",
                "Name=Mortar BuildingClass=Defense Width=3 BuildingW=2 Hitpoints=400 AttackRange=1100 MinAttackRange=400 AttackSpeed=5000 DPS=10 DamageRadius=150 GroundTargets=TRUE Projectile=Shell",
                "Name=Air_Defense BuildingClass=Defense Width=3 BuildingW=2 Hitpoints=800 AttackRange=1000 AttackSpeed=1000 DPS=80 AirTargets=TRUE",
                "Name=Inferno BuildingClass=Defense Width=2 BuildingW=1 Hitpoints=9000 AttackRange=900 AttackSpeed=128 DPS=10 IncreasingDamage=TRUE DPSLv2=100 DPSLv3=1000 Lv2SwitchTime=1500 Lv3SwitchTime=5250 GroundTargets=TRUE",
                "Name=Tesla BuildingClass=Defense Width=2 BuildingW=1 Hitpoints=400 AttackRange=700 AttackSpeed=600 DPS=30 GroundTargets=TRUE Hidden=TRUE TriggerRadius=600",
                "Name=Eagle BuildingClass=Defense Width=4 BuildingW=3 Hitpoints=4000 AttackRange=5000 MinAttackRange=700 AttackSpeed=10000 CoolDownOverride=7000 Damage=50 DamageRadius=300 GroundTargets=TRUE WakeUpSpace=20",
                "Name=Storage BuildingClass=Resource Width=3 BuildingW=2 Hitpoints=1000 MaxStoredGold=5000",
                "Name=Mine BuildingClass=Resource Width=3 BuildingW=2 Hitpoints=100 ProducesResource=Gold ResourceMax=1000",
                "Name=Clan_Castle BuildingClass=Army Width=3 BuildingW=2 Hitpoints=1000",
                "Name=Wall BuildingClass=Wall Width=1 Hitpoints=300",
                "Name=Bouncer BuildingClass=Defense Width=3 BuildingW=2 Hitpoints=4000 AttackRange=900 AttackSpeed=1000 DPS=10 ProjectileBounces=1 Projectile=Ricochet GroundTargets=TRUE",
                "Name=Spiky BuildingClass=Defense Width=3 BuildingW=2 Hitpoints=4000 ReflectsDamage=TRUE SpikeCooldownMS=600 SpikeDamagePermilHp=100 AirTargets=TRUE GroundTargets=TRUE",
                "Name=Oddity BuildingClass=Army Width=3 BuildingW=2 Hitpoints=100 GravityWell=5",
            ]),
            "characters" => table(&[
                "Name=Fighter HousingSpace=1 Speed=200 Hitpoints=50 AttackRange=40 AttackSpeed=1000 DPS=10 GroundTargets=TRUE TriggersTraps=TRUE",
                "Name=Shooter HousingSpace=1 Speed=300 Hitpoints=20 AttackRange=350 AttackSpeed=1000 DPS=8 GroundTargets=TRUE AirTargets=TRUE TriggersTraps=TRUE",
                "Name=Sprinter HousingSpace=1 Speed=300 Hitpoints=20 AttackRange=350 AttackSpeed=1000 NewTargetAttackDelay=1000 DPS=8 GroundTargets=TRUE",
                "Name=Tank HousingSpace=5 Speed=150 Hitpoints=400 AttackRange=100 AttackSpeed=2000 DPS=12 PreferedTargetBuildingClass=Defense GroundTargets=TRUE TriggersTraps=TRUE",
                "Name=Thief HousingSpace=1 Speed=400 Hitpoints=25 AttackRange=40 AttackSpeed=1000 DPS=10 PreferedTargetDamageMod=2 PreferedTargetBuildingClass=Resource GroundTargets=TRUE TriggersTraps=TRUE",
                "Name=Breaker HousingSpace=2 Speed=300 Hitpoints=20 AttackRange=50 AttackSpeed=1000 NewTargetAttackDelay=1000 DPS=10 PreferedTargetDamageMod=40 DamageRadius=80 PreferedTargetBuildingClass=Wall GroundTargets=TRUE AttackCount=1 WallMovementCost=128 TriggersTraps=TRUE",
                "Name=Balloon HousingSpace=5 Speed=130 Hitpoints=150 AttackRange=0 AttackSpeed=3000 DPS=25 DamageRadius=120 SelfAsAoeCenter=TRUE PreferedTargetBuildingClass=Defense IsFlying=TRUE GroundTargets=TRUE TriggersTraps=TRUE",
                "Name=Healer HousingSpace=14 Speed=200 Hitpoints=500 AttackRange=450 AttackSpeed=500 DPS=-40 DamageRadius=150 IsFlying=TRUE GroundTargets=TRUE",
                "Name=Hopper HousingSpace=5 Speed=300 Hitpoints=300 AttackRange=60 AttackSpeed=1000 DPS=60 PreferedTargetBuildingClass=Defense GroundTargets=TRUE IsJumper=TRUE",
                "Name=Spark HousingSpace=30 Speed=160 Hitpoints=4700 AttackRange=250 AttackSpeed=3500 DPS=100 IsFlying=TRUE GroundTargets=TRUE ChainAttackDistance=300 ChainAttackDepth=5 ChainAttackFactor=1 ChainAttackDelay=128 ChainAttackDamageReductionPercent=20",
                "Name=Roller HousingSpace=6 Speed=175 Hitpoints=500 AttackRange=300 AttackSpeed=2000 DPS=50 DamageRadius=30 ProjectileBounces=2 ChainShootingDistance=400 Projectile=Boulder GroundTargets=TRUE",
                "Name=Forker HousingSpace=10 Speed=200 Hitpoints=500 AttackRange=300 AttackSpeed=2000 DPS=50 ChainAttackDistance=300 ChainAttackDepth=1 ChainAttackFactor=10 ChainAttackDamageReductionPercent=60 GroundTargets=TRUE",
                "Name=Slammer HousingSpace=1 Speed=200 Hitpoints=6500 AttackRange=0 AttackSpeed=2500 CoolDownOverride=550 NewTargetAttackDelay=2250 DPS=160 DamageRadius=100 PreferedTargetBuildingClass=Defense IsFlying=TRUE GroundTargets=TRUE Damage2=400 Damage2Radius=300 Damage2Min=200 Damage2FalloffStart=200 Damage2FalloffEnd=300 DamageMultiplierTarget=Wall DamageMultiplierPercent=2500",
                "Name=Golem HousingSpace=30 Speed=150 Hitpoints=60 AttackRange=100 AttackSpeed=2000 DPS=30 GroundTargets=TRUE SecondaryTroop=Fighter SecondaryTroopCnt=2 DieDamage=300 DieDamageRadius=200 TriggersTraps=TRUE",
            ]),
            "heroes" => table(&["Name=King Speed=200 Hitpoints=1000 AttackRange=100 AttackSpeed=1000 DPS=100 GroundTargets=TRUE HousingSpace=25 SpecialAbilities=Roar SpecialAbilitiesLevel=1",
                "Name=Chief Speed=200 Hitpoints=1000 AttackRange=100 AttackSpeed=1000 DPS=1 GroundTargets=TRUE HousingSpace=25 SpecialAbilities=Muster SpecialAbilitiesLevel=1"]),
            "special_abilities" => table(&["Name=Roar HealOnActivation=500 SpeedBoost=100 BoostDamagePercentage=100 ActiveAfterPlayerInput=TRUE MaxActivations=1 DeactivateAfterTime=5000",
                "Name=Muster SpawnedTroop=Fighter TroopCount=4 TroopLevel=1 SpawnnedTroopsPerHit=4 GiveAbilityToSpawnedTroop=TRUE GivenAbility=Frenzy GivenAbilityLevel=1 ActiveAfterPlayerInput=TRUE MaxActivations=1 DeactivateAfterTime=5000",
                "Name=Frenzy BoostDamagePercentage=200 MaxActivations=1 DeactivateAfterTime=8000"]),
            "traps" => table(&[
                "Name=Bomb Width=1 Damage=30 DamageRadius=300 TriggerRadius=150 MinTriggerHousingLimit=1 ActionFrame=36 GroundTrigger=TRUE",
                "Name=Spring Width=1 Damage=100 TriggerRadius=100 MinTriggerHousingLimit=1 EjectHousingLimit=10 EjectWhenKilling=TRUE GroundTrigger=TRUE",
            ]),
            "spells" => table(&[
                "Name=Rage HousingSpace=2 HitTimeMS=400 BoostTimeMS=1000 SpeedBoost=16 SpeedBoost2=8 DamageBoostPercent=100 Radius=500 NumberOfHits=60 TimeBetweenHitsMS=300",
                "Name=Bolt HousingSpace=1 HitTimeMS=100 Damage=150 Radius=200 NumberOfHits=1 ImmunityStorages=TRUE",
                "Name=Freeze HousingSpace=1 HitTimeMS=400 Radius=350 NumberOfHits=1 FreezeTimeMS=4000",
                "Name=Quake HousingSpace=1 HitTimeMS=400 BuildingDamagePermil=40 Radius=350 NumberOfHits=5 TimeBetweenHitsMS=400 PreferredTarget=Wall PreferredTargetDamageMod=5",
                "Name=Jump HousingSpace=2 HitTimeMS=400 JumpBoostMS=400 Radius=350 NumberOfHits=80 TimeBetweenHitsMS=250",
            ]),
            "projectiles" => table(&[
                "Name=Shell Speed=500 DontTrackTarget=TRUE",
                "Name=Boulder Speed=500",
                "Name=Ricochet Speed=1000 MaxBounceDistance=350 BounceDamageReductionPercent=30",
            ]),
            "townhall_levels" => table(&[
                "Name=3 ResourceStorageLootPercentage=20 ResourceStorageLootCap=200000",
                "Name=10 ResourceStorageLootPercentage=14 ResourceStorageLootCap=595000",
            ]),
            "globals" => b"Name,NumberValue,NumberArray\nString,int,int\nATTACK_LENGTH_SEC,180,\nLOOT_MULTIPLIER_BY_TH_DIFF,,200\n,,150\n,,120\n,,110\n,,100\n,,80\n,,50\n,,25\n,,5\nHEAL_STACK_PERCENT,,100\n,,100\n,,90\n".to_vec(),
            _ => table(&["Name=Nothing"]),
        })
    })
    .unwrap()
}

fn at(name: &str, x: i32, y: i32) -> Placed {
    Placed {
        name: name.into(),
        level: Some(1),
        x,
        y,
        ..Placed::default()
    }
}

fn ordered(placed: Placed, order: f32) -> Placed {
    Placed {
        order: Some(order),
        ..placed
    }
}

fn squad(name: &str, count: u32) -> Squad {
    Squad {
        name: name.into(),
        level: 1,
        count,
    }
}

fn troops(list: &[(&str, u32)]) -> Army {
    Army {
        troops: list.iter().map(|t| squad(t.0, t.1)).collect(),
        ..Army::default()
    }
}

fn deploy(unit: &str, x: f32, y: f32) -> Action {
    Action::Deploy {
        unit: unit.into(),
        x,
        y,
        count: 1,
    }
}

fn base(buildings: Vec<Placed>) -> Base {
    Base {
        buildings,
        ..Base::default()
    }
}

/// Steps until `done` or the time runs out, and returns the time.
fn until(battle: &mut Battle, limit: i32, mut done: impl FnMut(&Battle) -> bool) -> Option<i32> {
    while battle.time() < limit {
        battle.step();
        if done(battle) {
            return Some(battle.time());
        }
    }
    None
}

fn wall_box(x: i32, y: i32, size: i32, gap: Option<(i32, i32)>) -> Vec<Placed> {
    let mut out = Vec::new();
    for i in 0..size {
        for p in [
            (x + i, y),
            (x + i, y + size - 1),
            (x, y + i),
            (x + size - 1, y + i),
        ] {
            if Some(p) != gap && !out.iter().any(|w: &Placed| (w.x, w.y) == p) {
                out.push(at("Wall", p.0, p.1));
            }
        }
    }
    out
}

#[test]
fn hits_to_destroy_and_attack_rhythm() {
    let data = data();
    let b = base(vec![at("Hut", 20, 20), at("Storage", 40, 40)]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Fighter", 1)]), 1).unwrap();
    battle.act(&deploy("Fighter", 18.0, 21.0)).unwrap();
    let mut hits = Vec::new();
    let mut health = 1.0;
    until(&mut battle, 20_000, |s| {
        let now = s
            .state()
            .buildings
            .first()
            .map_or(0.0, |b| if b.id == 0 { b.health } else { 0.0 });
        if now < health {
            health = now;
            hits.push(s.time());
        }
        s.is_destroyed(0)
    });
    // 100 health at 10 per second and one hit a second.
    assert_eq!(hits.len(), 10);
    let gap = (hits[9] - hits[0]) as f32 / 9.0;
    assert!((gap - 1000.0).abs() < 15.0, "{gap}");
}

#[test]
fn speed_is_tiles_per_second() {
    let data = data();
    let mut battle = Battle::new(
        &data,
        &base(vec![at("Storage", 40, 20)]),
        &troops(&[("Fighter", 1)]),
        1,
    )
    .unwrap();
    battle.act(&deploy("Fighter", 2.0, 21.5)).unwrap();
    let x = |b: &Battle| b.state().units[0].x;
    until(&mut battle, 1000, |_| false);
    let (from, start) = (x(&battle), battle.time());
    until(&mut battle, 11_000, |_| false);
    let speed = (x(&battle) - from) / (battle.time() - start) as f32 * 1000.0;
    assert!((speed - 2.0).abs() < 0.02, "{speed}");
}

#[test]
fn preferred_targets_come_first() {
    let data = data();
    let b = base(vec![
        at("Hut", 10, 20),
        at("Storage", 14, 20),
        at("Cannon", 25, 20),
    ]);
    for (unit, first) in [("Tank", 2), ("Thief", 1), ("Fighter", 0)] {
        let mut battle = Battle::new(&data, &b, &troops(&[(unit, 12)]), 1).unwrap();
        for _ in 0..12 {
            battle.act(&deploy(unit, 6.0, 21.0)).unwrap();
        }
        let mut hit = None;
        until(&mut battle, 60_000, |s| {
            hit = s
                .state()
                .buildings
                .iter()
                .find(|b| b.health < 1.0)
                .map(|b| b.id);
            hit.is_some()
        });
        assert_eq!(hit, Some(first), "{unit}");
    }
}

#[test]
fn preferred_targets_take_more_damage() {
    let data = data();
    let b = base(vec![at("Storage", 20, 20)]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Thief", 1)]), 1).unwrap();
    battle.act(&deploy("Thief", 18.0, 21.0)).unwrap();
    until(&mut battle, 9_000, |s| s.state().buildings[0].health < 1.0);
    assert!((battle.state().buildings[0].health - 0.98).abs() < 1e-4);
}

/// The Fighter starts left of a walled building whose gap is `gap`.
fn breaks_wall(gap: Option<(i32, i32)>, walls: i32) -> bool {
    let data = data();
    let from = 20 - walls / 2;
    let mut list = vec![at("Storage", 19, 19)];
    list.extend(wall_box(from, from, walls + 1, gap));
    let mut battle = Battle::new(&data, &base(list), &troops(&[("Fighter", 1)]), 1).unwrap();
    battle
        .act(&deploy("Fighter", from as f32 - 2.0, 20.5))
        .unwrap();
    let mut broke = false;
    until(&mut battle, 60_000, |s| {
        let state = s.state();
        broke = state
            .buildings
            .iter()
            .any(|b| b.name == "Wall" && b.health < 1.0);
        broke || state.buildings[0].health < 1.0
    });
    broke
}

#[test]
fn walks_around_walls_if_the_detour_is_short() {
    assert!(breaks_wall(None, 8), "closed walls");
    // Gap in the upper side, a few tiles further.
    assert!(!breaks_wall(Some((20, 16)), 8), "short detour");
    // Gap on the far side of a big ring, over 16 tiles further.
    assert!(breaks_wall(Some((28, 20)), 16), "long detour");
}

#[test]
fn takes_the_reachable_building_behind_a_closer_walled_one() {
    let data = data();
    let mut list = vec![at("Storage", 14, 19), at("Hut", 14, 30)];
    list.extend(wall_box(12, 17, 7, None));
    let mut battle = Battle::new(&data, &base(list), &troops(&[("Fighter", 1)]), 1).unwrap();
    battle.act(&deploy("Fighter", 9.0, 20.5)).unwrap();
    until(&mut battle, 40_000, |s| {
        s.state().buildings.iter().any(|b| b.health < 1.0)
    });
    let hit = battle
        .state()
        .buildings
        .iter()
        .find(|b| b.health < 1.0)
        .map(|b| b.name.clone());
    assert_eq!(hit.as_deref(), Some("Hut"));
}

/// The first building a lone Fighter picks.
fn first_target(buildings: Vec<Placed>, x: f32, y: f32) -> String {
    let data = data();
    let mut battle = Battle::new(&data, &base(buildings), &troops(&[("Fighter", 1)]), 1).unwrap();
    battle.act(&deploy("Fighter", x, y)).unwrap();
    battle.step();
    let state = battle.state();
    assert_eq!(
        [state.units[0].x, state.units[0].y].map(f32::floor),
        [x, y].map(f32::floor)
    );
    let id = state.units[0].target.unwrap();
    state.buildings[id].name.clone()
}

#[test]
fn damaged_walls_count_less() {
    let data = data();
    let mut list = wall_box(12, 17, 7, None);
    // The open Storage is about 9 tiles further than the walled Cannon.
    list.extend([at("Cannon", 14, 19), at("Storage", 8, 34)]);
    let army = troops(&[("Tank", 1), ("Fighter", 2)]);
    let mut battle = Battle::new(&data, &base(list), &army, 1).unwrap();
    let target = |battle: &mut Battle| {
        battle.act(&deploy("Fighter", 9.0, 20.5)).unwrap();
        let picked = |b: &Battle| b.state().units.last().and_then(|u| u.target);
        until(battle, 60_000, |b| picked(b).is_some());
        battle.state().buildings[picked(battle).unwrap()]
            .name
            .clone()
    };
    assert_eq!(target(&mut battle), "Storage");
    battle.act(&deploy("Tank", 9.0, 20.5)).unwrap();
    let hurt = |b: &Battle| {
        let state = b.state();
        let mut walls = state.buildings.iter().filter(|b| b.name == "Wall");
        walls.any(|w| w.health < 0.4)
    };
    assert!(until(&mut battle, 60_000, hurt).is_some());
    assert_eq!(target(&mut battle), "Cannon");
}

#[test]
fn a_wall_that_falls_shows_others_a_new_way() {
    let data = data();
    let mut list = wall_box(16, 16, 9, None);
    list.push(at("Cannon", 19, 19));
    let army = troops(&[("Tank", 2)]);
    let mut battle = Battle::new(&data, &base(list), &army, 1).unwrap();
    battle.act(&deploy("Tank", 14.0, 20.5)).unwrap();
    until(&mut battle, 10_000, |_| false);
    // The second one comes later, to another side.
    battle.act(&deploy("Tank", 20.5, 14.0)).unwrap();
    let standing = |b: &Battle| {
        let state = b.state();
        let walls = state.buildings.iter().filter(|b| b.name == "Wall");
        walls.filter(|w| w.health > 0.0).count()
    };
    let all = standing(&battle);
    assert!(until(&mut battle, 90_000, |b| standing(b) < all).is_some());
    let hit = |b: &Battle| b.state().buildings.last().unwrap().health < 0.5;
    assert!(until(&mut battle, 90_000, hit).is_some());
    assert_eq!(standing(&battle), all - 1);
}

#[test]
fn groups_spread_from_their_second_building_on() {
    let data = data();
    let list = vec![at("Mine", 20, 20), at("Storage", 28, 20)];
    let army = troops(&[("Fighter", 6)]);
    let mut battle = Battle::new(&data, &base(list), &army, 1).unwrap();
    for _ in 0..6 {
        battle.act(&deploy("Fighter", 18.5, 21.5)).unwrap();
    }
    // How far apart they stand once all of them hit the same building.
    let mut apart = |id: usize| {
        let hit = |b: &Battle| b.state().buildings[id].health < 0.9;
        assert!(until(&mut battle, 60_000, hit).is_some());
        let units = battle.state().units;
        let y = |f: fn(f32, f32) -> f32| units.iter().map(|u| u.y).reduce(f).unwrap();
        y(f32::max) - y(f32::min)
    };
    let (first, second) = (apart(0), apart(1));
    assert!(first < 0.05, "{first}");
    assert!((0.1..2.0).contains(&second), "{second}");
}

#[test]
fn nobody_forgets_a_building_on_a_long_way() {
    let data = data();
    let mut list: Vec<_> = (6..31).map(|y| at("Wall", 20, y)).collect();
    // Around the end of the wall to the first Cannon takes a slow Tank over 6 s,
    // and then the Mortar is closer.
    list.extend([
        at("Cannon", 22, 23),
        at("Cannon", 22, 19),
        at("Cannon", 25, 23),
        at("Mortar", 21, 33),
    ]);
    let cannon = list.len() - 4;
    let mut battle = Battle::new(&data, &base(list), &troops(&[("Tank", 1)]), 1).unwrap();
    battle.act(&deploy("Tank", 18.0, 25.0)).unwrap();
    battle.step();
    let target = |b: &Battle| b.state().units[0].target;
    assert_eq!(target(&battle), Some(cannon));
    let hit = |b: &Battle| b.state().buildings.iter().any(|b| b.health < 1.0);
    let took = until(&mut battle, 30_000, hit).unwrap();
    assert!(took > 7_000, "{took}");
    assert_eq!(target(&battle), Some(cannon));
}

#[test]
fn flying_groups_spread_too() {
    let data = data();
    let list = vec![at("Mine", 20, 20), at("Storage", 32, 20)];
    let mut battle = Battle::new(&data, &base(list), &troops(&[("Spark", 6)]), 1).unwrap();
    for _ in 0..6 {
        battle.act(&deploy("Spark", 15.0, 21.5)).unwrap();
    }
    let hit = |b: &Battle| b.state().buildings[1].health < 0.9;
    assert!(until(&mut battle, 60_000, hit).is_some());
    let y: Vec<f32> = battle.state().units.iter().map(|u| u.y).collect();
    let apart =
        y.iter().fold(0.0, |a: f32, b| a.max(*b)) - y.iter().fold(99.0, |a: f32, b| a.min(*b));
    assert!((0.5..5.0).contains(&apart), "{apart}");
}

#[test]
fn equally_near_buildings_go_by_their_middle() {
    let list = vec![at("Storage", 22, 19), at("Hut", 17, 20)];
    assert_eq!(first_target(list, 20.5, 20.5), "Hut");
}

/// The way to the Hut is 4 tiles shorter than around the wall.
#[test]
fn only_the_nearest_three_compete() {
    let wall = || (10..30).map(|y| at("Wall", 12, y));
    let mut list = vec![at("Hut", 9, 5), at("Storage", 14, 22)];
    list.extend(wall());
    assert_eq!(first_target(list.clone(), 9.5, 20.5), "Hut");
    list.extend([at("Storage", 14, 19), at("Storage", 14, 16)]);
    assert_eq!(first_target(list, 9.5, 20.5), "Storage");
}

#[test]
fn shooters_reach_over_walls_and_jumpers_cross_them() {
    let data = data();
    for unit in ["Shooter", "Hopper"] {
        let mut list = vec![at("Cannon", 19, 19)];
        // Close walls for the Shooter's 3.5 tiles.
        list.extend(wall_box(17, 17, 7, None));
        let mut battle = Battle::new(&data, &base(list), &troops(&[(unit, 9)]), 1).unwrap();
        for _ in 0..9 {
            battle.act(&deploy(unit, 14.0, 20.5)).unwrap();
        }
        until(&mut battle, 60_000, |s| s.is_destroyed(0));
        let walls_hurt = battle
            .state()
            .buildings
            .iter()
            .any(|b| b.name == "Wall" && b.health < 1.0);
        assert!(battle.is_destroyed(0) && !walls_hurt, "{unit}");
    }
}

#[test]
fn breakers_open_walls_and_troops_follow() {
    let data = data();
    let mut list = vec![at("Hut", 6, 20), at("Storage", 19, 19)];
    list.extend(wall_box(16, 16, 9, None));
    let mut battle = Battle::new(&data, &base(list), &troops(&[("Breaker", 1)]), 1).unwrap();
    battle.act(&deploy("Breaker", 3.0, 21.0)).unwrap();
    until(&mut battle, 30_000, |s| s.state().units.is_empty());
    let state = battle.state();
    // The open Hut is nearer, but only the walled building interests it.
    assert_eq!(state.buildings[0].health, 1.0);
    let broken = state
        .buildings
        .iter()
        .filter(|b| b.name == "Wall" && b.health == 0.0)
        .count();
    assert!((1..=3).contains(&broken), "{broken}");
}

#[test]
fn jump_spell_opens_the_way() {
    let data = data();
    let mut list = vec![at("Storage", 19, 19)];
    list.extend(wall_box(16, 16, 9, None));
    let mut army = troops(&[("Fighter", 3)]);
    army.spells = vec![squad("Jump", 1)];
    let mut battle = Battle::new(&data, &base(list), &army, 1).unwrap();
    battle
        .act(&Action::Spell {
            spell: "Jump".into(),
            x: 16.5,
            y: 20.5,
        })
        .unwrap();
    until(&mut battle, 1_000, |_| false);
    battle.act(&deploy("Fighter", 12.0, 20.5)).unwrap();
    until(&mut battle, 15_000, |s| s.state().buildings[0].health < 1.0);
    let state = battle.state();
    assert!(state.buildings[0].health < 1.0);
    assert!(
        state
            .buildings
            .iter()
            .all(|b| b.name != "Wall" || b.health == 1.0)
    );
}

#[test]
fn head_start_only_on_new_targets() {
    // A second of head start: the first hit lands at once, the next a full
    // interval later. The Shooter without one needs its whole wind-up.
    let data = data();
    let time = |unit: &str| {
        let b = base(vec![at("Storage", 20, 20)]);
        let mut battle = Battle::new(&data, &b, &troops(&[(unit, 1)]), 1).unwrap();
        battle.act(&deploy(unit, 18.0, 21.5)).unwrap();
        until(&mut battle, 9_000, |s| s.state().buildings[0].health < 1.0).unwrap()
    };
    let (sprinter, shooter) = (time("Sprinter"), time("Shooter"));
    assert!((0..200).contains(&sprinter), "{sprinter}");
    assert!((900..1_200).contains(&shooter), "{shooter}");
}

#[test]
fn splash_reaches_footprints_nearby() {
    // The bomb goes off in the Cannon's middle and reaches 1.2 tiles, not even
    // to the edge of its own footprint at 1.5. A Wall Breaker's 0.8 around a
    // wall gets its neighbors, but not the ones after them.
    let data = data();
    let b = base(vec![
        at("Cannon", 20, 20),
        at("Wall", 23, 21),
        at("Hut", 19, 18),
    ]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Balloon", 1)]), 1).unwrap();
    battle.act(&deploy("Balloon", 17.5, 21.5)).unwrap();
    until(&mut battle, 15_000, |s| s.state().buildings[0].health < 1.0).unwrap();
    let hurt = battle
        .state()
        .buildings
        .iter()
        .filter(|b| b.health < 1.0)
        .count();
    assert_eq!(hurt, 1);
}

#[test]
fn slammer_takes_its_time_and_flattens_walls_around() {
    let data = data();
    let mut buildings = vec![at("Cannon", 20, 20), at("Storage", 24, 20)];
    buildings.extend(wall_box(19, 19, 5, None));
    buildings.push(at("Wall", 16, 25));
    let b = base(buildings);
    let mut battle = Battle::new(&data, &b, &troops(&[("Slammer", 1)]), 1).unwrap();
    // 4.5 tiles until it's close enough to the middle.
    battle.act(&deploy("Slammer", 16.5, 21.5)).unwrap();
    let hit = until(&mut battle, 20_000, |b| b.is_destroyed(0)).unwrap();
    assert!(
        (2250 + 1950 - 100..2250 + 1950 + 200).contains(&hit),
        "{hit}"
    );
    let state = battle.state();
    let left = state.buildings.iter().filter(|b| b.health > 0.0);
    let left: Vec<_> = left.filter(|b| b.name == "Wall").collect();
    assert_eq!(left.len(), 1, "{left:?}");
    // Its edge is 2.5 tiles from the Cannon's middle.
    let storage = state.buildings.iter().find(|b| b.name == "Storage");
    assert!((storage.unwrap().health - 0.7).abs() < 0.01);
}

/// The row of buildings that a recorded Electro Dragon hit with one shot.
#[test]
fn lightning_jumps_from_middle_to_middle_one_by_one() {
    let data = data();
    let row = [
        at("Storage", 17, 11),
        at("Cannon", 17, 15),
        at("Town Hall", 18, 19),
        at("Cannon", 17, 24),
        at("Storage", 17, 28),
        // As near as the first Cannon, and two as near as the second.
        at("Air Defense", 21, 12),
        at("Mortar", 23, 20),
        at("Mortar", 14, 19),
    ];
    let first = |(n, b)| ordered(b, n as f32 / 10.0);
    let b = base((0..).zip(row).map(first).collect());
    let mut battle = Battle::new(&data, &b, &troops(&[("Spark", 1)]), 1).unwrap();
    battle.act(&deploy("Spark", 15.5, 9.5)).unwrap();
    let hurt = |b: &Battle, id: usize| {
        let state = b.state();
        state
            .buildings
            .iter()
            .find(|s| s.id == id)
            .is_none_or(|s| s.health < 1.0)
    };
    let first = until(&mut battle, 20_000, |b| hurt(b, 0)).unwrap();
    let last = until(&mut battle, 20_000, |b| hurt(b, 4)).unwrap();
    assert!((400..700).contains(&(last - first)), "{}", last - first);
    // 350 a hit, and each jump keeps 80%.
    let health = battle.state().buildings[4].health;
    assert!(
        (health - (1.0 - 0.35 * 0.8f32.powi(4))).abs() < 0.01,
        "{health}"
    );
    assert!((5..8).all(|id| !hurt(&battle, id)));
}

#[test]
fn lightning_keeps_to_an_order_between_equally_near_buildings() {
    let data = data();
    let b = base(vec![
        at("Storage", 17, 28),
        // Both 2.5 tiles from the middle of the Storage.
        ordered(at("Air Defense", 21, 27), 0.2),
        ordered(at("Cannon", 17, 24), 0.1),
        at("Town Hall", 18, 19),
    ]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Spark", 1)]), 1).unwrap();
    battle.act(&deploy("Spark", 14.0, 32.0)).unwrap();
    let hurt = |b: &Battle, id: usize| {
        let state = b.state();
        state.buildings.iter().any(|s| s.id == id && s.health < 1.0)
    };
    assert!(until(&mut battle, 20_000, |b| hurt(b, 3)).is_some());
    assert!(hurt(&battle, 2) && !hurt(&battle, 1));
}

#[test]
fn defenses_have_range_blind_spots_and_layers() {
    let data = data();
    // Close to the Mortar: safe. From afar: hit.
    for (x, safe) in [(17.0, true), (13.0, false)] {
        let b = base(vec![at("Mortar", 19, 19), at("Hut", x as i32 + 1, 24)]);
        let mut battle = Battle::new(&data, &b, &troops(&[("Fighter", 1)]), 1).unwrap();
        battle.act(&deploy("Fighter", x - 0.6, 20.5)).unwrap();
        // One shell kills it.
        let hit = until(&mut battle, 14_000, |s| s.state().units.is_empty());
        assert_eq!(hit.is_none(), safe, "{x}");
    }
    // An Air Defense ignores ground troops.
    let b = base(vec![at("Air Defense", 19, 19)]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Fighter", 1)]), 1).unwrap();
    battle.act(&deploy("Fighter", 17.0, 20.5)).unwrap();
    assert!(until(&mut battle, 10_000, |s| s.state().units[0].health < 1.0).is_none());
}

#[test]
fn air_defense_kills_a_balloon_in_two_hits() {
    let data = data();
    let b = base(vec![at("Air Defense", 19, 19)]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Balloon", 1)]), 1).unwrap();
    battle.act(&deploy("Balloon", 11.0, 20.5)).unwrap();
    let first = until(&mut battle, 9_000, |s| s.state().units[0].health < 1.0).unwrap();
    let dead = until(&mut battle, 9_000, |s| s.state().units.is_empty()).unwrap();
    assert!((dead - first - 1000).abs() <= 64, "{first} {dead}");
}

#[test]
fn inferno_heats_up_on_one_target() {
    let data = data();
    let b = base(vec![at("Inferno", 20, 20)]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Tank", 1)]), 1).unwrap();
    battle.act(&deploy("Tank", 17.0, 21.0)).unwrap();
    let health = |s: &Battle| s.state().units.first().map_or(0.0, |u| u.health * 400.0);
    until(&mut battle, 1_300, |_| false);
    let early = 400.0 - health(&battle);
    until(&mut battle, 4_500, |_| false);
    let later = 400.0 - health(&battle);
    assert!((8.0..16.0).contains(&early), "{early}");
    // About 15 from the first stage and 300 from the second.
    assert!((270.0..340.0).contains(&later), "{later}");
}

#[test]
fn tesla_hides_until_someone_comes_near() {
    let data = data();
    let b = base(vec![
        at("Tesla", 20, 20),
        at("Hut", 5, 20),
        at("Hut", 40, 5),
        at("Hut", 40, 40),
    ]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Tank", 1), ("Fighter", 1)]), 1).unwrap();
    // No visible defense, so even the Tank takes the Hut.
    battle.act(&deploy("Tank", 2.0, 21.0)).unwrap();
    until(&mut battle, 5_000, |_| false);
    assert!(battle.state().buildings.iter().all(|b| b.name != "Tesla"));
    battle.act(&deploy("Fighter", 16.0, 21.0)).unwrap();
    until(&mut battle, 5_200, |_| false);
    assert!(battle.state().buildings.iter().any(|b| b.name == "Tesla"));
}

#[test]
fn eagle_sleeps_until_enough_troops_are_out() {
    let data = data();
    for (count, awake) in [(3, false), (4, true)] {
        let b = base(vec![at("Eagle", 30, 20), at("Storage", 8, 20)]);
        let mut battle = Battle::new(&data, &b, &troops(&[("Tank", 4)]), 1).unwrap();
        for _ in 0..count {
            battle.act(&deploy("Tank", 5.0, 21.0)).unwrap();
        }
        let hit = until(&mut battle, 8_000, |s| {
            s.state().units.iter().any(|u| u.health < 1.0)
        });
        assert_eq!(hit.is_some(), awake);
    }
}

#[test]
fn traps() {
    let data = data();
    let b = base(vec![at("Storage", 30, 20), at("Bomb", 20, 20)]);
    let mut battle = Battle::new(&data, &b, &troops(&[("Fighter", 1)]), 1).unwrap();
    battle.act(&deploy("Fighter", 17.0, 21.5)).unwrap();
    let hurt = until(&mut battle, 9_000, |s| s.state().units[0].health < 1.0).unwrap();
    // Half a second idle, 1.7 to 2.3 tiles to walk, then 1.5 seconds of fuse.
    assert!((2_500..3_600).contains(&hurt), "{hurt}");

    // A Spring Trap throws out what fits, and only hurts what doesn't.
    for (unit, left) in [("Tank", 0), ("Healer", 1), ("Golem", 1)] {
        let b = base(vec![at("Cannon", 40, 20), at("Spring", 20, 21)]);
        let mut battle = Battle::new(&data, &b, &troops(&[(unit, 1)]), 1).unwrap();
        battle.act(&deploy(unit, 18.0, 21.5)).unwrap();
        until(&mut battle, 4_000, |_| false);
        // The Golem dies of the damage and leaves two Fighters.
        let expect = if unit == "Golem" { 2 } else { left };
        assert_eq!(battle.state().units.len(), expect, "{unit}");
    }
}

#[test]
fn castle_troops_come_out_one_by_one() {
    let data = data();
    let mut b = base(vec![at("Clan Castle", 20, 20)]);
    b.castle = vec![squad("Shooter", 3)];
    let mut battle = Battle::new(&data, &b, &troops(&[("Tank", 1)]), 1).unwrap();
    let guards = |s: &Battle| s.state().units.iter().filter(|u| u.defends).count();
    battle.act(&deploy("Tank", 1.0, 21.5)).unwrap();
    until(&mut battle, 2_000, |_| false);
    assert_eq!(guards(&battle), 0, "too far away");
    until(&mut battle, 20_000, |s| guards(s) == 1).unwrap();
    assert!(until(&mut battle, 20_000, |s| guards(s) == 3).is_some());
}

#[test]
fn defenders_distract_only_troops_without_preference() {
    let data = data();
    let mut b = base(vec![at("Cannon", 30, 20)]);
    b.heroes = vec![Guard {
        name: "King".into(),
        level: 1,
        x: 12.0,
        y: 21.0,
    }];
    for (unit, fights) in [("Fighter", true), ("Tank", false)] {
        let mut battle = Battle::new(&data, &b, &troops(&[(unit, 5)]), 1).unwrap();
        for _ in 0..5 {
            battle.act(&deploy(unit, 8.0, 21.0)).unwrap();
        }
        let hurt = |s: &Battle| s.state().units.iter().any(|u| u.defends && u.health < 1.0);
        assert_eq!(until(&mut battle, 6_000, hurt).is_some(), fights, "{unit}");
    }
}

#[test]
fn healers_heal_groups_but_not_single_small_troops() {
    let data = data();
    for (unit, heals) in [("Tank", true), ("Fighter", false)] {
        let b = base(vec![at("Cannon", 20, 20)]);
        let mut battle = Battle::new(&data, &b, &troops(&[(unit, 1), ("Healer", 1)]), 1).unwrap();
        battle.act(&deploy(unit, 17.0, 21.0)).unwrap();
        battle.act(&deploy("Healer", 15.0, 21.0)).unwrap();
        let mut last = 1.0;
        let healed = until(&mut battle, 8_000, |s| {
            let Some(now) = s
                .state()
                .units
                .iter()
                .find(|u| u.name == unit)
                .map(|u| u.health)
            else {
                return false;
            };
            let up = now > last;
            last = now;
            up
        });
        assert_eq!(healed.is_some(), heals, "{unit}");
    }
}

#[test]
fn spells() {
    let data = data();
    // Lightning spares storages.
    let b = base(vec![at("Storage", 20, 20), at("Cannon", 23, 20)]);
    let mut army = troops(&[]);
    army.spells = vec![squad("Bolt", 1), squad("Quake", 4)];
    let mut battle = Battle::new(&data, &b, &army, 1).unwrap();
    battle
        .act(&Action::Spell {
            spell: "Bolt".into(),
            x: 23.0,
            y: 21.5,
        })
        .unwrap();
    until(&mut battle, 1_000, |_| false);
    let health: Vec<f32> = battle.state().buildings.iter().map(|b| b.health).collect();
    assert_eq!(health, [1.0, 250.0 / 400.0]);
    assert!(
        battle
            .act(&Action::Spell {
                spell: "Bolt".into(),
                x: 0.0,
                y: 0.0
            })
            .is_err()
    );

    // Earthquakes: 20%, then a third of that. Any wall is gone after four.
    let b = base(vec![at("Cannon", 20, 20), at("Wall", 24, 21)]);
    let mut battle = Battle::new(&data, &b, &army, 1).unwrap();
    for n in 1..=4 {
        battle
            .act(&Action::Spell {
                spell: "Quake".into(),
                x: 22.0,
                y: 21.5,
            })
            .unwrap();
        until(&mut battle, n * 4_000, |_| false);
        let state = battle.state();
        if n == 2 {
            assert!((state.buildings[0].health - (1.0 - 0.2 - 0.2 / 3.0)).abs() < 1e-3);
        }
        assert_eq!(state.buildings[1].health == 0.0, n == 4, "{n}");
    }
}

#[test]
fn freeze_stops_a_defense() {
    let data = data();
    let b = base(vec![at("Cannon", 20, 20)]);
    let mut army = troops(&[("Tank", 1)]);
    army.spells = vec![squad("Freeze", 1)];
    let mut battle = Battle::new(&data, &b, &army, 1).unwrap();
    battle
        .act(&Action::Spell {
            spell: "Freeze".into(),
            x: 21.5,
            y: 21.5,
        })
        .unwrap();
    until(&mut battle, 450, |_| false);
    battle.act(&deploy("Tank", 17.0, 21.0)).unwrap();
    let hurt = until(&mut battle, 9_000, |s| s.state().units[0].health < 1.0).unwrap();
    assert!((4_400..5_500).contains(&hurt), "{hurt}");
}

#[test]
fn hero_ability_heals_and_saves_from_death() {
    let data = data();
    let army = Army {
        heroes: vec![coc_battle::Hero {
            name: "King".into(),
            level: 1,
            items: Some(vec![]),
            pet: None,
        }],
        ..Army::default()
    };
    let b = base((0..5).map(|n| at("Inferno", 20, 14 + 3 * n)).collect());
    let mut battle = Battle::new(&data, &b, &army, 1).unwrap();
    assert!(
        battle
            .act(&Action::Ability {
                unit: "King".into()
            })
            .is_err(),
        "not deployed yet"
    );
    battle.act(&deploy("King", 17.0, 21.0)).unwrap();
    let mut low: f32 = 1.0;
    // Without the player's help it goes off by itself at the last moment.
    let up = until(&mut battle, 30_000, |s| {
        let now = s.hero_health("King").unwrap();
        let up = now > low;
        low = low.min(now);
        up
    });
    assert!(up.is_some());
    assert!(
        battle
            .act(&Action::Ability {
                unit: "King".into()
            })
            .is_err(),
        "only once"
    );
}

#[test]
fn summoned_troops_get_the_heros_gift_for_a_while() {
    let data = data();
    let army = Army {
        heroes: vec![coc_battle::Hero {
            name: "Chief".into(),
            level: 1,
            items: Some(vec![]),
            pet: None,
        }],
        ..Army::default()
    };
    let b = base(vec![at("Storage", 20, 20)]);
    let mut battle = Battle::new(&data, &b, &army, 1).unwrap();
    battle.act(&deploy("Chief", 18.0, 21.5)).unwrap();
    battle.step();
    battle
        .act(&Action::Ability {
            unit: "Chief".into(),
        })
        .unwrap();
    let health = |b: &Battle| b.state().buildings[0].health * 1000.0;
    // 4 Fighters do 10 a second each, three times that while it lasts.
    let mut lost = |from: i32, to: i32| {
        until(&mut battle, from, |_| false);
        let before = health(&battle);
        until(&mut battle, to, |_| false);
        before - health(&battle)
    };
    let (early, late) = (lost(4_000, 7_000), lost(10_000, 13_000));
    assert!((280.0..440.0).contains(&early), "{early}");
    assert!((80.0..160.0).contains(&late), "{late}");
}

/// What each building lost until the first one lost anything and a bit longer.
fn first_blow(buildings: Vec<Placed>, unit: &str, x: f32, y: f32) -> Vec<f32> {
    let data = data();
    let mut battle = Battle::new(&data, &base(buildings), &troops(&[(unit, 1)]), 1).unwrap();
    battle.act(&deploy(unit, x, y)).unwrap();
    let hurt = |b: &Battle| b.state().buildings.iter().any(|b| b.health < 1.0);
    let first = until(&mut battle, 20_000, hurt).unwrap();
    until(&mut battle, first + 1_500, |_| false);
    let state = battle.state();
    state
        .buildings
        .iter()
        .map(|b| (1.0 - b.health) * 1000.0)
        .collect()
}

#[test]
fn boulders_roll_straight_on() {
    // One right behind the first, 4 tiles further, and one just as near beside it.
    let list = vec![
        at("Storage", 20, 20),
        at("Storage", 24, 20),
        at("Storage", 20, 23),
    ];
    let lost = first_blow(list, "Roller", 15.0, 21.5);
    assert_eq!(lost.map_round(), [100, 100, 0]);
}

#[test]
fn chains_that_fan_out_do_less_to_all_others() {
    let list = vec![
        at("Storage", 20, 20),
        at("Storage", 23, 20),
        at("Storage", 20, 23),
    ];
    let lost = first_blow(list, "Forker", 15.0, 21.5);
    assert_eq!(lost.map_round(), [100, 40, 40]);
}

#[test]
fn defenses_bounce_and_hit_back() {
    let data = data();
    let far = at("Storage", 38, 38);
    let army = troops(&[("Tank", 2)]);
    let mut battle = Battle::new(
        &data,
        &base(vec![at("Bouncer", 20, 20), far.clone()]),
        &army,
        1,
    )
    .unwrap();
    battle.act(&deploy("Tank", 13.0, 21.0)).unwrap();
    battle.act(&deploy("Tank", 13.0, 22.0)).unwrap();
    let hurt = |b: &Battle| b.state().units.iter().all(|u| u.health < 1.0);
    assert!(until(&mut battle, 20_000, hurt).is_some());
    let mut lost: Vec<f32> = battle
        .state()
        .units
        .iter()
        .map(|u| (1.0 - u.health) * 400.0)
        .collect();
    lost.sort_by(f32::total_cmp);
    assert_eq!(lost.map_round(), [7, 10]);
    // Spikes take a tenth of the attacker's health with every hit.
    let mut battle = Battle::new(&data, &base(vec![at("Spiky", 20, 20), far]), &army, 1).unwrap();
    battle.act(&deploy("Tank", 17.0, 21.5)).unwrap();
    assert!(until(&mut battle, 20_000, hurt).is_some());
    assert!((battle.state().units[0].health - 0.9).abs() < 0.001);
}

trait Rounded {
    fn map_round(self) -> Vec<i32>;
}

impl Rounded for Vec<f32> {
    fn map_round(self) -> Vec<i32> {
        self.iter().map(|v| v.round() as i32).collect()
    }
}

#[test]
fn percent_stars_and_loot() {
    let data = data();
    let mut b = base(vec![
        at("Town Hall", 20, 20),
        at("Storage", 25, 20),
        at("Mine", 20, 25),
        at("Wall", 30, 30),
    ]);
    b.loot = Loot {
        gold: 1500.0,
        elixir: 0.0,
        dark: 0.0,
    };
    let mut battle = Battle::new(&data, &b, &troops(&[("Thief", 9)]), 1).unwrap();
    for _ in 0..9 {
        battle.act(&deploy("Thief", 29.5, 21.5)).unwrap();
    }
    // Storages pay with every hit. The Mine is full and pays half of
    // its 1000, the others have 500 each.
    until(&mut battle, 9_000, |s| s.state().buildings[1].health <= 0.5);
    let state = battle.state();
    assert!((state.loot.gold - 500.0 * (1.0 - state.buildings[1].health)).abs() <= 1.0);
    until(&mut battle, 90_000, |s| s.over());
    let end: Outcome = battle.outcome();
    // Walls don't count.
    assert_eq!((end.percent, end.stars, end.loot.gold), (100, 3, 1500.0));
    assert!(end.time < 90_000 && end.lost.is_empty());
}

#[test]
fn known_loot_stays_and_the_rest_is_shared() {
    let data = data();
    let gold = |gold| Loot {
        gold,
        ..Loot::default()
    };
    let mut castle = at("Clan Castle", 30, 20);
    castle.loot = Some(gold(900.0));
    let mut b = base(vec![at("Storage", 20, 20), castle]);
    b.loot = gold(1500.0);
    let mut battle = Battle::new(&data, &b, &troops(&[("Thief", 9)]), 1).unwrap();
    for _ in 0..9 {
        battle.act(&deploy("Thief", 17.0, 21.5)).unwrap();
    }
    until(&mut battle, 90_000, |s| s.is_destroyed(0)).unwrap();
    assert_eq!(battle.loot().gold, 600.0);
    until(&mut battle, 90_000, |s| s.over());
    assert_eq!(battle.loot().gold, 1500.0);
}

#[test]
fn percent_rounds_up() {
    let data = data();
    let b = base((0..3).map(|n| at("Hut", 10 + 12 * n, 20)).collect());
    let mut battle = Battle::new(&data, &b, &troops(&[("Fighter", 1)]), 1).unwrap();
    battle.act(&deploy("Fighter", 8.0, 21.0)).unwrap();
    until(&mut battle, 30_000, |s| s.is_destroyed(0));
    assert_eq!((battle.percent(), battle.stars()), (34, 0));
}

#[test]
fn stealable_loot() {
    let data = data();
    let gold = |gold| Loot {
        gold,
        elixir: 0.0,
        dark: 0.0,
    };
    let steal = |have, defender, attacker| {
        stealable(&data, gold(have), gold(1000.0), defender, attacker)
            .unwrap()
            .gold
    };
    assert_eq!(steal(100_000.0, 3, 3), 20_500.0);
    assert_eq!(steal(100_000.0, 3, 4), 16_400.0);
    assert_eq!(steal(100_000.0, 3, 9), 1_025.0);
    assert_eq!(steal(9e6, 10, 10), 595_500.0);
}

#[test]
fn time_runs_out() {
    let data = data();
    let b = base(vec![at("Storage", 20, 20), at("Storage", 30, 20)]);
    let plan = Plan(vec![Timed {
        at: 0,
        action: deploy("Fighter", 17.0, 21.0),
    }]);
    let army = troops(&[("Fighter", 1)]);
    let end = Battle::run(&data, &b, &army, &plan, 1).unwrap();
    assert!((180_000..180_100).contains(&end.time), "{}", end.time);
    assert_eq!((end.percent, end.stars), (50, 1));
}

#[test]
fn same_seed_same_battle() {
    let data = data();
    let mut list = vec![
        at("Cannon", 19, 19),
        at("Mortar", 24, 19),
        at("Town Hall", 19, 24),
        at("Storage", 12, 30),
    ];
    list.extend(wall_box(17, 17, 13, None));
    let plan = Plan(
        (0..30)
            .map(|n| Timed {
                at: n * 200,
                action: deploy(
                    ["Fighter", "Shooter", "Tank"][n as usize % 3],
                    8.0,
                    12.0 + n as f32 * 0.5,
                ),
            })
            .collect(),
    );
    let army = troops(&[("Fighter", 10), ("Shooter", 10), ("Tank", 10)]);
    let run = |seed| {
        serde_json::to_string(
            &Battle::record(&data, &base(list.clone()), &army, &plan, seed)
                .unwrap()
                .1,
        )
        .unwrap()
    };
    assert_eq!(run(5), run(5));
    assert_ne!(run(5), run(6));
}

#[test]
fn nothing_is_dropped_silently() {
    let data = data();
    let unknown = |b: Base, a: Army| Battle::new(&data, &b, &a, 1).err().map(|e| e.0);
    assert!(unknown(base(vec![at("Castle in the sky", 1, 1)]), troops(&[])).is_some());
    assert!(
        unknown(base(vec![at("Hut", 43, 1)]), troops(&[]))
            .unwrap()
            .contains("off the map")
    );
    assert!(unknown(base(vec![]), troops(&[("Ghost", 1)])).is_some());
    let level = Placed {
        level: Some(9),
        ..at("Hut", 1, 1)
    };
    assert!(
        unknown(base(vec![level]), troops(&[]))
            .unwrap()
            .contains("levels 1 to 1")
    );

    let battle = Battle::new(&data, &base(vec![at("Oddity", 5, 5)]), &troops(&[]), 1).unwrap();
    assert!(
        battle
            .outcome()
            .warnings
            .iter()
            .any(|w| w.contains("GravityWell"))
    );

    let plan = Plan(vec![Timed {
        at: 0,
        action: deploy("Fighter", 6.0, 6.0),
    }]);
    let end = Battle::run(
        &data,
        &base(vec![at("Hut", 5, 5)]),
        &troops(&[("Fighter", 1)]),
        &plan,
        1,
    )
    .unwrap();
    assert!(end.warnings.iter().any(|w| w.contains("can't deploy")));
}

#[test]
fn json_roundtrip() {
    let text = r#"[{"at":500,"do":"deploy","unit":"Fighter","x":1.0,"y":2.0,"count":3},{"at":900,"do":"spell","spell":"Rage","x":5.0,"y":5.0},{"at":950,"do":"ability","unit":"King"}]"#;
    let plan: Plan = serde_json::from_str(text).unwrap();
    assert_eq!(plan.0.len(), 3);
    assert_eq!(
        serde_json::from_str::<Plan>(&serde_json::to_string(&plan).unwrap()).unwrap(),
        plan
    );
}

#[test]
fn flying_troops_shoot_from_the_edge_of_their_range() {
    let data = data();
    let b = base(vec![at("Storage", 20, 20)]);
    // Straight above and below the storage, whose solid part ends at 20.5.
    let stops_at = |y: f32| {
        let mut battle = Battle::new(&data, &b, &troops(&[("Spark", 1)]), 1).unwrap();
        battle.act(&deploy("Spark", 21.5, y)).unwrap();
        let hit = |b: &Battle| b.state().buildings.first().is_none_or(|b| b.health < 1.0);
        assert!(until(&mut battle, 20_000, hit).is_some());
        let unit = &battle.state().units[0];
        let off = |v: f32| ((v - 21.5).abs() - 1.0).max(0.0);
        (unit.y, off(unit.x).hypot(off(unit.y)))
    };
    // In range already, so it stays where it landed.
    assert_eq!(stops_at(18.1).0, 18.1);
    // Else it goes to a spot from where it just reaches, a bit closer at a corner.
    assert!((1.9..2.5).contains(&stops_at(12.0).1));
}

#[test]
fn a_strike_is_finished_before_turning_to_a_defender() {
    let data = data();
    let mut b = base(vec![at("Storage", 20, 20)]);
    b.heroes = vec![Guard {
        name: "King".into(),
        level: 1,
        x: 21.5,
        y: 16.5,
    }];
    let mut battle = Battle::new(&data, &b, &troops(&[("Spark", 1)]), 1).unwrap();
    battle.act(&deploy("Spark", 21.5, 18.1)).unwrap();
    let hit = |b: &Battle| b.state().buildings[0].health < 1.0;
    assert!(until(&mut battle, 5_000, hit).is_some());
    let target = |b: &Battle| {
        let s = b.state();
        s.units.iter().find(|u| !u.defends).and_then(|u| u.target)
    };
    let before = target(&battle);
    assert!(until(&mut battle, 8_000, |b| target(b) != before).is_some());
}

#[test]
fn a_defense_without_ammunition_never_shoots() {
    let data = data();
    for empty in [false, true] {
        let tower = Placed {
            empty,
            ..at("Inferno", 20, 20)
        };
        let b = base(vec![tower]);
        let mut battle = Battle::new(&data, &b, &troops(&[("Tank", 1)]), 1).unwrap();
        battle.act(&deploy("Tank", 16.0, 21.0)).unwrap();
        let hurt = |b: &Battle| b.state().units.iter().all(|u| u.health < 1.0);
        assert_eq!(until(&mut battle, 8_000, hurt).is_none(), empty);
    }
}
