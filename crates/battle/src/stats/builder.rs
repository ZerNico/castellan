//! What only the Builder Base has: camps, abilities that come back, bursts, throws.

use std::collections::BTreeSet;
use std::sync::Arc;

use coc_assets::Row;

use super::{Ability, Attack, Building, Spawn, Trap, Trigger, Unit};
use crate::data::{Cells, GameData};
use crate::{Error, tuning};

/// Whether a row is something of the Builder Base.
pub(super) fn is_builder(row: &Row) -> bool {
    row.num("VillageType") == 1.0
}

/// What a troop or hero of the Builder Base has besides the usual.
#[derive(Clone, Debug, Default)]
pub(crate) struct Crewman {
    /// How many of them are in a camp.
    pub camp: u32,
    /// From landing until its ability can be used.
    pub ready_ms: i32,
    /// Goes on to the second village although it wasn't in a camp, like a Hog Rider.
    pub carries: bool,
    /// Walls are targets like all buildings, if they're part of a line.
    pub hits_walls: bool,
    /// How many times its ability can be charged, and how long each takes.
    pub charges: u32,
    pub charge_ms: i32,
}

/// What an ability of the Builder Base has besides the usual.
#[derive(Clone, Debug, Default)]
pub(crate) struct Extra {
    pub cooldown: i32,
    /// The charge it belongs to, 0 for troops.
    pub charge: u32,
    pub on_death: bool,
    /// Goes on until it's used again.
    pub toggles: bool,
    /// How long the unit stands still once it ends.
    pub wind_down: i32,
    /// The unit moves this fast while it's active.
    pub dash: Option<f32>,
    /// The unit doesn't move while it's active.
    pub roots: bool,
    /// Its spell gets stronger with the unit's own damage.
    pub boosted: bool,
}

/// How a trap throws units: how far, for how long, and housing at most of each and of all.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Throw {
    pub tiles: f32,
    pub ms: i32,
    pub each: f32,
    pub all: f32,
}

const EXTRA: &str = "ActivationCooldown DeactivateAfterPlayerInput TriggerCooldownOnDeactivation \
 ActiveOnExtraPowerLevel ActivationCanOverrideActiveAbility PreDeactivationDelayTime Speed StunOnHitTime \
 CreateAoEFromRange ActiveAfterPlaceCommand";
pub(super) const UNIT: &str = "NoDefence TargetKilledCooldownTimer PickNewTargetAfterPushback \
 CarryOverToNextStage ForceTopLayerWhenSleep";
pub(super) const BUILDING: &str = "SecondaryTroop SecondaryTroopCnt SecondaryTroopLvl DefenceTroopCount \
 DefenceTroopCharacter DefenceTroopCharacter2 HealthRecoveryPercent MaxStoredGold2 MaxStoredElixir2 Stage \
 PushbackTime";
pub(super) const TRAP: &str = "EjectVictims PushbackTime";

impl GameData {
    pub(super) fn builder_attack(&self, row: &Row, alt: bool, attack: &mut Attack) {
        // The pause between two volleys begins after the last shot.
        attack.period += (attack.burst - 1) * attack.burst_ms;
        // For what shoots it's how long the first shot takes, not a head start: a Cannon Cart
        // shoots 0.4 s after landing. Bats have it, too, but theirs couldn't be measured.
        let first = row.ms("NewTargetAttackDelay");
        let name = row.text(if alt { "AltProjectile" } else { "Projectile" });
        let (Some(shot), Ok(row)) = (&mut attack.projectile, self.row("projectiles", name, 1))
        else {
            return;
        };
        if first > 0 {
            attack.head_start = attack.windup - first;
        }
        shot.scatter = row.tiles("TargetPosRandomRadius");
        if row.flag("HitSpellInheritAffectType")
            && !attack.air
            && let Some(spell) = &mut shot.hit_spell
        {
            Arc::make_mut(spell).ground_only = true;
        }
    }

