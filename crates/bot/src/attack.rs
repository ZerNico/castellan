//! Plays an attack: decides where units go, places them, and follows the battle.

pub mod aim;
pub mod bar;
pub mod battle;
pub mod end;
pub mod farm;
pub mod follow;
pub mod order;
pub mod plan;
pub mod playing;
pub mod scripted;
pub mod sight;
pub mod support;
pub mod track;

use std::time::Instant;

use coc_device::Error;
use coc_vision::screens::cards::Kind;
use coc_vision::{Base, Loot};
use serde_json::json;
use tracing::{info, warn};

use crate::attack::bar::{Bar, Slot};
use crate::attack::battle::{FIRST_SPELL, Hero, Seen, Support};
use crate::attack::farm::Farm;

use crate::attack::sight::Sight;

use crate::config::{Abilities, Farming, Goal, Rule, WARDEN};
use crate::record::Recording;
use crate::report::{Attack, Doing};

/// How often to look whether all units landed, and place the rest.
const ROUNDS: usize = 3;
/// How many places to try on every side.
const PROBES: usize = 5;

impl Farm {
    /// Plans and plays an attack on the base in view, until its result shows.
    /// `None` if there's no way to attack it.
    pub(crate) async fn attack(
        &mut self,
        settings: &Farming,
        rule: &Rule,
        offered: Loot,
        base: &Base,
    ) -> Result<Option<Attack>, Error> {
        self.screen.doing(Doing::Attacking);
        let start = Instant::now();
        // An attack that was interrupted leaves what it saw.
        self.sight = None;
        let mut bar = Bar::read(&mut self.screen).await?;
        let script = rule.script.as_ref();
        if let Some(script) = script.and_then(|id| self.scripts.get(id)).cloned() {
            info!("Attacking with a script");
            self.recording = Recording::start(&self.screen.device, base).await;
            let (left, seen) = self.scripted(&script, base, bar).await?;
            if let Some(seen) = seen {
                let support = Support::none(left, rule.goal);
                let done = self.see_through(start, &rule.end, (offered, seen), base, support);
                let done = done.await;
                self.recording = None;
                return done.map(Some);
            }
            // Better than giving up a battle.
            warn!("The script placed nothing, attacking without it");
            bar = left;
        }

        let is_spell = |slot: &Slot| slot.kind == Kind::Spell;
        let (spells, mut units): (Vec<Slot>, Vec<Slot>) =
            bar.slots.iter().cloned().partition(is_spell);
        let known = &self.screen.known;
        order::sort(&mut units, &settings.first, &known.groups, |slot| {
            slot.name.as_deref()
        });
        let count = |slot: &Slot| slot.count.unwrap_or(1) as usize;
        let mut left: Vec<usize> = units.iter().map(count).collect();
        let (troops, sides) = (left.iter().sum(), rule.sides as usize);
        let (goal, reach) = (rule.goal, &known.reach);
        let mut waves = plan::plan(base, goal, troops, sides, &[], reach, &mut self.rng);
        let buildings = base.buildings.len();
        info!("Attacking {buildings} buildings with {troops} units");
        if troops == 0 || waves.is_empty() {
            return Ok(None);
        }
        self.recording = Recording::start(&self.screen.device, base).await;
        let named = spells
            .iter()
            .map(|slot| (slot.name.as_deref().unwrap_or(""), slot.count.unwrap_or(1)));
        let order = match settings.spells {
            true => support::order(&named.collect::<Vec<_>>()),
            false => Vec::new(),
        };
        let protects = settings
            .abilities
            .of(WARDEN)
            .is_some_and(|ability| ability.protect);
        let warden = protects && units.iter().any(battle::is_warden);
        if !order.is_empty() || warden {
            let calm = self.frames(5).await?;
            let known = &self.screen.known;
            self.sight = Some(Sight::new(known, base, calm, settings.find_units));
        }

        self.probe(base, goal, &mut bar, &units, &mut left, &mut waves)
            .await?;
        let parts = deal(&mut left, &waves);
        let heroes = self
            .place(base, &mut bar, &units, parts, &settings.abilities)
            .await?;
        self.screen.pause(0.6, 1.8).await;
        self.place_left(base, &mut bar, &waves).await?;
        let support = Support {
            since: Instant::now(),
            bar,
            busy: Vec::new(),
            frozen: Vec::new(),
            order: order.into(),
            next: FIRST_SPELL,
            spells,
            heroes,
            goal,
            hurry: None,
            anyone: false,
        };
        let seen = Seen {
            damage: 0,
            left: offered,
        };
        let done = self
            .see_through(start, &rule.end, (offered, seen), base, support)
            .await;
        self.recording = None;
        self.stop_seeing();
        done.map(Some)
    }

