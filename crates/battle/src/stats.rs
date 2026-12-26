//! What a unit, building, trap or spell can do, worked out from table rows.

mod builder;

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use coc_assets::Row;

use crate::data::{Cells, GameData, unknown};
use crate::{Error, tuning};

use builder::is_builder;
pub(crate) use builder::{Crewman, Extra, Throw};

/// What a building counts as for preferred targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    TownHall,
    Defense,
    Resource,
    Wall,
    Other,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) enum Prefer {
    #[default]
    Any,
    Class(Class),
    /// A type of building by name, like the Air Defense.
    Building(String),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Projectile {
    /// Tiles per second.
    pub speed: f32,
    pub fixed_ms: i32,
    pub delay_ms: i32,
    /// Follows its target. Otherwise it lands where the target was.
    pub homing: bool,
    /// Bounces to the next target within so many tiles, and what's left of the damage.
    pub bounce: f32,
    pub bounce_keep: f32,
    pub hit_spell: Option<Arc<Spell>>,
    /// Lands up to so many tiles beside its target.
    pub scatter: f32,
}

/// Damage that gets less from `start` to `end`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wave {
    pub damage: f32,
    pub least: f32,
    pub start: f32,
    pub end: f32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Attack {
    pub range: f32,
    pub min_range: f32,
    pub period: i32,
    /// From aiming to the hit. The rest of the period is the cooldown.
    pub windup: i32,
    /// How much of that is skipped on a new target.
    pub head_start: i32,
    /// Damage of one hit, negative heals. Three stages if it heats up.
    pub damage: [f32; 3],
    pub stage_ms: [i32; 2],
    pub splash: f32,
    /// A second circle around the first that hurts everything else in it.
    pub wave: Option<Wave>,
    pub from_self: bool,
    pub spares_walls: bool,
    pub air: bool,
    pub ground: bool,
    pub burst: i32,
    pub burst_ms: i32,
    pub projectile: Option<Projectile>,
    pub targets: usize,
    pub multi_hits: bool,
    pub prefer: Prefer,
    pub prefer_mult: f32,
    pub extra_target: Prefer,
    pub extra_mult: f32,
    pub hero_mult: f32,
    /// Further targets after the first, how far away and the share of damage.
    pub jumps: usize,
    pub jump_range: f32,
    pub jump_keep: f32,
    /// How long lightning takes from one to the next.
    pub jump_ms: i32,
    /// All jumps start at the first target and do the same damage.
    pub fans: bool,
    /// Lands again so many tiles further along the same line, like a boulder.
    pub rolls: f32,
    pub pierce: Option<(f32, f32)>,
    pub pushback: f32,
    pub push_housing: f32,
    /// Extra damage per hit in shares of the target's full health.
    pub share: f32,
    pub frost_ms: i32,
    pub frost: f32,
    pub poison: Option<(Arc<Spell>, i32)>,
    /// Suicide or limited attacks.
    pub charges: Option<u32>,
    /// Cosine of half the cone it can aim in, and its shock wave.
    pub cone: Option<f32>,
    pub shockwave: Option<(f32, f32)>,
    pub groups: f32,
    pub random: bool,
    /// A defense that shoots at heroes first.
    pub heroes_first: bool,
    /// Buildings it hits stand still for so long.
    pub stun_ms: i32,
    /// Only the spell of its projectile hurts.
    pub only_spell: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Blast {
    pub damage: f32,
    pub radius: f32,
    pub delay: i32,
    pub hits_air: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Spawn {
    pub unit: Arc<Unit>,
    pub count: u32,
    pub distance: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Summon {
    pub unit: Arc<Unit>,
    pub count: u32,
    pub limit: u32,
    pub cooldown: i32,
    pub time: i32,
    /// From landing until it begins for the first time.
    pub first: i32,
    /// Only while it attacks a building.
    pub at_target: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trigger {
    /// From the start.
    Always,
    Player,
    Death,
    Alone,
    MasterDeath,
    /// After losing this much health.
    Hurt(i32),
    Surface,
}

#[derive(Clone, Debug)]
pub(crate) struct Ability {
    pub trigger: Trigger,
    pub delay: i32,
    pub length: Option<i32>,
    pub hits: Option<u32>,
    pub uses: u32,
    pub speed: f32,
    pub damage: f32,
    pub haste: f32,
    pub flat: f32,
    pub invisible: bool,
    pub untouchable: bool,
    pub shield: f32,
    pub heal: f32,
    pub regen: f32,
    pub leech: f32,
    pub alone_radius: f32,
    pub idle: bool,
    pub ends_battle_for_unit: bool,
    pub stun_ms: i32,
    pub aura: Option<Arc<Spell>>,
    pub spell: Option<Arc<Spell>>,
    pub spawn: Option<Spawn>,
    pub spawn_batch: u32,
    pub spawn_ms: i32,
    pub spawn_per_damage: f32,
    /// What the spawned troops get for a while.
    pub gift: Option<Arc<Ability>>,
    /// Replaces the normal attack while it's active.
    pub attack: Option<Arc<Attack>>,
    /// Fired once when it starts.
    pub shot: Option<Arc<Attack>>,
    pub extra: Option<Extra>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Troop,
    Hero,
    Pet,
    Siege,
}

#[derive(Clone, Debug)]
pub(crate) struct Unit {
    pub name: String,
    pub level: u32,
    pub kind: Kind,
    pub hp: f32,
    pub speed: f32,
    pub housing: f32,
    pub flying: bool,
    /// Takes the nearest spot around a building, without chance.
    pub steady: bool,
    pub underground: bool,
    pub attack: Arc<Attack>,
    pub idle_ms: i32,
    /// Buildings it walks to although it may hit others on the way.
    pub walk_to_town_hall: bool,
    pub shoots_moving: bool,
    pub wall_weight: f32,
    pub opens_castle: bool,
    pub triggers_traps: bool,
    pub healable: bool,
    pub heal_weight: Option<f32>,
    pub group_weight: f32,
    pub prefers_heroes: bool,
    pub leaves: Option<Blast>,
    pub death_spawn: Option<Spawn>,
    pub spawn_on_attack: bool,
    pub evolve_ms: i32,
    pub bunker: Vec<Spawn>,
    pub bunker_ms: i32,
    pub summon: Option<Summon>,
    pub decay: f32,
    pub aura: Option<Arc<Spell>>,
    pub abilities: Vec<Ability>,
    pub crew: Option<Crewman>,
    pub warnings: BTreeSet<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Immune {
    pub siege: bool,
    pub heroes: bool,
    pub troops: bool,
    pub town_hall_castle: bool,
    pub storages: bool,
    pub walls: bool,
    pub buildings: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Spell {
    pub name: String,
    pub housing: f32,
    /// From the tap to the first pulse.
    pub first_ms: i32,
    pub pulses: u32,
    pub pulse_ms: i32,
    pub radius: f32,
    pub damage: f32,
    pub min_damage: f32,
    pub min_radius: f32,
    pub cone: bool,
    pub hero_mult: f32,
    pub wall_mult: f32,
    pub share_buildings: f32,
    pub share_troops: f32,
    pub freeze_ms: i32,
    pub freeze: f32,
    pub stun_ms: i32,
    pub boost_ms: i32,
    pub speed: f32,
    /// For heroes and troops that prefer some buildings.
    pub speed_picky: f32,
    pub rage: f32,
    pub rage_buildings: f32,
    pub haste: f32,
    pub poison: f32,
    pub poison_slow: bool,
    pub jump_ms: i32,
    pub hide_ms: i32,
    pub shield_ms: i32,
    pub shield: f32,
    pub undying_ms: i32,
    pub extra_health: f32,
    pub extra_max: f32,
    pub breaks_walls: bool,
    pub for_defenders: bool,
    pub clone_housing: f32,
    pub clone_ms: i32,
    pub recall_housing: f32,
    pub revive: f32,
    pub revive_radius: f32,
    pub tornado: f32,
    pub spawns: Vec<Spawn>,
    pub spawn_ms: i32,
    pub spawn_first: u32,
    pub not_owner: bool,
    /// Flying troops aren't hit, like by the earthquake of a Spell Tower.
    pub ground_only: bool,
    pub immune: Immune,
    pub warnings: BTreeSet<String>,
}

/// From when on something counts.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Since {
    /// So many destroyed buildings.
    Destroyed(u32),
    /// So many ms of battle.
    Time(i32),
}

#[derive(Clone, Debug)]
pub(crate) struct Building {
    pub name: String,
    pub level: u32,
    pub size: f32,
    pub solid: f32,
    pub hp: f32,
    pub class: Class,
    /// Town Hall and Clan Castle count as resource buildings too.
    pub also: Option<Class>,
    pub hidden: bool,
    pub trigger: f32,
    pub attack: Option<Arc<Attack>>,
    /// Attack modes like X-Bow's air and ground.
    pub alt: Option<Arc<Attack>>,
    pub blast: Option<Blast>,
    pub blast_spell: Option<Arc<Spell>>,
    /// Sleeps until this much housing was used, or until damaged, or this long.
    pub wake_housing: f32,
    pub wake_damaged: bool,
    pub wake_ms: i32,
    pub counts_as_defense_awake: bool,
    pub spell_mode: Vec<(String, Arc<Spell>, i32, f32)>,
    pub gold: f32,
    pub elixir: f32,
    pub dark: f32,
    pub collects: Option<(String, f32)>,
    pub loot_when_destroyed: bool,
    /// Shoots back at whoever hits it, at most once in so many ms.
    pub spikes: Option<(Arc<Attack>, i32)>,
    /// Other attacks later in the battle. None is none at all.
    pub tiers: Vec<(Since, Option<Arc<Attack>>)>,
    /// Troops that stand around it from the start.
    pub guards: Vec<Arc<Unit>>,
    /// What comes out once it's destroyed.
    pub leaves: Option<Spawn>,
    pub warnings: BTreeSet<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Trap {
    pub name: String,
    pub size: f32,
    pub radius: f32,
    pub delay: i32,
    pub damage: f32,
    pub splash: f32,
    pub air: bool,
    pub ground: bool,
    pub min_housing: f32,
    pub eject: f32,
    pub is_spring: bool,
    pub single: bool,
    pub shot_speed: f32,
    pub reduce_heroes: f32,
    pub spell: Option<Arc<Spell>>,
    pub spawn: Option<Spawn>,
    pub spawn_air: Option<Spawn>,
    pub spawn_first_ms: i32,
    pub spawn_ms: i32,
    /// Its mode says whether it's for air or ground.
    pub by_mode: bool,
    pub pushback: f32,
    pub push_housing: f32,
    pub throw: Option<Throw>,
    pub warnings: BTreeSet<String>,
}

/// Table, name and level.
type UnitKey = (&'static str, String, u32);

/// Resolved stats, kept so that later battles start fast.
#[derive(Default)]
pub(crate) struct Cache {
    units: Mutex<HashMap<UnitKey, Arc<Unit>>>,
    spells: Mutex<HashMap<(String, u32), Arc<Spell>>>,
    buildings: Mutex<HashMap<(String, u32), Arc<Building>>>,
    traps: Mutex<HashMap<(String, u32), Arc<Trap>>>,
}

fn class(name: &str) -> Class {
    match name {
        "Town Hall" | "Npc Town Hall" | "BB Builder Hall" => Class::TownHall,
        "Defense" | "Air Defense" => Class::Defense,
        "Resource" => Class::Resource,
        "Wall" => Class::Wall,
        _ => Class::Other,
    }
}

fn prefer(class_name: &str, building: &str) -> Prefer {
    match (class_name, building) {
        ("" | "Any Building", "") => Prefer::Any,
        ("Air Defense", _) => Prefer::Building("Air Defense".into()),
        ("", b) => Prefer::Building(b.into()),
        (c, _) => Prefer::Class(class(c)),
    }
}

fn percent(v: f32, default: f32) -> f32 {
    if v == 0.0 { default } else { v / 100.0 }
}

const ATTACK: &str = "AttackRange AttackSpeed CoolDownOverride NewTargetAttackDelay DPS DPSLv2 DPSLv3 \
 Lv2SwitchTime Lv3SwitchTime IncreasingDamage Damage DamageRadius SelfAsAoeCenter AttackMultipleBuildings \
 AreaDamageIgnoresWalls AirTargets GroundTargets BurstCount BurstDelay Projectile AltProjectile MultiTargets \
 NumMultiTargets MultiHitsTarget PreferedTargetBuildingClass PreferedTargetBuilding PreferedTargetDamageMod \
 DamageMultiplierTarget DamageMultiplierPercent HeroDamageMultiplier ChainAttackDistance ChainAttackDepth \
 ChainAttackFactor ChainAttackDelay ChainAttackDamageReductionPercent ProjectileBounces ChainShootingDistance \
 PenetratingProjectile PenetratingRadius PenetratingExtraRange Pushback PushbackHousingLimit DamagePermilHp \
 FrostOnHitTime FrostOnHitPercent AttackCount MinAttackRange TargetingConeAngle ShockwavePushStrength \
 ShockwaveArcLength ShockwaveExpandRadius TargetGroups TargetGroupsRadius RandomizeTarget FightWithGroups \
 ProjectileVariantByTargetMaxHP Damage2 Damage2Radius Damage2Min Damage2FalloffStart Damage2FalloffEnd";

const UNIT: &str = "HousingSpace Speed Hitpoints IsFlying AvoidNoiseInAttackPositionSelection IsJumper IsUnderground SpawnIdle \
 PreferredMovementTarget CanAttackWhileMoving WallMovementCost DoesNotOpenCC TriggersTraps ImmuneToHealing \
 HealerWeight EnemyGroupWeight PreferHeroes DieDamage DieDamageRadius DieDamageDelay DieDamageAffectsAir \
 SecondaryTroop SecondaryTroopCnt SecondarySpawnDist RandomizeSecSpawnDist SpawnOnAttack EvolveToCharacter \
 EvolveTime BunkerTroops BunkerTroopCount1 BunkerTroopCount2 BunkerDegenerationTime BunkerSpawnDist \
 SummonTroop SummonTroopCount SummonTime SummonCooldown SummonLimit SummonLevel LoseHpPerTick LoseHpInterval \
 AuraSpell AuraSpellLevel SpecialAbilities SpecialAbilitiesLevel DontSpawnSecondaryWhenEjected";

const ABILITY: &str = "PreActivationDelayTime DeactivateAfterTime DeactivateAfterNumberOfHits \
 DeactivateWhenAnyCriteriaMet MaxActivations SpeedBoost BoostDamagePercentage BoostAttackSpeedPercentage \
 ExtraDamageFlat IsInvisible Untargetable ShieldProtectionPercent HealOnActivation Regeneration \
 RegenerationTimeBetweenHitsMS SelfDamagePerHit ProximityRadius ProximityDeactivateRadius ProximityTeam \
 ProximityAltitude ProximityActivateOnAbsence ProximityDetectsUntargetable ProximityDetectsInvisible \
 ProximityDetectsDashing DisableAttacking SelfDestruct StunTargetOnActivateTime AuraSpell AuraSpellLevel \
 SelfSpell SelfSpellLevel SpawnedTroop TroopCount TroopLevel SpawnnedTroopsPerHit SpawnDelayBetweenHitsMS \
 SpawnnedTroopsPerDamage SpawnRemainingTroopsOnDeath DeactivateWhenAllSpawnsDone ProjectileOnActivation \
 ProjectileOnActivationCopyTarget ActiveAfterPlayerInput ActiveOnDeath ActiveOnMasterDeath ActiveWhileAlive \
 ActiveAfterTakingDamage ActiveOnBecomingTargetable SimulatePlayerInputOnDeath PoisonOnHitSpell \
 PoisonOnHitSpellLevel PoisonOnHitDuration ExtraDamageTarget ExtraDamagePercentageAgainstTarget \
 DeactivateAfterMasterDies GiveAbilityToSpawnedTroop GivenAbility GivenAbilityLevel";

impl GameData {
    pub(crate) fn unit(
        &self,
        table: &'static str,
        name: &str,
        level: u32,
    ) -> Result<Arc<Unit>, Error> {
        let key = (table, name.to_string(), level);
        if let Some(unit) = self.cache.units.lock().unwrap().get(&key) {
            return Ok(unit.clone());
        }
        let unit = Arc::new(self.read_unit(table, name, level)?);
        self.cache.units.lock().unwrap().insert(key, unit.clone());
        Ok(unit)
    }

    pub(crate) fn spell(&self, name: &str, level: u32) -> Result<Arc<Spell>, Error> {
        let key = (name.to_string(), level);
        if let Some(spell) = self.cache.spells.lock().unwrap().get(&key) {
            return Ok(spell.clone());
        }
        let spell = Arc::new(self.read_spell(name, level)?);
        self.cache.spells.lock().unwrap().insert(key, spell.clone());
        Ok(spell)
    }

    pub(crate) fn building(&self, name: &str, level: u32) -> Result<Arc<Building>, Error> {
        let key = (name.to_string(), level);
        if let Some(building) = self.cache.buildings.lock().unwrap().get(&key) {
            return Ok(building.clone());
        }
        let building = Arc::new(if self.has("seasonal_defense_archetypes", name) {
            self.read_crafted(name, level)?
        } else {
            self.read_building(name, level)?
        });
        self.cache
            .buildings
            .lock()
            .unwrap()
            .insert(key, building.clone());
        Ok(building)
    }

    pub(crate) fn trap(&self, name: &str, level: u32) -> Result<Arc<Trap>, Error> {
        let key = (name.to_string(), level);
        if let Some(trap) = self.cache.traps.lock().unwrap().get(&key) {
            return Ok(trap.clone());
        }
        let trap = Arc::new(self.read_trap(name, level)?);
        self.cache.traps.lock().unwrap().insert(key, trap.clone());
        Ok(trap)
    }

    /// Troops of the tables can name levels that don't exist, like level 0.
    fn helper(&self, name: &str, level: u32) -> Result<Arc<Unit>, Error> {
        let level = level.clamp(1, self.levels("characters", name).max(1));
        self.unit("characters", name, level)
    }

    fn projectile(&self, name: &str) -> Result<Option<Projectile>, Error> {
        // Several names are variants by the target's health. They fly alike.
        let Some(name) = name.split(';').map(str::trim).find(|n| !n.is_empty()) else {
            return Ok(None);
        };
        let row = self.row("projectiles", name, 1)?;
        let hit_spell = match row.text("HitSpell") {
            "" => None,
            spell => Some(self.spell(spell, row.num("HitSpellLevel").max(1.0) as u32)?),
        };
        Ok(Some(Projectile {
            speed: row.tiles("Speed"),
            fixed_ms: row.ms("FixedTravelTime"),
            delay_ms: row.ms("DamageDelay"),
            homing: !row.flag("DontTrackTarget"),
            bounce: row.tiles("MaxBounceDistance"),
            bounce_keep: 1.0 - row.num("BounceDamageReductionPercent") / 100.0,
            hit_spell,
            scatter: 0.0,
        }))
    }

    /// Reads an attack from a unit's, building's or ability's row. `alt` picks
    /// a building's second mode.
    fn attack(&self, row: &Row, alt: bool) -> Result<Attack, Error> {
        let pick = |key: &str| -> f32 {
            let v = if alt {
                row.num(&format!("Alt{key}"))
            } else {
                0.0
            };
            if v == 0.0 { row.num(key) } else { v }
        };
        let flag = |key: &str| {
            if alt {
                row.flag(&format!("Alt{key}"))
            } else {
                row.flag(key)
            }
        };
        let period = (pick("AttackSpeed") as i32).max(tuning::TICK_MS);
        let burst = if alt {
            row.num("AltBurstCount")
        } else {
            row.num("BurstCount")
        }
        .max(1.0);
        let per_hit = |dps: f32| dps * period as f32 / 1000.0 / burst;
        let base = per_hit(pick("DPS")) + row.num("Damage");
        let ramp = row.flag("IncreasingDamage") && !alt;
        let damage = if ramp {
            [base, per_hit(row.num("DPSLv2")), per_hit(row.num("DPSLv3"))]
        } else {
            [base; 3]
        };
        let cooldown = pick("CoolDownOverride") as i32;
        let burst_ms = if alt {
            row.ms("AltBurstDelay")
        } else {
            row.ms("BurstDelay")
        };
        let windup = if cooldown > 0 {
            period - cooldown
        } else if base < 0.0 {
            tuning::HEAL_WINDUP_MS
        } else {
            tuning::WINDUP_MS
        };
        let multi = if alt {
            row.flag("AltMultiTargets")
        } else {
            row.flag("MultiTargets")
        };
        let shot = self.projectile(if alt {
            row.text("AltProjectile")
        } else {
            row.text("Projectile")
        })?;
        let rolls = row.tiles("ChainShootingDistance");
        let (jumps, jump_range, jump_keep) = if row.num("ChainAttackDepth") > 0.0 {
            let cut = row.num("ChainAttackDamageReductionPercent");
            let factor = row.num("ChainAttackFactor").max(1.0);
            let keep = if cut > 0.0 {
                1.0 - cut / 100.0
            } else {
                tuning::CHAIN_KEEP
            };
            // Factors over 1 fan out to that many targets at once.
            let depth = row.num("ChainAttackDepth");
            let jumps = if factor > 1.0 {
                factor * depth
            } else {
                depth - 1.0
            };
            (jumps as usize, row.tiles("ChainAttackDistance"), keep)
        } else if rolls > 0.0 {
            // Here the table counts every time it lands.
            (
                row.num("ProjectileBounces").max(1.0) as usize - 1,
                rolls,
                1.0,
            )
        } else {
            let shot = shot.as_ref();
            (
                row.num("ProjectileBounces") as usize,
                shot.map_or(0.0, |p| p.bounce).max(3.0),
                shot.map_or(1.0, |p| p.bounce_keep),
            )
        };
        let cone = row.num("TargetingConeAngle");
        let half = |degrees: f32| (degrees / 2.0).to_radians().cos();
        let push = row.tiles("ShockwavePushStrength");
        let mut attack = Attack {
            range: pick("AttackRange") / 100.0,
            min_range: row.tiles("MinAttackRange"),
            period,
            windup: windup.clamp(0, period),
            // With a cooldown of its own it isn't one: a Stone Slammer waits its
            // whole 1.95 s before the first stone too.
            head_start: if cooldown > 0 {
                0
            } else {
                row.ms("NewTargetAttackDelay")
            },
            damage,
            stage_ms: [row.ms("Lv2SwitchTime"), row.ms("Lv3SwitchTime")],
            splash: row.tiles("DamageRadius"),
            wave: (row.num("Damage2FalloffEnd") > 0.0).then(|| Wave {
                damage: row.num("Damage2"),
                least: row.num("Damage2Min"),
                start: row.tiles("Damage2FalloffStart"),
                end: row.tiles("Damage2FalloffEnd"),
            }),
            from_self: row.flag("SelfAsAoeCenter"),
            spares_walls: row.flag("AreaDamageIgnoresWalls"),
            air: flag("AirTargets"),
            ground: flag("GroundTargets"),
            burst: burst as i32,
            burst_ms,
            projectile: shot,
            targets: if multi {
                pick("NumMultiTargets").max(1.0) as usize
            } else {
                1
            },
            multi_hits: row.flag("MultiHitsTarget"),
            prefer: prefer(
                row.text("PreferedTargetBuildingClass"),
                row.text("PreferedTargetBuilding"),
            ),
            prefer_mult: row.num("PreferedTargetDamageMod").max(1.0),
            extra_target: prefer(row.text("DamageMultiplierTarget"), ""),
            extra_mult: percent(row.num("DamageMultiplierPercent"), 1.0),
            hero_mult: percent(row.num("HeroDamageMultiplier"), 1.0),
            jumps,
            jump_range,
            jump_keep,
            // One that fans out reaches all others at once.
            jump_ms: if row.num("ChainAttackFactor") > 1.0 {
                0
            } else {
                row.ms("ChainAttackDelay")
            },
            fans: row.num("ChainAttackFactor") > 1.0,
            rolls,
            pierce: row.flag("PenetratingProjectile").then(|| {
                (
                    row.tiles("PenetratingRadius"),
                    row.tiles("PenetratingExtraRange"),
                )
            }),
            pushback: row.tiles("Pushback"),
            push_housing: row.num("PushbackHousingLimit"),
            share: row.num("DamagePermilHp") / 1000.0,
            frost_ms: row.ms("FrostOnHitTime"),
            frost: row.num("FrostOnHitPercent") / 100.0,
            poison: None,
            charges: (row.num("AttackCount") > 0.0).then(|| row.num("AttackCount") as u32),
            cone: (cone > 0.0).then(|| half(cone)),
            // The wave's width is an arc length in tiles at full range.
            shockwave: (push > 0.0).then(|| {
                let angle = row.num("ShockwaveArcLength") / pick("AttackRange").max(1.0);
                (push, (angle / 2.0).cos())
            }),
            groups: if row.flag("TargetGroups") {
                row.tiles("TargetGroupsRadius")
            } else {
                0.0
            },
            random: row.flag("RandomizeTarget"),
            heroes_first: row.flag("PreferHeroes"),
            stun_ms: 0,
            only_spell: false,
        };
        if is_builder(row) {
            self.builder_attack(row, alt, &mut attack);
        }
        Ok(attack)
    }

    fn spawn(
        &self,
        name: &str,
        level: u32,
        count: f32,
        distance: f32,
    ) -> Result<Option<Spawn>, Error> {
        if name.is_empty() {
            return Ok(None);
        }
        // Units can lead to others, like a Golem to Golemites. Some lead back.
        thread_local!(static LOADING: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) });
        if LOADING.with_borrow(|l| l.iter().any(|n| n == name)) {
            return Err(Error(format!("{name} spawns itself, that isn't supported")));
        }
        LOADING.with_borrow_mut(|l| l.push(name.into()));
        let unit = self.helper(name, level);
        LOADING.with_borrow_mut(|l| l.pop());
        let unit = unit?;
        Ok(Some(Spawn {
            unit,
            count: count.max(1.0) as u32,
            distance,
        }))
    }

    pub(crate) fn ability(
        &self,
        name: &str,
        level: u32,
        owner: u32,
    ) -> Result<(Ability, BTreeSet<String>), Error> {
        let level = level.clamp(1, self.levels("special_abilities", name).max(1));
        let row = self.row("special_abilities", name, level)?;
        let mut warnings = notes(name, row, &format!("{ATTACK} {ABILITY}"));
        let trigger = if row.flag("ActiveAfterPlayerInput") {
            Trigger::Player
        } else if row.flag("ActiveOnDeath") {
            Trigger::Death
        } else if row.flag("ActiveOnMasterDeath") {
            Trigger::MasterDeath
        } else if row.flag("ProximityActivateOnAbsence") {
            Trigger::Alone
        } else if row.num("ActiveAfterTakingDamage") > 0.0 {
            Trigger::Hurt(row.ms("ActiveAfterTakingDamage"))
        } else if row.flag("ActiveOnBecomingTargetable") {
            Trigger::Surface
        } else {
            Trigger::Always
        };
        let spell = |key: &str| -> Result<Option<Arc<Spell>>, Error> {
            match row.text(key) {
                "" => Ok(None),
                name => {
                    let level = row.num(&format!("{key}Level")).max(1.0) as u32;
                    self.spell(name, level.min(self.levels("spells", name).max(1)))
                        .map(Some)
                }
            }
        };
        let (aura, own, poison) = (
            spell("AuraSpell")?,
            spell("SelfSpell")?,
            spell("PoisonOnHitSpell")?,
        );
        for s in [&aura, &own, &poison].into_iter().flatten() {
            warnings.extend(s.warnings.iter().cloned());
        }
        let mut attack = self.attack(row, false)?;
        attack.poison = poison.map(|p| (p, row.ms("PoisonOnHitDuration")));
        if row.num("ExtraDamagePercentageAgainstTarget") > 0.0 {
            attack.extra_target = prefer(row.text("ExtraDamageTarget"), "");
            attack.extra_mult = 1.0 + row.num("ExtraDamagePercentageAgainstTarget") / 100.0;
        }
        let shot = match row.text("ProjectileOnActivation") {
            "" => None,
            _ if row.num("Damage") == 0.0 => {
                warnings.insert(format!("{name}: its thrown object isn't simulated"));
                None
            }
            p => {
                let mut shot = attack.clone();
                shot.projectile = self.projectile(p)?;
                shot.damage = [row.num("Damage"); 3];
                shot.air = true;
                shot.ground = true;
                let extra = row.tiles("PenetratingExtraRange");
                shot.pierce = (extra > 0.0).then(|| (row.tiles("PenetratingRadius"), extra));
                Some(shot)
            }
        };
        let changes = [
            "AttackRange",
            "AttackSpeed",
            "DPS",
            "DamageRadius",
            "DamagePermilHp",
            "FrostOnHitTime",
            "PoisonOnHitDuration",
            "ExtraDamagePercentageAgainstTarget",
            "ChainAttackDepth",
            "Projectile",
        ];
        let replaces = shot.is_none() && changes.iter().any(|k| !matches!(row.text(k), "" | "0"));
        // Copied troops have the hero's troop level in the lab, which we don't
        // know. The table's level or the hero's level by tens is close.
        let troop_level = match row.num("TroopLevel") as u32 {
            0 => 1 + owner / 10,
            level => level,
        };
        let spawn = self.spawn(
            row.text("SpawnedTroop"),
            troop_level,
            row.num("TroopCount"),
            1.0,
        )?;
        if spawn.is_some() && row.num("TroopLevel") == 0.0 {
            warnings.insert(format!("{name}: level of the spawned troops is a guess"));
        }
        let length = row.ms("DeactivateAfterTime");
        let given = row.text("GivenAbility");
        // Like speed and damage for the King's Barbarians.
        let gift = if row.flag("GiveAbilityToSpawnedTroop") && self.has("special_abilities", given)
        {
            let level = row.num("GivenAbilityLevel").max(1.0) as u32;
            let (gift, more) = self.ability(given, level, owner)?;
            warnings.extend(more);
            Some(Arc::new(gift))
        } else {
            None
        };
        let regen_ms = row.num("RegenerationTimeBetweenHitsMS").max(1.0);
        let ability = Ability {
            trigger,
            delay: row.ms("PreActivationDelayTime"),
            length: (length != 0).then_some(length.max(1)),
            hits: (row.num("DeactivateAfterNumberOfHits") > 0.0)
                .then(|| row.num("DeactivateAfterNumberOfHits") as u32),
            uses: row.num("MaxActivations").max(1.0) as u32,
            speed: row.tiles("SpeedBoost"),
            damage: row.num("BoostDamagePercentage") / 100.0,
            haste: row.num("BoostAttackSpeedPercentage") / 100.0,
            flat: row.num("ExtraDamageFlat"),
            invisible: row.flag("IsInvisible"),
            untouchable: row.flag("Untargetable"),
            shield: row.num("ShieldProtectionPercent") / 100.0,
            heal: row.num("HealOnActivation"),
            regen: row.num("Regeneration") * 1000.0 / regen_ms,
            leech: (-row.num("SelfDamagePerHit")).max(0.0),
            alone_radius: row.tiles("ProximityRadius"),
            idle: row.flag("DisableAttacking"),
            ends_battle_for_unit: row.flag("SelfDestruct"),
            stun_ms: row.ms("StunTargetOnActivateTime"),
            aura,
            spell: own,
            spawn,
            spawn_batch: row.num("SpawnnedTroopsPerHit").max(1.0) as u32,
            spawn_ms: row.ms("SpawnDelayBetweenHitsMS"),
            spawn_per_damage: row.num("SpawnnedTroopsPerDamage"),
            gift,
            attack: replaces.then(|| Arc::new(attack)),
            shot: shot.map(Arc::new),
            extra: None,
        };
        Ok((ability, warnings))
    }

    fn read_unit(&self, table: &'static str, name: &str, level: u32) -> Result<Unit, Error> {
        let row = self.row(table, name, level)?;
        let builder = is_builder(row);
        let mut warnings = notes(name, row, &format!("{ATTACK} {UNIT}"));
        if builder {
            let known = format!("{ATTACK} {UNIT} {}", builder::UNIT);
            warnings = notes(name, row, &known);
        }
        let mut ready_ms = 0;
        let kind = match table {
            "heroes" => Kind::Hero,
            "pets" => Kind::Pet,
            _ if row.text("ProductionBuilding").contains("Workshop") => Kind::Siege,
            _ => Kind::Troop,
        };
        let mut abilities = Vec::new();
        let levels = row.list("SpecialAbilitiesLevel");
        for (i, ability) in row.list("SpecialAbilities").into_iter().enumerate() {
            let level = levels.get(i).and_then(|l| l.parse().ok()).unwrap_or(1);
            let (ability, more) = if !builder {
                self.ability(ability, level, level)?
            } else if let Some(wait) = self.waits(ability) {
                ready_ms = wait;
                continue;
            } else {
                self.builder_ability(ability, level)?
            };
            warnings.extend(more);
            abilities.push(ability);
        }
        let aura = match row.text("AuraSpell") {
            "" => None,
            aura => Some(self.spell(aura, row.num("AuraSpellLevel").max(1.0) as u32)?),
        };
        // Level names a troop of the same level if the table has one.
        let second = row.text("SecondaryTroop");
        let distance = row.tiles("SecondarySpawnDist");
        let mut death_spawn = self.spawn(second, level, row.num("SecondaryTroopCnt"), distance)?;
        let evolved = row.text("EvolveToCharacter");
        if death_spawn.is_none() {
            death_spawn = self.spawn(evolved, level, 1.0, 0.0)?;
        }
        let mut bunker = Vec::new();
        for (i, troop) in row.list("BunkerTroops").into_iter().enumerate() {
            let count = row.num(&format!("BunkerTroopCount{}", i + 1));
            bunker.extend(self.spawn(troop, level, count, row.tiles("BunkerSpawnDist"))?);
        }
        let summon = match self.spawn(
            row.text("SummonTroop"),
            row.num("SummonLevel") as u32,
            1.0,
            1.0,
        )? {
            None => None,
            Some(s) => Some(Summon {
                unit: s.unit,
                count: row.num("SummonTroopCount").max(1.0) as u32,
                limit: row.num("SummonLimit").max(1.0) as u32,
                // In the Builder Base it counts from the start of one summoning to the next.
                cooldown: row.ms("SummonCooldown") - if builder { row.ms("SummonTime") } else { 0 },
                time: row.ms("SummonTime"),
                first: if builder { tuning::FIRST_SUMMON_MS } else { 0 },
                at_target: builder && row.flag("SpawnOnAttack"),
            }),
        };
        for u in death_spawn
            .iter()
            .chain(&bunker)
            .map(|s| &s.unit)
            .chain(summon.iter().map(|s| &s.unit))
        {
            warnings.extend(u.warnings.iter().cloned());
        }
        if row.num("Damage2") > 0.0 && row.num("Damage2FalloffEnd") == 0.0 {
            warnings.insert(format!("{name}: its second damage circle isn't simulated"));
        }
        let mut attack = self.attack(row, false)?;
        attack.poison = abilities
            .iter()
            .find_map(|a| a.attack.as_ref()?.poison.clone());
        // An ability that only adds poison doesn't replace the attack.
        for a in &mut abilities {
            if a.attack
                .as_ref()
                .is_some_and(|x| x.poison.is_some() && x.range == 0.0 && x.damage[0] == 0.0)
            {
                a.attack = None;
            }
        }
        let interval = row.num("LoseHpInterval").max(1.0);
        let wall_weight = row.num("WallMovementCost");
        let housing = row.num("HousingSpace");
        Ok(Unit {
            name: name.into(),
            level: if builder {
                row.num("VisualLevel").max(1.0) as u32
            } else {
                level
            },
            kind,
            hp: row.num("Hitpoints"),
            speed: row.tiles("Speed"),
            housing,
            flying: row.flag("IsFlying"),
            steady: row.flag("AvoidNoiseInAttackPositionSelection"),
            underground: row.flag("IsUnderground"),
            attack: Arc::new(attack),
            idle_ms: if row.ms("SpawnIdle") > 0 {
                row.ms("SpawnIdle")
            } else {
                tuning::DEPLOY_IDLE_MS
            },
            walk_to_town_hall: row.text("PreferredMovementTarget") == "Town Hall",
            shoots_moving: row.flag("CanAttackWhileMoving"),
            wall_weight: if row.flag("IsJumper") {
                tuning::JUMP_WEIGHT
            } else if wall_weight > 0.0 {
                wall_weight
            } else {
                tuning::WALL_WEIGHT
            },
            opens_castle: !row.flag("DoesNotOpenCC"),
            // Pets and some spawned troops walk over traps.
            triggers_traps: row.flag("TriggersTraps"),
            healable: !row.flag("ImmuneToHealing"),
            heal_weight: row
                .contains_key("HealerWeight")
                .then(|| row.num("HealerWeight")),
            group_weight: row.num("EnemyGroupWeight"),
            prefers_heroes: row.flag("PreferHeroes"),
            leaves: (row.num("DieDamage") > 0.0).then(|| Blast {
                damage: row.num("DieDamage"),
                radius: row.tiles("DieDamageRadius"),
                delay: row.ms("DieDamageDelay"),
                hits_air: row.flag("DieDamageAffectsAir"),
            }),
            death_spawn,
            spawn_on_attack: row.flag("SpawnOnAttack"),
            evolve_ms: row.ms("EvolveTime"),
            bunker,
            bunker_ms: row.ms("BunkerDegenerationTime"),
            summon,
            decay: row.num("LoseHpPerTick") * 1000.0 / interval,
            aura,
            crew: builder.then(|| self.crewman(row, &abilities, ready_ms)),
            abilities,
            warnings,
        })
    }

    fn read_spell(&self, name: &str, level: u32) -> Result<Spell, Error> {
        const KNOWN: &str = "HousingSpace DeployTimeMS ChargingTimeMS HitTimeMS BoostTimeMS SpeedBoost \
         SpeedBoost2 DamageBoostPercent BuildingDamageBoostPercent Damage Radius NumberOfHits \
         TimeBetweenHitsMS FreezeTimeMS FreezeOuterTimeMS FreezePercent StunTimeMS JumpBoostMS \
         TroopDamagePermil BuildingDamagePermil PreferredTarget PreferredTargetDamageMod HeroDamageMultiplier \
         PoisonDPS PoisonIncreaseSlowly PoisonAffectAir AttackSpeedBoost BoostLinkedToPoison BoostDefenders \
         InvisibilityTime ShieldTime ShieldProtectionPercent ImmortalTime ExtraHealthPermil ExtraHealthMin \
         ExtraHealthMax DuplicateHousing DuplicateLifetime RecallHousing ResurrectHitpointPercentage \
         TargetingRadius TargetedProjectile SummonTroop UnitsToSpawn SpawnUpgradeLevel SpawnDuration \
         SpawnFirstGroupSize DestroyWalls MinRadius MinDamage ConeAngle DoesNotAffectOwner ImmunitySiegeMachines \
         ImmunityHeroes ImmunityOtherCharacters ImmunityTH_CC ImmunityStorages ImmunityWalls \
         ImmunityOtherBuildings ImmunityTotems ImmunityGuardians Overgrowth TornadoSpeedTowardsCenter \
         FalloffDamageNotAppliedInsideMinRadius NumTombStones";
        let row = self.row("spells", name, level)?;
        let mut spawns = Vec::new();
        let (counts, levels) = (row.list("UnitsToSpawn"), row.list("SpawnUpgradeLevel"));
        for (i, troop) in row.list("SummonTroop").into_iter().enumerate() {
            let at = |l: &[&str]| l.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
            spawns.extend(self.spawn(
                troop,
                at(&levels) as u32,
                at(&counts),
                row.tiles("Radius"),
            )?);
        }
        let mut warnings = notes(name, row, KNOWN);
        for s in &spawns {
            warnings.extend(s.unit.warnings.iter().cloned());
        }
        let speed = |key: &str| {
            let v = row.num(key);
            // Boosts add speed, slowdowns take a share.
            if v < 0.0 {
                v / 100.0
            } else {
                v * tuning::SPELL_SPEED_UNIT
            }
        };
        let damage = row.num("Damage");
        Ok(Spell {
            name: name.into(),
            housing: row.num("HousingSpace"),
            first_ms: row.ms("DeployTimeMS") + row.ms("HitTimeMS"),
            pulses: row.num("NumberOfHits").max(1.0) as u32,
            pulse_ms: row.ms("TimeBetweenHitsMS"),
            radius: row.tiles("Radius"),
            damage,
            min_damage: row.num("MinDamage"),
            min_radius: row.tiles("MinRadius"),
            cone: row.num("ConeAngle") > 0.0,
            hero_mult: percent(row.num("HeroDamageMultiplier"), 1.0),
            wall_mult: if row.text("PreferredTarget") == "Wall" {
                row.num("PreferredTargetDamageMod").max(1.0)
            } else {
                1.0
            },
            share_buildings: row.num("BuildingDamagePermil") / 1000.0,
            share_troops: row.num("TroopDamagePermil") / 1000.0,
            freeze_ms: row.ms("FreezeTimeMS"),
            freeze: percent(row.num("FreezePercent"), 1.0),
            stun_ms: row.ms("StunTimeMS"),
            boost_ms: row.ms("BoostTimeMS"),
            speed: speed("SpeedBoost"),
            speed_picky: speed("SpeedBoost2"),
            rage: row.num("DamageBoostPercent") / 100.0,
            rage_buildings: row.num("BuildingDamageBoostPercent") / 100.0,
            haste: row.num("AttackSpeedBoost") / 100.0,
            poison: row.num("PoisonDPS"),
            poison_slow: row.flag("PoisonIncreaseSlowly"),
            jump_ms: row.ms("JumpBoostMS"),
            hide_ms: row.ms("InvisibilityTime"),
            shield_ms: row.ms("ShieldTime"),
            shield: row.num("ShieldProtectionPercent") / 100.0,
            undying_ms: row.ms("ImmortalTime"),
            extra_health: row.num("ExtraHealthPermil") / 1000.0,
            extra_max: row.num("ExtraHealthMax"),
            breaks_walls: row.flag("DestroyWalls"),
            for_defenders: row.flag("BoostDefenders"),
            clone_housing: row.num("DuplicateHousing"),
            clone_ms: row.ms("DuplicateLifetime"),
            recall_housing: row.num("RecallHousing"),
            revive: row.num("ResurrectHitpointPercentage") / 100.0,
            revive_radius: row.tiles("TargetingRadius"),
            tornado: row.tiles("TornadoSpeedTowardsCenter"),
            spawns,
            spawn_ms: row.ms("SpawnDuration"),
            spawn_first: row.num("SpawnFirstGroupSize").max(1.0) as u32,
            ground_only: false,
            not_owner: row.flag("DoesNotAffectOwner"),
            immune: Immune {
                siege: row.flag("ImmunitySiegeMachines"),
                heroes: row.flag("ImmunityHeroes"),
                troops: row.flag("ImmunityOtherCharacters"),
                town_hall_castle: row.flag("ImmunityTH_CC"),
                storages: row.flag("ImmunityStorages"),
                walls: row.flag("ImmunityWalls"),
                buildings: row.flag("ImmunityOtherBuildings"),
            },
            warnings,
        })
    }

    fn read_building(&self, name: &str, level: u32) -> Result<Building, Error> {
        const KNOWN: &str = "BuildingClass SecondaryTargetingClass Width Height BuildingW BuildingH Hitpoints \
         MaxStoredGold MaxStoredElixir MaxStoredDarkElixir ResourceMax LootOnDestruction Bunker HousingSpace \
         Hidden TriggerRadius AltAttackMode AltAttackRange AltAttackSpeed AltDPS AltCoolDownOverride \
         AltAirTargets AltGroundTargets AltMultiTargets AltNumMultiTargets AltBurstCount AltBurstDelay \
         DieDamage DieDamageRadius DieDamageDelay Weapon WakeUpSpace WakeUpSpeed ActivateCombatOnDamageTaken \
         ActivateAfterSeconds CombatActivationDelay ActivatedCombatAddBuildingClass UnlockWeaponMode \
         AlternatePickNewTargetDelay DefenceTroopLevel SpikeCooldownMS SpikeDamagePermilHp ReflectsDamage";
        let row = self.row("buildings", name, level)?;
        let builder = is_builder(row);
        let mut warnings = notes(name, row, &format!("{ATTACK} {KNOWN}"));
        if builder {
            let known = format!("{ATTACK} {KNOWN} {}", builder::BUILDING);
            warnings = notes(name, row, &known);
        }
        let can_shoot = |r: &Row| {
            r.num("DPS") != 0.0 || r.num("Damage") != 0.0 || r.num("ShockwavePushStrength") > 0.0
        };
        let mut attack = if can_shoot(row) {
            Some(self.attack(row, false)?)
        } else {
            None
        };
        let alt = if attack.is_some() && row.flag("AltAttackMode") {
            Some(self.attack(row, true)?)
        } else {
            None
        };
        let mut blast_row = row;
        let mut blast_spell = None;
        let weapon = row.text("Weapon");
        if !weapon.is_empty() {
            let gun = self.row("weapons", weapon, 1)?;
            warnings.extend(notes(
                weapon,
                gun,
                &format!("{ATTACK} DieDamage DieDamageRadius DieDamageDelay DieDamageSpell"),
            ));
            attack = can_shoot(gun)
                .then(|| self.attack(gun, false))
                .transpose()?;
            blast_row = gun;
            if !gun.text("DieDamageSpell").is_empty() {
                blast_spell = Some(self.spell(gun.text("DieDamageSpell"), 1)?);
            }
        }
        let mut spell_mode = Vec::new();
        // Each level's row only names the mode it adds.
        let mut modes: Vec<String> = Vec::new();
        for level in 1..=level {
            for mode in self.row("buildings", name, level)?.list("UnlockWeaponMode") {
                if !modes.iter().any(|m| m == mode) {
                    modes.push(mode.into());
                }
            }
        }
        for mode in &modes {
            let gun = self.row("weapons", mode, 1)?;
            let shot = self.row("projectiles", gun.text("Projectile"), 1)?;
            let spell = shot.text("HitSpell");
            if spell.is_empty() {
                warnings.insert(format!("{mode} isn't simulated"));
                continue;
            }
            let level = level.min(self.levels("spells", spell));
            spell_mode.push((
                mode.clone(),
                if gun.flag("AirTargets") {
                    self.spell(spell, level)?
                } else {
                    let mut spell = (*self.spell(spell, level)?).clone();
                    spell.ground_only = true;
                    Arc::new(spell)
                },
                gun.ms("AttackSpeed"),
                gun.tiles("AttackRange"),
            ));
        }
        let spikes = if row.flag("ReflectsDamage") {
            let mut spike = self.attack(row, false)?;
            spike.share = row.num("SpikeDamagePermilHp") / 1000.0;
            Some((Arc::new(spike), row.ms("SpikeCooldownMS")))
        } else {
            None
        };
        // The Revenge Tower gets stronger the more is destroyed.
        let mut tiers = Vec::new();
        let levels = row.list("SpecialAbilitiesLevel");
        for (i, tier) in row.list("SpecialAbilities").into_iter().enumerate() {
            let level = levels.get(i).and_then(|l| l.parse().ok()).unwrap_or(1);
            let change = self.row("special_abilities", tier, level)?;
            if change.num("DeactivateAfterNumBuildingsDestroyed") == 0.0 {
                continue;
            }
            let mut full = row.clone();
            full.extend(change.iter().map(|(k, v)| (k.clone(), v.clone())));
            let shoots = !change.flag("DisableAttacking");
            tiers.push((
                Since::Destroyed(change.num("ActiveAfterNumBuildingsDestroyed") as u32),
                shoots
                    .then(|| self.attack(&full, false).map(Arc::new))
                    .transpose()?,
            ));
        }
        let size = row.num("Width");
        let solid = row.num("BuildingW");
        let kind = class(row.text("BuildingClass"));
        let also = match row.text("SecondaryTargetingClass") {
            "" => None,
            c => Some(class(c)),
        };
        let mut out = Building {
            name: name.into(),
            level,
            size,
            // The table makes the Laboratory solid to its edge, but recorded
            // Giants squeeze through between one and a wall right next to it.
            solid: if solid > 0.0 && kind != Class::Wall {
                solid.min(size - 1.0)
            } else {
                size
            },
            hp: row.num("Hitpoints"),
            class: kind,
            also,
            hidden: row.flag("Hidden"),
            trigger: row.tiles("TriggerRadius"),
            attack: attack.map(Arc::new),
            alt: alt.map(Arc::new),
            blast: (blast_row.num("DieDamage") > 0.0).then(|| Blast {
                damage: blast_row.num("DieDamage"),
                radius: blast_row.tiles("DieDamageRadius"),
                delay: blast_row.ms("DieDamageDelay"),
                hits_air: blast_row.flag("AirTargets") || !weapon.is_empty(),
            }),
            blast_spell,
            wake_housing: row.num("WakeUpSpace"),
            wake_damaged: row.flag("ActivateCombatOnDamageTaken")
                || row.num("ActivateCombatOnDamageTaken") > 0.0,
            wake_ms: row.ms("ActivateAfterSeconds") * 1000,
            counts_as_defense_awake: row.text("ActivatedCombatAddBuildingClass") == "Defense",
            spell_mode,
            gold: row.num("MaxStoredGold"),
            elixir: row.num("MaxStoredElixir"),
            dark: row.num("MaxStoredDarkElixir"),
            collects: match row.text("ProducesResource") {
                "" => None,
                r => Some((r.to_string(), row.num("ResourceMax"))),
            },
            loot_when_destroyed: row.flag("LootOnDestruction"),
            spikes,
            tiers,
            guards: Vec::new(),
            leaves: None,
            warnings,
        };
        if builder {
            self.builder_building(row, &mut out)?;
        }
        Ok(out)
    }

    /// What stands on a Crafting Station, by the names in the table of archetypes,
    /// like "Cake Thrower". All three of its modules have the same level.
    fn read_crafted(&self, name: &str, level: u32) -> Result<Building, Error> {
        let archetype = self.row("seasonal_defense_archetypes", name, 1)?;
        let step = |part: &str| -> Result<Row, Error> {
            let modules = archetype.list("Modules");
            let module = modules
                .iter()
                .find(|m| m.ends_with(&format!("{part}Module")));
            let module = module.ok_or_else(|| Error(format!("{name} has no {part} module")))?;
            let row = self.row("seasonal_defense_modules", module, level)?;
            let ability = row.text("SpecialAbility");
            Ok(self.row("special_abilities", ability, level)?.clone())
        };
        // Its look and main row change with the sum of the modules' levels.
        let steps = archetype.list("TotalModuleLevelThresholds");
        let total = 3.0 * level as f32;
        let stage = steps
            .iter()
            .filter(|s| s.parse().is_ok_and(|s: f32| total > s))
            .count() as u32;
        let main = archetype.text("SpecialAbility");
        let stage = (stage + 1).min(self.levels("special_abilities", main));
        let mut row = self.row("special_abilities", main, stage)?.clone();
        let (health, attack, effect) = (step("HP")?, step("Attack")?, step("Effect")?);
        // The effect of a Minion Hive has a damage of 1 that isn't meant.
        row.extend(effect.iter().map(|(k, v)| (k.clone(), v.clone())));
        row.extend(attack.iter().map(|(k, v)| (k.clone(), v.clone())));
        let mut gun = self.attack(&row, false)?;
        if !row.text("PoisonOnHitSpell").is_empty() {
            let poison = self.spell(
                row.text("PoisonOnHitSpell"),
                row.num("PoisonOnHitSpellLevel").max(1.0) as u32,
            )?;
            gun.poison = Some((poison, row.ms("PoisonOnHitDuration")));
        }
        let over = row.num("HitSpellLevelOverride");
        if let Some(shot) = &mut gun.projectile
            && let Some(spell) = &shot.hit_spell
            && over > 0.0
        {
            shot.hit_spell = Some(self.spell(&spell.name.clone(), over as u32)?);
        }
        let mut out = self.read_building("Crafting Station", 1)?;
        out.warnings.clear();
        if row.contains_key("AmmoCount") {
            out.warnings
                .insert(format!("{name}: AmmoCount isn't simulated"));
        }
        // The Hot Candle melts and reaches fewer at once.
        let levels = row.list("ExtraAbilityLevels");
        for (i, later) in row.list("ExtraAbilities").into_iter().enumerate() {
            let level = levels.get(i).and_then(|l| l.parse().ok()).unwrap_or(1);
            let change = self.row("special_abilities", later, level)?;
            let mut gun = gun.clone();
            gun.targets = change.num("NumMultiTargets").max(1.0) as usize;
            let from = change.num("ActiveAfterBattleBegin") as i32;
            out.tiers.push((Since::Time(from), Some(Arc::new(gun))));
        }
        (out.name, out.level) = (name.into(), level);
        (out.hp, out.attack) = (health.num("HealthOverride"), Some(Arc::new(gun)));
        Ok(out)
    }

    fn read_trap(&self, name: &str, level: u32) -> Result<Trap, Error> {
        const KNOWN: &str = "Damage DamageRadius TriggerRadius Width Height Passable MinTriggerHousingLimit \
         EjectHousingLimit EjectWhenKilling AttemptEjectBeforeDamage EjectRadius TargetHighestHousing AirTrigger \
         GroundTrigger Projectile Spell SpawnedCharGround SpawnedCharAir NumSpawns SpawnInitialDelayMs \
         TimeBetweenSpawnsMs SpawnLvl HeroDamageReductionPercent PetDamageReductionPercent \
         SiegeDamageReductionPercent DurationMS SpeedMod Pushback PushbackHousingLimit TriggerTickModulo \
         RadialThrowDistance RadialThrowRadius ThrowDistance";
        let row = self.row("traps", name, level)?;
        let mut warnings = notes(name, row, KNOWN);
        if is_builder(row) {
            warnings = notes(name, row, &format!("{KNOWN} {}", builder::TRAP));
        }
        if row.num("RadialThrowDistance") > 10.0 {
            warnings.insert(format!("{name}: it doesn't throw troops around"));
        }
        let spell = match row.text("Spell") {
            "" => None,
            s => Some(self.spell(s, level.min(self.levels("spells", s)))?),
        };
        let spawn = |key: &str| {
            self.spawn(
                row.text(key),
                row.num("SpawnLvl") as u32,
                row.num("NumSpawns"),
                0.5,
            )
        };
        let shot = self.projectile(row.text("Projectile"))?;
        let is_spring = row.flag("EjectWhenKilling");
        let mut trap = Trap {
            name: name.into(),
            size: row.num("Width"),
            radius: row.tiles("TriggerRadius"),
            delay: (row.num("ActionFrame") * 1000.0 / tuning::TRAP_FPS) as i32,
            damage: row.num("Damage"),
            splash: row.tiles("DamageRadius"),
            air: row.flag("AirTrigger"),
            ground: row.flag("GroundTrigger"),
            min_housing: row.num("MinTriggerHousingLimit"),
            eject: row.num("EjectHousingLimit"),
            is_spring,
            single: row.num("DamageRadius") == 0.0,
            shot_speed: shot.map_or(0.0, |p| p.speed),
            reduce_heroes: row.num("HeroDamageReductionPercent") / 100.0,
            spell,
            spawn: spawn("SpawnedCharGround")?,
            spawn_air: spawn("SpawnedCharAir")?,
            spawn_first_ms: row.ms("SpawnInitialDelayMs"),
            spawn_ms: row.ms("TimeBetweenSpawnsMs"),
            by_mode: false,
            pushback: 0.0,
            push_housing: 0.0,
            throw: None,
            warnings,
        };
        if is_builder(row) {
            self.builder_trap(row, &mut trap);
        }
        Ok(trap)
    }

    /// A hero with equipment: names and levels.
    pub(crate) fn hero(
        &self,
        name: &str,
        level: u32,
        items: &[(String, u32)],
        town_hall: Option<u32>,
    ) -> Result<Unit, Error> {
        let mut unit = (*self.unit("heroes", name, level)?).clone();
        let mut heal = 0.0;
        for (item, item_level) in items {
            let row = self.row("character_items", item, *item_level)?;
            if !row.list("AllowedCharacters").contains(&name) {
                return Err(Error(format!("{name} can't use {item}")));
            }
            const KNOWN: &str = "MainAbilities MainAbilityLevels ExtraAbilities ExtraAbilityLevels HitPoints \
             DPS AttackSpeedPercentage HealOnActivation";
            unit.warnings.extend(notes(item, row, KNOWN));
            unit.hp += row.num("HitPoints");
            heal += row.num("HealOnActivation");
            let a = Arc::make_mut(&mut unit.attack);
            let faster = 1.0 + row.num("AttackSpeedPercentage") / 100.0;
            a.period = (a.period as f32 / faster) as i32;
            a.windup = (a.windup as f32 / faster) as i32;
            // `DPS` is per second, so it counts with the hero's attack speed.
            let extra = row.num("DPS") * a.period as f32 / 1000.0;
            a.damage = a.damage.map(|d| d + extra);
            for kind in ["Main", "Extra"] {
                let names = row.list(&format!("{kind}Abilities"));
                let levels_key = if kind == "Main" {
                    "MainAbilityLevels"
                } else {
                    "ExtraAbilityLevels"
                };
                let levels = row.list(levels_key);
                for (i, ability) in names.into_iter().enumerate() {
                    let at = levels.get(i).and_then(|l| l.parse().ok()).unwrap_or(1);
                    let (ability, more) = self.ability(ability, at, level)?;
                    unit.warnings.extend(more);
                    unit.abilities.push(ability);
                }
            }
        }
        if let Some(a) = unit
            .abilities
            .iter_mut()
            .find(|a| a.trigger == Trigger::Player)
        {
            a.heal += heal;
        }
        // Below Town Hall 7 heroes only have a part of their stats.
        if let Some(town_hall) = town_hall {
            let row = self.row("townhall_levels", &town_hall.to_string(), 1)?;
            let part = percent(row.num("ScaleByTHPercent"), 1.0);
            unit.hp *= part;
            let a = Arc::make_mut(&mut unit.attack);
            a.damage = a.damage.map(|d| d * part);
            unit.abilities.iter_mut().for_each(|a| a.heal *= part);
        }
        Ok(unit)
    }
}

fn notes(name: &str, row: &Row, known: &str) -> BTreeSet<String> {
    let note = |column: String| format!("{name}: {column} isn't simulated");
    unknown(row, known).into_iter().map(note).collect()
}