    pub(super) fn builder_ability(
        &self,
        name: &str,
        level: u32,
    ) -> Result<(Ability, BTreeSet<String>), Error> {
        let (mut ability, mut warnings) = self.ability(name, level, level)?;
        let known = |w: &String| {
            let mut columns = EXTRA.split_whitespace();
            columns.any(|column| *w == format!("{name}: {column} isn't simulated"))
        };
        warnings.retain(|w| !known(w));
        let level = level.clamp(1, self.levels("special_abilities", name).max(1));
        let row = self.row("special_abilities", name, level)?;
        let cooldown = row.ms("ActivationCooldown");
        if cooldown > 0 && row.num("MaxActivations") == 0.0 {
            ability.uses = u32::MAX;
        }
        let toggles = row.flag("DeactivateAfterPlayerInput");
        if toggles {
            ability.length = None;
        }
        let stun_ms = row.ms("StunOnHitTime");
        if ability.attack.is_none() && (stun_ms > 0 || row.num("Damage") > 0.0) {
            ability.attack = Some(Arc::new(self.attack(row, false)?));
        }
        if let Some(attack) = &mut ability.attack {
            let attack = Arc::make_mut(attack);
            attack.stun_ms = stun_ms;
            // The Cannon Cart's shells only do what their splash does.
            attack.only_spell = attack.damage[0] == 0.0
                && attack.projectile.as_ref().is_some_and(|p| {
                    let spell = p.hit_spell.as_ref();
                    spell.is_some_and(|spell| spell.damage > 0.0)
                });
        }
        let speed = row.tiles("Speed");
        ability.extra = Some(Extra {
            cooldown,
            charge: row.num("ActiveOnExtraPowerLevel") as u32,
            on_death: row.flag("SimulatePlayerInputOnDeath"),
            toggles,
            wind_down: row.ms("PreDeactivationDelayTime"),
            dash: (speed > 0.0).then_some(speed),
            roots: row.flag("CreateAoEFromRange"),
            boosted: row.flag("SpellsBoostedByParent"),
        });
        Ok((ability, warnings))
    }

    /// Whether an ability only says how long another one can't be used after landing.
    pub(super) fn waits(&self, ability: &str) -> Option<i32> {
        let row = self.row("special_abilities", ability, 1).ok()?;
        row.flag("IsPlaceholder")
            .then(|| row.ms("ActivationCooldown"))
    }

    pub(super) fn crewman(&self, row: &Row, abilities: &[Ability], ready_ms: i32) -> Crewman {
        let extras = || abilities.iter().filter_map(|a| a.extra.as_ref());
        let charged = || extras().filter(|e| e.charge > 0);
        let charge_ms = |e: &Extra| (e.cooldown as f32 * tuning::CHARGE_SHARE) as i32;
        Crewman {
            camp: row.num("UnitsInCamp").max(1.0) as u32,
            ready_ms,
            carries: row.flag("CarryOverToNextStage"),
            hits_walls: row.flag("PreferredTargetNoTargeting"),
            charges: charged().map(|e| e.charge).max().unwrap_or(0),
            charge_ms: charged().map(charge_ms).max().unwrap_or(0),
        }
    }

    /// Who guards a building, and who comes out of it once it's destroyed.
    pub(super) fn builder_building(&self, row: &Row, out: &mut Building) -> Result<(), Error> {
        let level = |key: &str| row.num(key) as u32;
        for key in ["DefenceTroopCharacter", "DefenceTroopCharacter2"] {
            let guard = self.spawn(row.text(key), level("DefenceTroopLevel"), 1.0, 0.0)?;
            out.guards.extend(guard.map(|guard| {
                // Those that defend neither rage nor hide.
                let mut unit = (*guard.unit).clone();
                unit.abilities.clear();
                Arc::new(unit)
            }));
        }
        let (name, count) = (row.text("SecondaryTroop"), row.num("SecondaryTroopCnt"));
        out.leaves = self.spawn(
            name,
            level("SecondaryTroopLvl"),
            count,
            tuning::OUTPOST_SPREAD,
        )?;
        let come = out.leaves.iter().map(|s: &Spawn| &s.unit);
        for unit in come.chain(&out.guards) {
            out.warnings.extend(unit.warnings.iter().cloned());
        }
        Ok(())
    }