    /// Places every unit at its parts of the waves, and returns the heroes, also those that
    /// didn't land yet. Every card is only picked once, for all sides.
    async fn place(
        &mut self,
        base: &Base,
        bar: &mut Bar,
        units: &[Slot],
        parts: Vec<Vec<&[(f64, f64)]>>,
        abilities: &Abilities,
    ) -> Result<Vec<Hero>, Error> {
        let mut heroes: Vec<Hero> = Vec::new();
        for (slot, parts) in units.iter().zip(parts) {
            if slot.kind == Kind::Hero {
                let ability = abilities.of(slot.name.as_deref().unwrap_or_default());
                heroes.extend(ability.map(|ability| Hero {
                    slot: slot.clone(),
                    ability,
                    fights: None,
                }));
            }
            if parts.is_empty() || !bar.pick(&mut self.screen, slot).await? {
                continue;
            }
            for part in parts {
                self.screen.taps(&on_screen(base, part)).await?;
                self.placed(slot, part);
            }
            // Those that were placed already walk on. Later it's not clear any more who
            // is who.
            if self.sight.as_ref().is_some_and(Sight::finds_units) {
                self.see(base, bar).await?;
            }
            // The first heroes already fight while the others are placed.
            if !heroes.is_empty() {
                let frame = self.screen.device.frame().await?;
                self.abilities(bar, &mut heroes, false, &frame).await?;
            }
        }
        Ok(heroes)
    }

    /// Some may not have landed, because the ground was blocked or the device was too slow. Looks
    /// at the cards what's left, and tries again at other places until nothing is.
    async fn place_left(
        &mut self,
        base: &Base,
        bar: &mut Bar,
        waves: &[Vec<(f64, f64)>],
    ) -> Result<(), Error> {
        for round in 0..ROUNDS {
            bar.again(&mut self.screen).await?;
            let mut left = Vec::new();
            for slot in bar.slots.clone() {
                let waits = match slot.kind {
                    Kind::Troop => true,
                    // A tap on one that's fighting would use its ability, or open the siege machine.
                    Kind::Hero | Kind::Siege => bar.is_waiting(&mut self.screen, &slot).await?,
                    Kind::Spell => false,
                };
                if waits {
                    left.push(slot);
                }
            }
            if left.is_empty() {
                return Ok(());
            }
            let first = &waves[round % waves.len()];
            for slot in left {
                let count = match slot.kind {
                    Kind::Hero | Kind::Siege => 1,
                    _ => slot.count.unwrap_or(5) as usize,
                };
                let name = slot.name.as_deref().unwrap_or("unit");
                info!("Placing {count} {name} that didn't land");
                if !bar.pick(&mut self.screen, &slot).await? {
                    continue;
                }
                let places: Vec<_> = first.iter().copied().cycle().take(count).collect();
                self.screen.taps(&on_screen(base, &places)).await?;
                self.placed(&slot, &places);
            }
            self.screen.pause(0.6, 1.0).await;
        }
        Ok(())
    }

