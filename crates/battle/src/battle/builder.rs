//! The Builder Base in a battle: camps, and abilities that are tapped.

use super::*;
use crate::stats::{Extra, Trap};

/// Someone who waits on a card.
#[derive(Clone)]
pub(crate) struct Waiting {
    pub unit: Arc<Unit>,
    pub hp: f32,
    /// Used up what works only once.
    pub spent: bool,
}

/// A camp or the hero. Every tap places one of them.
#[derive(Clone, Default)]
pub(crate) struct Crew {
    pub waiting: Vec<Waiting>,
    /// The health of the whole camp when nobody was hurt yet.
    pub full: f32,
}

impl Crew {
    pub fn new(unit: &Arc<Unit>) -> Self {
        let one = Waiting {
            unit: unit.clone(),
            hp: unit.hp,
            spent: false,
        };
        let count = unit.crew.as_ref().map_or(1, |crew| crew.camp);
        Self {
            waiting: vec![one; count as usize],
            full: unit.hp * count as f32,
        }
    }
}

impl Battle<'_> {
    pub(crate) fn enlist(&mut self, crew: Crew) {
        let units = crew.waiting.iter();
        let warnings = units.flat_map(|w| w.unit.warnings.iter().cloned());
        self.warnings.extend(warnings);
        self.crews.push(crew);
    }

    /// Leaves only a share of the health to those who wait on a card.
    pub(crate) fn weaken(&mut self, card: usize, share: f32) {
        for one in &mut self.crews[card].waiting {
            one.hp = one.unit.hp * share.clamp(0.01, 1.0);
        }
    }

    pub(crate) fn crew(&self, card: usize) -> Option<&Crew> {
        self.crews.get(card)
    }

    /// Lets the next one on a card land.
    pub(crate) fn land_crew(&mut self, card: usize, at: P) -> Result<(), Error> {
        self.can_deploy(at)?;
        let now = self.now;
        let crew = self.crews.get_mut(card);
        let crew = crew.ok_or_else(|| Error(format!("there's no card {card}")))?;
        if crew.waiting.is_empty() {
            return Err(Error(format!("card {card} is already placed")));
        }
        let Waiting { unit, hp, spent } = crew.waiting.remove(0);
        self.began.get_or_insert(now);
        self.housing_used += unit.housing;
        let id = self.spawn(&unit, Team::Attack, at);
        let body = &mut self.bodies[id];
        (body.hp, body.crew, body.deployed) = (hp, Some(card), true);
        // The first charge is there from the start.
        body.charging = now - unit.crew.as_ref().map_or(0, |crew| crew.charge_ms);
        let ready_ms = unit.crew.as_ref().map_or(0, |crew| crew.ready_ms);
        for a in &mut body.abilities {
            a.ready_at = now + ready_ms;
        }
        let once = |a: &&mut AbilityState| a.ability.is_tapped() && a.uses != u32::MAX;
        if spent {
            body.abilities
                .iter_mut()
                .filter(once)
                .for_each(|a| a.uses = 0);
        }
        Ok(())
    }

    fn members(&self, card: usize) -> impl Iterator<Item = usize> {
        let living = self.living.iter().copied();
        living.filter(move |&i| self.bodies[i].crew == Some(card) && self.bodies[i].alive)
    }

    /// The health of all of a card's units together, from 0 to 1.
    pub(crate) fn crew_health(&self, card: usize) -> f32 {
        let crew = &self.crews[card];
        let fighting = self.members(card).map(|i| self.bodies[i].hp);
        let hp = fighting.chain(crew.waiting.iter().map(|w| w.hp));
        (hp.sum::<f32>() / crew.full).clamp(0.0, 1.0)
    }

    /// How many times a hero's ability is charged.
    pub(crate) fn crew_charges(&self, card: usize) -> u32 {
        self.members(card)
            .map(|id| self.charges(id))
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn crew_usable(&self, card: usize) -> bool {
        self.members(card).any(|id| self.usable(id).is_some())
    }

    /// Whether someone on a card used up what works only once.
    pub(crate) fn crew_spent(&self, card: usize) -> bool {
        let used = |a: &AbilityState| a.ability.is_tapped() && a.uses == 0;
        self.crews[card].waiting.iter().any(|one| one.spent)
            || self
                .members(card)
                .any(|id| self.bodies[id].abilities.iter().any(used))
    }

    /// Uses the ability of everyone on a card who can.
    pub(crate) fn tap_crew(&mut self, card: usize) -> Result<(), Error> {
        let ready = self
            .members(card)
            .filter_map(|id| Some((id, self.usable(id)?)));
        let ready: Vec<_> = ready.collect();
        if ready.is_empty() {
            return Err(Error(format!("card {card} has no ability to use now")));
        }
        for (id, n) in ready {
            self.tap(id, n);
        }
        Ok(())
    }

    /// Everyone who's left of a card goes on to the next village. Troops get a share
    /// of their full health back. A hero doesn't, but uses the ability if it's charged.
    pub(crate) fn withdraw(&mut self, card: usize, recovery: f32) -> Crew {
        let mut crew = self.crews[card].clone();
        let left: Vec<usize> = self.members(card).collect();
        for id in left {
            let hero = self.bodies[id].stats.kind == Kind::Hero;
            let body = &self.bodies[id];
            let gain = if !hero {
                body.max_hp * recovery
            } else {
                let ability = self.usable(id).map(|n| &body.abilities[n].ability);
                ability.map_or(0.0, |ability| ability.heal)
            };
            crew.waiting.push(Waiting {
                unit: body.stats.clone(),
                hp: (body.hp + gain).min(body.max_hp),
                spent: body
                    .abilities
                    .iter()
                    .any(|a| a.ability.is_tapped() && a.uses == 0),
            });
        }
        crew
    }

    fn charges(&self, id: usize) -> u32 {
        let body = &self.bodies[id];
        match &body.stats.crew {
            Some(crew) if crew.charge_ms > 0 => {
                (((self.now - body.charging) / crew.charge_ms) as u32).min(crew.charges)
            }
            _ => 0,
        }
    }

    /// The ability a tap uses now.
    fn usable(&self, id: usize) -> Option<usize> {
        let body = &self.bodies[id];
        let charges = self.charges(id);
        body.abilities.iter().position(|a| {
            let fits = |extra: &Extra| {
                extra.charge == charges && (!a.active || extra.toggles || extra.cooldown > 0)
            };
            a.ability.is_tapped()
                && a.uses > 0
                && a.starts == 0
                && self.now >= a.ready_at
                && a.ability.extra.as_ref().is_some_and(fits)
        })
    }

    fn tap(&mut self, id: usize, n: usize) {
        let now = self.now;
        let body = &mut self.bodies[id];
        let a = &mut body.abilities[n];
        let extra = a.ability.extra.clone().unwrap_or_default();
        if a.active && extra.toggles {
            a.ready_at = now + extra.wind_down + extra.cooldown;
            return self.end_ability(id, n);
        }
        if a.uses != u32::MAX {
            a.uses -= 1;
        }
        let delay = a.ability.delay;
        a.ready_at = now + extra.cooldown + if extra.toggles { delay } else { 0 };
        a.starts = now + delay;
        // It charges again once the ability began.
        body.charging = now + delay;
        body.idle_until = body.idle_until.max(now + delay);
        if delay <= 0 {
            self.begin(id, n);
        }
    }

    /// An ability of the Builder Base is over: what it changed is gone, and the unit
    /// stands still for a moment.
    pub(super) fn end_ability(&mut self, id: usize, n: usize) {
        let now = self.now;
        let body = &mut self.bodies[id];
        let a = &mut body.abilities[n];
        a.active = false;
        let Some(extra) = &a.ability.extra else {
            return;
        };
        body.idle_until = body.idle_until.max(now + extra.wind_down);
        if extra.toggles {
            // It may stand too far away now.
            body.start_over();
        }
        self.sum_mods(id);
    }

    /// Someone dies who could still use the ability: it works right away. True if
    /// that's what saves them.
    pub(super) fn last_ability(&mut self, id: usize) -> bool {
        if self.bodies[id].stats.crew.is_none() || self.bodies[id].team == Team::Defend {
            return false;
        }
        let on_death = |a: &AbilityState| a.ability.extra.as_ref().is_some_and(|e| e.on_death);
        let pending = |a: &AbilityState| a.starts > self.now && a.ability.is_tapped();
        let abilities = &self.bodies[id].abilities;
        let n = abilities.iter().position(pending).or(self.usable(id));
        let Some(n) = n.filter(|&n| on_death(&abilities[n])) else {
            return false;
        };
        let body = &mut self.bodies[id];
        let a = &mut body.abilities[n];
        if a.starts == 0 {
            a.uses -= u32::from(a.uses != u32::MAX);
            a.ready_at = self.now + a.ability.extra.as_ref().map_or(0, |e| e.cooldown);
            body.charging = self.now;
        }
        // Healing starts from nothing.
        body.hp = 0.0;
        self.begin(id, n);
        self.sum_mods(id);
        let body = &mut self.bodies[id];
        if body.mods.shield >= 1.0 {
            // Nothing gets through a Boxer Giant's block, so it fights on until that's over.
            body.hp = 1.0;
            return true;
        }
        body.hp > 1.0
    }

    /// The troops of a Guard Post stand around it from the start.
    pub(super) fn post_guards(&mut self) {
        for id in 0..self.sites.len() {
            let (stats, center) = (self.sites[id].stats.clone(), self.sites[id].center);
            for unit in &stats.guards {
                let at = self.around(center, tuning::GUARD_SPREAD);
                let guard = self.spawn(unit, Team::Defend, at);
                self.bodies[guard].home = Some(center);
            }
        }
    }

    /// The Push Trap throws whoever is near its way until it's had enough.
    pub(super) fn throw_away(&mut self, trap: &Trap, center: P, way: P) {
        let Some(throw) = trap.throw else { return };
        let near = |&i: &usize| {
            let b = &self.bodies[i];
            b.alive
                && b.team == Team::Attack
                && !b.stats.flying
                && b.stats.housing <= throw.each
                && dist(b.pos, center) <= trap.splash
        };
        let mut near: Vec<usize> = self.living.iter().copied().filter(near).collect();
        near.sort_by(|&a, &b| {
            let far = |i: usize| dist(self.bodies[i].pos, center);
            far(a).total_cmp(&far(b))
        });
        let mut room = throw.all;
        for id in near {
            let body = &mut self.bodies[id];
            if body.stats.housing <= room {
                room -= body.stats.housing;
                combat::shove(body, way, throw.tiles, throw.ms, self.now);
            }
        }
    }
}

impl Body {
    /// Looks for a target again, and begins its strike anew.
    pub(super) fn start_over(&mut self) {
        self.target = Target::None;
        self.points.clear();
        self.wall = None;
        self.swing = Swing::default();
        self.scan_at = 0;
    }
}