    pub(super) fn builder_trap(&self, row: &Row, trap: &mut Trap) {
        trap.by_mode = row.flag("HasAltMode") && !trap.air && !trap.ground;
        trap.pushback = row.tiles("Pushback");
        trap.push_housing = row.num("PushbackHousingLimit");
        trap.throw = row.flag("EjectVictims").then(|| Throw {
            tiles: row.tiles("ThrowDistance"),
            ms: row.ms("PushbackTime").max(1),
            each: row.num("PushbackHousingLimit"),
            all: row.num("EjectHousingLimit"),
        });
    }

    /// A troop or hero by the level the game shows. Most don't begin at 1.
    pub(crate) fn crew_unit(&self, name: &str, level: u32) -> Result<Arc<Unit>, Error> {
        let table = if self.has("heroes", name) {
            "heroes"
        } else {
            "characters"
        };
        let row = self.row(table, name, 1)?;
        if !is_builder(row) {
            return Err(Error(format!("{name} isn't from the Builder Base")));
        }
        let first = row.num("VisualLevel").max(1.0) as u32;
        let last = first + self.levels(table, name) - 1;
        if !(first..=last).contains(&level) {
            return Err(Error(format!(
                "{name} has levels {first} to {last}, not {level}"
            )));
        }
        self.unit(table, name, level + 1 - first)
    }

    /// The highest level of a troop, hero or building that a Builder Hall allows, as the
    /// game shows it. An error if it allows none.
    pub fn builder_level(&self, name: &str, builder_hall: u32) -> Result<u32, Error> {
        let (table, needs) = if self.has("heroes", name) {
            ("heroes", "RequiredTownHallLevel")
        } else if self.has("buildings", name) {
            ("buildings", "TownHallLevel")
        } else {
            ("characters", "LaboratoryLevel")
        };
        let first = self.row(table, name, 1)?.num("VisualLevel").max(1.0) as u32;
        let rows = (1..=self.levels(table, name)).filter_map(|n| self.row(table, name, n).ok());
        let allowed = rows.take_while(|row| row.num(needs) <= builder_hall as f32);
        match allowed.count() as u32 {
            0 => Err(Error(format!(
                "Builder Hall {builder_hall} doesn't have the {} yet",
                name.trim_start_matches(crate::BUILDER)
            ))),
            levels => Ok(first + levels - 1),
        }
    }

    /// Whether a Builder Hall already allows a hero.
    pub fn builder_has(&self, hero: &str, builder_hall: u32) -> bool {
        self.row("heroes", hero, 1)
            .is_ok_and(|row| row.num("RequiredTownHallLevel") <= builder_hall as f32)
    }

    /// How many of a building a Builder Hall allows, like "BB Army Camp".
    pub fn builder_count(&self, name: &str, builder_hall: u32) -> u32 {
        // A level's row only has what it changes.
        let rows =
            (1..=builder_hall).filter_map(|n| self.row("townhall_levels", &n.to_string(), 1).ok());
        rows.map(|row| row.num(name) as u32).max().unwrap_or(0)
    }

    /// The share of its full health that a Healing Hut gives every troop back, by its level.
    pub(crate) fn recovery(&self, hut: u32) -> Result<f32, Error> {
        if hut == 0 {
            return Ok(0.0);
        }
        let row = self.row("buildings", "BB Healing Hut", hut)?;
        Ok(row.num("HealthRecoveryPercent") / 100.0)
    }
}

impl Ability {
    /// Whether someone has to tap for it.
    pub fn is_tapped(&self) -> bool {
        self.trigger == Trigger::Player
    }
}
