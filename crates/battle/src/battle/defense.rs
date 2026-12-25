//! Defending buildings, the Clan Castle and traps.

use super::*;
use crate::stats::Since;

impl Battle<'_> {
    pub(super) fn step_sites(&mut self) {
        for id in 0..self.sites.len() {
            let site = &mut self.sites[id];
            if !site.alive || (site.attack.is_none() && site.stats.spell_mode.is_empty()) {
                continue;
            }
            if site.hidden {
                self.step_hidden(id);
                continue;
            }
            if !site.awake {
                let housing = site.stats.wake_housing;
                site.awake = (housing > 0.0 && self.housing_used >= housing)
                    || (site.wakes_at > 0 && self.now >= site.wakes_at);
                continue;
            }
            if site.effects.freeze > self.now {
                site.swing.stop();
                site.targets.clear();
                continue;
            }
            if !site.stats.spell_mode.is_empty() {
                self.step_spell_tower(id);
            } else {
                self.step_defense(id);
            }
        }
    }

    fn step_hidden(&mut self, id: usize) {
        let (center, trigger) = (self.sites[id].center, self.sites[id].stats.trigger);
        let near = self.living.iter().any(|&i| {
            let b = &self.bodies[i];
            b.team == Team::Attack && b.stats.triggers_traps && dist(b.pos, center) <= trigger
        });
        if near {
            let corner = self.sites[id].corner;
            self.reveal(|s| s.corner == corner);
        }
    }

    fn in_reach(&self, id: usize, attack: &Attack, body: usize) -> Option<f32> {
        let site = &self.sites[id];
        let pos = self.bodies[body].pos;
        let d = dist(pos, site.center);
        if d > attack.range + tuning::EXTRA_RANGE
            || d < attack.min_range
            || !self.can_hit(attack, body)
        {
            return None;
        }
        if let Some(cone) = attack.cone {
            let way = [pos[0] - site.center[0], pos[1] - site.center[1]];
            if way[0] * site.facing[0] + way[1] * site.facing[1] < cone * d {
                return None;
            }
        }
        Some(d)
    }

    fn step_defense(&mut self, id: usize) {
        let (now, down) = (self.now, self.destroyed);
        let stats = &self.sites[id].stats;
        let due = |since: &Since| match *since {
            Since::Destroyed(n) => down >= n,
            Since::Time(t) => now >= t,
        };
        let tier = stats.tiers.iter().rfind(|t| due(&t.0));
        let attack = tier.map_or(self.sites[id].attack.clone(), |t| t.1.clone());
        let Some(attack) = attack else {
            return;
        };
        let heals = attack.damage[0] < 0.0;
        if heals {
            // The Town Hall that repairs buildings.
            self.warnings.insert(format!(
                "{}: its healing weapon isn't simulated",
                self.sites[id].stats.name
            ));
            return;
        }
        let mut targets = std::mem::take(&mut self.sites[id].targets);
        let before = targets.first().copied();
        targets.retain(|&t| self.in_reach(id, &attack, t).is_some());
        if attack.groups > 0.0 && self.sites[id].swing.cool > 0 {
            // The Eagle Artillery looks for the best group before each volley.
            targets.clear();
        }
        // Looking for targets is the slow part, so idle defenses take turns.
        let turn = (self.now / TICK_MS) as usize + id;
        if targets.len() < attack.targets
            && (before.is_some() || attack.groups > 0.0 || turn.is_multiple_of(2))
        {
            self.find_targets(id, &attack, &mut targets);
        }
        if targets.first().copied() != before {
            self.sites[id].swing.aimed = 0;
        }
        let now = self.now;
        let site = &mut self.sites[id];
        let slowed = if site.effects.slow_until > now {
            1.0 - site.effects.slow
        } else {
            1.0
        };
        if site.effects.slow_until <= now {
            site.effects.slow = 0.0;
        }
        let dt = (TICK_MS as f32 * slowed) as i32;
        let aimed = site.swing.aimed;
        let fires = site.swing.step(&attack, dt, !targets.is_empty());
        if !targets.is_empty() {
            site.swing.aimed += dt;
        }
        if fires {
            let stage = attack
                .stage_ms
                .iter()
                .filter(|&&at| at > 0 && aimed >= at)
                .count();
            let boost = if site.effects.boost_until > now {
                1.0 + site.effects.rage
            } else {
                1.0
            };
            let damage = attack.damage[stage] * boost;
            let center = site.center;
            if let Some((strength, cone)) = attack.shockwave {
                self.blow(id, &attack, targets[0], strength, cone);
            } else {
                let shots = if attack.multi_hits {
                    attack.targets
                } else {
                    targets.len()
                };
                for n in 0..shots {
                    let target = Target::Body(targets[n % targets.len()]);
                    self.shoot(&attack, damage, Team::Defend, None, center, target);
                }
            }
            if attack.random {
                targets.clear();
            }
        }
        self.sites[id].targets = targets;
    }

    fn find_targets(&mut self, id: usize, attack: &Attack, targets: &mut Vec<usize>) {
        let mut found: Vec<(f32, usize)> = Vec::new();
        for &i in &self.living {
            if self.bodies[i].team == Team::Attack
                && !targets.contains(&i)
                && let Some(d) = self.in_reach(id, attack, i)
            {
                found.push((d, i));
            }
        }
        if found.is_empty() {
            return;
        }
        if attack.groups > 0.0 {
            // The Eagle Artillery picks the heaviest group.
            let weight = |i: usize| -> f32 {
                let at = self.bodies[i].pos;
                let near = found
                    .iter()
                    .filter(|(_, j)| dist(self.bodies[*j].pos, at) <= attack.groups);
                near.map(|(_, j)| self.bodies[*j].stats.group_weight).sum()
            };
            let best = found.iter().map(|&(d, i)| (-weight(i), d, i));
            let best = best.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            targets.extend(best.map(|b| b.2));
            return;
        }
        if attack.random {
            let pick = (self.random() * found.len() as f32) as usize;
            targets.push(found[pick.min(found.len() - 1)].1);
            return;
        }
        while targets.len() < attack.targets && !found.is_empty() {
            let hero = |i: usize| self.bodies[i].stats.kind == Kind::Hero;
            let rank = |(d, i): (f32, usize)| {
                let first = attack.heroes_first && hero(i);
                d - if first { 1000.0 } else { 0.0 }
            };
            let mut best = 0;
            for n in 1..found.len() {
                if rank(found[n]) < rank(found[best]) {
                    best = n;
                }
            }
            targets.push(found.swap_remove(best).1);
        }
    }

    /// The Air Sweeper's gust pushes everything in its arc.
    fn blow(&mut self, id: usize, attack: &Attack, target: usize, strength: f32, cone: f32) {
        let center = self.sites[id].center;
        let aim = self.bodies[target].pos;
        let length = dist(aim, center).max(0.01);
        let way = [(aim[0] - center[0]) / length, (aim[1] - center[1]) / length];
        for n in 0..self.living.len() {
            let i = self.living[n];
            let b = &self.bodies[i];
            let v = [b.pos[0] - center[0], b.pos[1] - center[1]];
            let d = dist(b.pos, center);
            if b.team == Team::Attack
                && b.stats.flying
                && d <= attack.range
                && v[0] * way[0] + v[1] * way[1] >= cone * d
            {
                combat::push(&mut self.bodies[i], center, strength, self.now);
            }
        }
    }

    fn step_spell_tower(&mut self, id: usize) {
        let site = &self.sites[id];
        if site.spell_ready > self.now {
            return;
        }
        let (_, spell, period, range) = site.stats.spell_mode[site.spell_mode].clone();
        let center = site.center;
        let sees = |&&i: &&usize| {
            let b = &self.bodies[i];
            b.team == Team::Attack && !b.below && dist(b.pos, center) <= range
        };
        let Some(&target) = self.living.iter().find(sees) else {
            return;
        };
        // Rage and invisibility help the tower's neighbors, the others hurt.
        let helps = spell.rage_buildings > 0.0 || spell.hide_ms > 0;
        let at = if helps {
            center
        } else {
            self.bodies[target].pos
        };
        self.sites[id].spell_ready = self.now + period;
        self.cast_from(spell, Team::Defend, at, center, 0);
    }

    /// Lets defending castle troops out one by one while attackers are near.
    pub(super) fn step_castle(&mut self) {
        if self.guards.is_empty() || self.now < self.guards_next {
            return;
        }
        let castle = self
            .sites
            .iter()
            .find(|s| s.alive && s.stats.name == "Clan Castle");
        let Some(castle) = castle.filter(|c| c.effects.freeze <= self.now) else {
            return;
        };
        let center = castle.center;
        // Troops that can't fight anyone near stay inside.
        let near = |guard: &Arc<Unit>| {
            self.living.iter().any(|&i| {
                let b = &self.bodies[i];
                b.team == Team::Attack
                    && b.stats.opens_castle
                    && dist(b.pos, center) <= tuning::CASTLE_RADIUS
                    && (guard.attack.damage[0] < 0.0 || self.can_hit(&guard.attack, i))
            })
        };
        if let Some(next) = self.guards.iter().position(near) {
            let unit = self.guards.remove(next);
            self.guards_next = self.now + self.data.global("BUNKER_SEARCH_TIME", 320.0) as i32;
            self.spawn(&unit, Team::Defend, [center[0], center[1] + 1.6]);
        }
    }

    pub(super) fn step_traps(&mut self) {
        for t in 0..self.traps.len() {
            let trap = &self.traps[t];
            if trap.spent {
                continue;
            }
            let stats = trap.stats.clone();
            // Traps that reach far don't look all the time.
            let far = stats.radius > if stats.size > 1.0 { 2.0 } else { 1.5 };
            if far && (self.now / TICK_MS + t as i32) % 8 != 0 {
                continue;
            }
            let skeleton = stats.spawn.is_some();
            let (air, ground) = if skeleton || stats.by_mode {
                (trap.air, !trap.air)
            } else {
                (stats.air, stats.ground)
            };
            let center = trap.center;
            let mut victim: Option<(f32, usize)> = None;
            for &i in &self.living {
                let b = &self.bodies[i];
                let layer = if b.stats.flying { air } else { ground };
                if b.team == Team::Attack
                    && layer
                    && !b.below
                    && b.stats.triggers_traps
                    && b.stats.housing >= stats.min_housing
                    && dist(b.pos, center) < stats.radius
                    && victim.is_none_or(|v| b.stats.housing > v.0)
                {
                    victim = Some((b.stats.housing, i));
                }
            }
            if let Some((_, victim)) = victim {
                self.traps[t].spent = true;
                let mut due = self.now + stats.delay;
                if stats.shot_speed > 0.0 {
                    due +=
                        (dist(self.bodies[victim].pos, center) / stats.shot_speed * 1000.0) as i32;
                }
                self.sprung.push(Sprung {
                    due,
                    trap: t,
                    victim: stats.single.then_some(victim),
                });
            }
        }
        let mut n = 0;
        while n < self.sprung.len() {
            if self.sprung[n].due > self.now {
                n += 1;
                continue;
            }
            let sprung = self.sprung.swap_remove(n);
            self.go_off(sprung);
        }
    }

    fn go_off(&mut self, sprung: Sprung) {
        let trap = &self.traps[sprung.trap];
        let (stats, center, air) = (trap.stats.clone(), trap.center, trap.air);
        let facing = trap.facing;
        let hits = |flying: bool| match (stats.by_mode, flying) {
            (true, _) => air == flying,
            (_, true) => stats.air,
            _ => stats.ground,
        };
        let shield = |kind: Kind| {
            if kind == Kind::Troop {
                1.0
            } else {
                1.0 - stats.reduce_heroes
            }
        };
        if let Some(i) = sprung
            .victim
            .filter(|_| stats.damage > 0.0 || stats.is_spring)
        {
            let body = &mut self.bodies[i];
            if !body.alive {
                return;
            }
            if stats.is_spring
                && body.stats.housing <= stats.eject
                && body.stats.kind == Kind::Troop
            {
                // Thrown off the map, nothing is left behind.
                self.kill(i, false);
                return;
            }
            if stats.is_spring {
                body.effects.freeze = body.effects.freeze.max(self.now + tuning::SPRING_STUN_MS);
            }
            let damage = stats.damage * shield(body.stats.kind);
            self.hurt_body(i, damage);
        } else if stats.damage > 0.0 {
            for n in 0..self.living.len() {
                let i = self.living[n];
                let b = &self.bodies[i];
                if b.alive
                    && b.team == Team::Attack
                    && hits(b.stats.flying)
                    && dist(b.pos, center) <= stats.splash
                {
                    let damage = stats.damage * shield(b.stats.kind);
                    if stats.pushback > 0.0 && b.stats.housing <= stats.push_housing {
                        combat::push(&mut self.bodies[i], center, stats.pushback, self.now);
                    }
                    self.hurt_body(i, damage);
                }
            }
        }
        self.throw_away(&stats, center, facing);
        if let Some(spell) = &stats.spell {
            self.cast_from(spell.clone(), Team::Defend, center, center, 0);
        }
        let spawn = if air { &stats.spawn_air } else { &stats.spawn };
        if let Some(spawn) = spawn {
            for n in 0..spawn.count as i32 {
                let at = self.around(center, spawn.distance);
                let id = self.spawn(&spawn.unit, Team::Defend, at);
                self.bodies[id].idle_until = self.now + stats.spawn_first_ms + n * stats.spawn_ms;
            }
        }
    }
}