    /// Places one unit of the largest group on every side, and moves those sides
    /// where it can't land: the red line is easy to misread between walls.
    async fn probe(
        &mut self,
        base: &Base,
        goal: Goal,
        bar: &mut Bar,
        units: &[Slot],
        left: &mut [usize],
        waves: &mut [Vec<(f64, f64)>],
    ) -> Result<(), Error> {
        let troops = (0..units.len()).filter(|i| units[*i].kind == Kind::Troop);
        let Some(unit) = troops.max_by_key(|i| left[*i]) else {
            return Ok(());
        };
        let slot = &units[unit];
        if left[unit] < 2 * waves.len() || !bar.pick(&mut self.screen, slot).await? {
            return Ok(());
        }
        let mut avoid = Vec::new();
        for i in 0..waves.len() {
            for _ in 0..PROBES {
                let Some(place) = waves[i].first().copied() else {
                    break;
                };
                self.screen.taps(&on_screen(base, &[place])).await?;
                self.placed(slot, &[place]);
                self.screen.pause(0.5, 0.8).await;
                let now = bar.count(&mut self.screen, slot).await?;
                // If it can't be read, it's as good as any other.
                if now.is_none_or(|now| (now as usize) < left[unit]) {
                    left[unit] -= 1;
                    waves[i].remove(0);
                    break;
                }
                warn!("Can't land there, trying another place");
                avoid.push(place);
                let others = waves.iter().enumerate().filter(|(other, _)| *other != i);
                let others = others.filter_map(|(_, wave)| wave.first().copied());
                let taken: Vec<_> = avoid.iter().copied().chain(others).collect();
                let reach = &self.screen.known.reach;
                let count = waves[i].len();
                let next = plan::plan(base, goal, count, 1, &taken, reach, &mut self.rng);
                let Some(next) = next.into_iter().next() else {
                    break;
                };
                waves[i] = next;
            }
        }
        Ok(())
    }

    /// Notes down where units were placed.
    pub(crate) fn note(&mut self, what: &str, slot: &Slot, on: &[(f64, f64)]) {
        if let Some(recording) = &mut self.recording {
            let details = json!({"unit": slot.name, "on": on});
            recording.note(what, details);
        }
    }
}

pub(crate) fn on_screen(base: &Base, places: &[(f64, f64)]) -> Vec<(f64, f64)> {
    places
        .iter()
        .map(|(a, b)| base.grid.screen(*a, *b))
        .collect()
}

/// Which units go where: for each of them its part of every wave.
fn deal<'a>(left: &mut [usize], waves: &'a [Vec<(f64, f64)>]) -> Vec<Vec<&'a [(f64, f64)]>> {
    let mut parts = vec![Vec::new(); left.len()];
    for (i, wave) in waves.iter().enumerate() {
        let shares = share(left, wave.len(), waves[i..].iter().map(Vec::len).sum());
        let mut rest = &wave[..];
        for (parts, count) in parts.iter_mut().zip(shares) {
            let (part, after) = rest.split_at(count);
            rest = after;
            if !part.is_empty() {
                parts.push(part);
            }
        }
    }
    parts
}

/// How many of each troop go with a wave of `now` places when `all` are still
/// to come. Takes them from `left`.
fn share(left: &mut [usize], now: usize, all: usize) -> Vec<usize> {
    let mut rest = now;
    let last = left.len() - 1;
    let mut out = Vec::new();
    for (i, have) in left.iter_mut().enumerate() {
        let part = (*have * now + all / 2) / all.max(1);
        let count = if i == last { rest } else { part }.min(*have).min(rest);
        *have -= count;
        rest -= count;
        out.push(count);
    }
    // Rounding can leave a few places. Whoever is left takes them.
    for (have, count) in left.iter_mut().zip(&mut out) {
        let more = rest.min(*have);
        *have -= more;
        *count += more;
        rest -= more;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_share_all_troops() {
        for first in 0..=41 {
            let mut left = vec![10, 6, 10, 15];
            let one = share(&mut left, first, 41);
            let two = share(&mut left, 41 - first, 41 - first);
            assert_eq!(one.iter().sum::<usize>(), first);
            assert_eq!(two.iter().sum::<usize>(), 41 - first);
            assert_eq!(left, [0; 4]);
        }
        // Halves are about even.
        assert_eq!(share(&mut [10, 6, 10, 15], 20, 41), [5, 3, 5, 7]);
    }
}
