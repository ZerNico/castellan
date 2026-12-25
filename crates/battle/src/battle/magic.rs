//! Spells, auras and special abilities.

use super::*;
use crate::stats::{Immune, Prefer};

impl Battle<'_> {
    pub(super) fn cast(&mut self, spell: Arc<Spell>, team: Team, pos: P, owner: Option<usize>) {
        let delay = spell.first_ms;
        self.push_cast(spell, team, pos, pos, delay, owner, false, i32::MAX);
    }

    /// A spell from a hit, a trap or a death. It has no fall time.
    pub(super) fn cast_from(&mut self, spell: Arc<Spell>, team: Team, pos: P, from: P, delay: i32) {
        self.push_cast(spell, team, pos, from, delay, None, false, i32::MAX);
    }

    pub(super) fn cast_aura(&mut self, spell: Arc<Spell>, owner: usize, until: i32) {
        let (team, pos) = (self.bodies[owner].team, self.bodies[owner].pos);
        self.push_cast(spell, team, pos, pos, 0, Some(owner), true, until);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_cast(
        &mut self,
        spell: Arc<Spell>,
        team: Team,
        pos: P,
        from: P,
        delay: i32,
        owner: Option<usize>,
        follows: bool,
        until: i32,
    ) {
        let start = self.now + delay;
        let to_spawn = spell.spawns.iter().map(|s| {
            let first = spell.spawn_first.min(s.count);
            let gap = spell.spawn_ms / (s.count - first).max(1) as i32;
            // The first group comes at once, so its part waits negative time.
            (s.unit.clone(), s.count, start - first as i32 * gap, gap)
        });
        if let (Some(replay), false) = (&mut self.replay, follows) {
            let length =
                spell.pulse_ms * (spell.pulses as i32 - 1) + spell.freeze_ms.max(spell.boost_ms);
            replay.spell(
                self.now,
                start + length.max(300),
                &spell.name,
                pos,
                spell.radius,
                team == Team::Attack,
            );
        }
        self.casts.push(Cast {
            team,
            pos,
            from,
            next: start,
            left: spell.pulses,
            owner,
            follows,
            until,
            jump_on: false,
            room: spell.clone_housing + spell.recall_housing,
            to_spawn: to_spawn.collect(),
            spell,
        });
    }

    pub(super) fn step_casts(&mut self) {
        let mut casts = std::mem::take(&mut self.casts);
        for cast in &mut casts {
            if cast.follows
                && let Some(owner) = cast.owner
            {
                if !self.bodies[owner].alive || self.now >= cast.until {
                    cast.left = 0;
                    continue;
                }
                cast.pos = self.bodies[owner].pos;
            }
            while cast.left > 0 && self.now >= cast.next {
                if cast.spell.jump_ms > 0 && !cast.jump_on {
                    cast.jump_on = true;
                    self.map.set_jump(cast.pos, cast.spell.radius, true);
                }
                self.pulse(cast);
                cast.left -= 1;
                cast.next += cast.spell.pulse_ms.max(1);
                if cast.left == 0 && cast.jump_on {
                    self.map.set_jump(cast.pos, cast.spell.radius, false);
                }
            }
            let (pos, team, radius) = (cast.pos, cast.team, cast.spell.radius);
            for n in 0..cast.to_spawn.len() {
                while cast.to_spawn[n].1 > 0 && self.now >= cast.to_spawn[n].2 {
                    cast.to_spawn[n].1 -= 1;
                    cast.to_spawn[n].2 += cast.to_spawn[n].3;
                    let unit = cast.to_spawn[n].0.clone();
                    let at = self.around(pos, radius * 0.7);
                    self.spawn(&unit, team, at);
                }
            }
        }
        casts.retain(|c| c.left > 0 || c.to_spawn.iter().any(|s| s.1 > 0));
        // Pulses can cast more.
        casts.append(&mut self.casts);
        self.casts = casts;
    }

    fn immune_body(immune: &Immune, kind: Kind) -> bool {
        match kind {
            Kind::Siege => immune.siege,
            Kind::Hero => immune.heroes,
            Kind::Troop | Kind::Pet => immune.troops,
        }
    }

    fn immune_site(immune: &Immune, site: &Site) -> bool {
        match site.stats.class {
            Class::Wall => immune.walls,
            Class::TownHall => immune.town_hall_castle,
            _ if site.stats.name == "Clan Castle" => immune.town_hall_castle,
            Class::Resource if site.stats.collects.is_none() => immune.storages,
            _ => immune.buildings,
        }
    }

    /// Damage at a distance: full inside, falling to the minimum at the edge.
    fn falloff(spell: &Spell, d: f32) -> f32 {
        if spell.min_damage <= 0.0 || d <= spell.min_radius {
            return spell.damage;
        }
        let t = ((d - spell.min_radius) / (spell.radius - spell.min_radius).max(0.01)).min(1.0);
        spell.damage + (spell.min_damage - spell.damage) * t
    }

    /// How far a spell is from a building: from its middle for those that only freeze, from its
    /// ground for the others.
    fn to_site(spell: &Spell, site: &Site, at: P) -> f32 {
        if spell.freeze_ms > 0 && spell.damage <= 0.0 {
            dist(site.center, at)
        } else {
            site.solid.dist(at)
        }
    }

    fn in_cone(cast: &Cast, at: P) -> bool {
        // The cone opens away from where the shot came from, 90 degrees wide.
        let way = [cast.pos[0] - cast.from[0], cast.pos[1] - cast.from[1]];
        let v = [at[0] - cast.pos[0], at[1] - cast.pos[1]];
        let lengths = dist(cast.pos, cast.from) * dist(at, cast.pos);
        !cast.spell.cone || lengths < 0.01 || way[0] * v[0] + way[1] * v[1] >= 0.707 * lengths
    }

    fn pulse(&mut self, cast: &mut Cast) {
        let spell = cast.spell.clone();
        if spell.revive > 0.0 {
            return self.revive(&spell, cast.pos);
        }
        for n in 0..self.living.len() {
            let i = self.living[n];
            let b = &self.bodies[i];
            let own = cast.owner == Some(i);
            let d = dist(b.pos, cast.pos);
            // Boosts on a single unit have no radius.
            let inside = if spell.radius == 0.0 && cast.owner.is_some() {
                own
            } else {
                d <= spell.radius
            };
            if !b.alive
                || !inside
                || Self::immune_body(&spell.immune, b.stats.kind)
                || (own && spell.not_owner)
                || (spell.ground_only && b.stats.flying)
            {
                continue;
            }
            if b.team == cast.team {
                self.help(i, &spell, cast);
            } else if Self::in_cone(cast, b.pos) {
                self.harm(i, &spell, cast.pos, d);
            }
        }
        for i in 0..self.sites.len() {
            let site = &self.sites[i];
            if !site.alive
                || site.hidden
                || Self::immune_site(&spell.immune, site)
                || Self::to_site(&spell, site, cast.pos) > spell.radius
            {
                continue;
            }
            if cast.team == Team::Attack {
                self.harm_site(i, &spell, cast.pos)
            } else {
                self.help_site(i, &spell)
            }
        }
    }

    fn help(&mut self, id: usize, spell: &Spell, cast: &mut Cast) {
        let now = self.now;
        let hero_rage = self.data.global("HERO_RAGE_MULTIPLIER", 50.0) / 100.0;
        let body = &mut self.bodies[id];
        let hero = body.stats.kind == Kind::Hero;
        let picky = hero || body.stats.attack.prefer != Prefer::Any;
        if spell.boost_ms > 0 && (spell.rage > 0.0 || spell.speed > 0.0) {
            let e = &mut body.effects;
            let rage = if hero {
                spell.rage * hero_rage
            } else {
                spell.rage
            };
            let speed = if picky {
                spell.speed_picky
            } else {
                spell.speed
            };
            e.boost_until = e.boost_until.max(now + spell.boost_ms);
            e.rage = e.rage.max(rage);
            e.speed = e.speed.max(speed);
        }
        if spell.haste > 0.0 {
            body.effects.haste = body.effects.haste.max(spell.haste);
            body.effects.haste_until = now + spell.boost_ms;
        }
        if spell.hide_ms > 0 {
            body.effects.hidden = body.effects.hidden.max(now + spell.hide_ms);
        }
        if spell.shield_ms > 0 {
            body.effects.shield = spell.shield;
            body.effects.shield_until = now + spell.shield_ms;
        }
        if spell.undying_ms > 0 {
            body.effects.undying = now + spell.undying_ms;
        }
        if spell.extra_health > 0.0 {
            let cap = if spell.extra_max > 0.0 {
                spell.extra_max
            } else {
                f32::INFINITY
            };
            let goal = body.stats.hp + (body.stats.hp * spell.extra_health).min(cap);
            if body.max_hp < goal {
                body.hp += goal - body.max_hp;
                body.max_hp = goal;
            }
        }
        if spell.damage < 0.0 {
            let amount = -spell.damage * if hero { spell.hero_mult } else { 1.0 };
            self.heal(id, amount);
        }
        if spell.clone_housing > 0.0 {
            let b = &self.bodies[id];
            if b.stats.kind == Kind::Troop && b.stats.housing <= cast.room {
                cast.room -= b.stats.housing;
                let (unit, team, pos) = (b.stats.clone(), b.team, b.pos);
                let at = self.jitter(pos);
                let copy = self.spawn(&unit, team, at);
                self.bodies[copy].dies_at = now + spell.clone_ms;
            }
        }
        if spell.recall_housing > 0.0 {
            self.recall(id, cast);
        }
    }

    /// Takes a troop off the field, it can be deployed again.
    fn recall(&mut self, id: usize, cast: &mut Cast) {
        let b = &self.bodies[id];
        if b.stats.kind != Kind::Troop || !b.deployed || b.stats.housing > cast.room {
            if b.stats.kind == Kind::Hero {
                self.warnings
                    .insert("Recall doesn't take heroes back".into());
            }
            return;
        }
        cast.room -= b.stats.housing;
        let (unit, hp) = (b.stats.clone(), b.hp);
        // A copy waits with its health, the old one leaves without dying.
        let copy = self.spawn(&unit, Team::Attack, [0.0; 2]);
        self.living.pop();
        self.casts.retain(|c| c.owner != Some(copy));
        let mut waiting = self.bodies.remove(copy);
        waiting.hp = hp;
        waiting.deployed = true;
        self.recalled.push(waiting);
        self.bodies[id].alive = false;
        self.bodies[id].deployed = false;
    }

    fn harm(&mut self, id: usize, spell: &Spell, at: P, d: f32) {
        let now = self.now;
        let body = &mut self.bodies[id];
        let hero = body.stats.kind == Kind::Hero;
        let stop = spell.freeze_ms.max(spell.stun_ms);
        if stop > 0 {
            if spell.freeze < 1.0 {
                combat::slow(&mut body.effects, now + stop, spell.freeze);
            } else {
                body.effects.freeze = body.effects.freeze.max(now + stop);
            }
        }
        if spell.speed < 0.0 {
            combat::slow(
                &mut body.effects,
                now + spell.boost_ms.max(500),
                -spell.speed,
            );
        }
        if spell.poison > 0.0 {
            let e = &mut body.effects;
            e.poison_pulses += 1.0;
            let ramp = if spell.poison_slow {
                (e.poison_pulses / tuning::POISON_RAMP).min(1.0)
            } else {
                1.0
            };
            let mult = if hero { spell.hero_mult } else { 1.0 };
            e.poison = e.poison.max(spell.poison * ramp * mult);
            e.poison_until = now + spell.boost_ms.max(500);
        }
        if spell.tornado > 0.0 && d > 0.1 {
            let step = (spell.tornado * spell.pulse_ms as f32 / 1000.0).min(d);
            body.pos = [0, 1].map(|a| body.pos[a] + (at[a] - body.pos[a]) / d * step);
            body.points.clear();
        }
        let mut damage = spell.share_troops * body.max_hp;
        if spell.damage > 0.0 {
            damage += Self::falloff(spell, d) * if hero { spell.hero_mult } else { 1.0 };
        }
        self.hurt_body(id, damage);
    }

    fn harm_site(&mut self, id: usize, spell: &Spell, at: P) {
        let now = self.now;
        let site = &mut self.sites[id];
        let is_wall = site.stats.class == Class::Wall;
        let stop = spell.freeze_ms.max(spell.stun_ms);
        if stop > 0 {
            if spell.freeze < 1.0 {
                combat::slow(&mut site.effects, now + stop, spell.freeze);
            } else {
                site.effects.freeze = site.effects.freeze.max(now + stop);
            }
        }
        // Invisibility hides buildings from troops as well.
        if spell.hide_ms > 0 {
            site.effects.hidden = site.effects.hidden.max(now + spell.hide_ms);
        }
        if spell.shield_ms > 0 && spell.for_defenders {
            site.effects.shield = spell.shield;
            site.effects.shield_until = now + spell.shield_ms;
        }
        if spell.breaks_walls && is_wall {
            return self.hurt_site(id, f32::MAX);
        }
        let mut damage = 0.0;
        if spell.damage > 0.0 {
            damage += Self::falloff(spell, site.solid.dist(at))
                * if is_wall { spell.wall_mult } else { 1.0 };
        }
        if spell.share_buildings > 0.0 {
            // On buildings every further earthquake does less: a third, a fifth.
            site.quakes_seen += 1;
            site.quakes = (site.quakes_seen - 1) / spell.pulses;
            let step = (2 * site.quakes + 1) as f32;
            damage += site.stats.hp
                * if is_wall {
                    // 1, 3, 5, 7 sixteenths: gone after the fourth.
                    1.01 * step / (tuning::QUAKES_PER_WALL.pow(2) * spell.pulses) as f32
                } else {
                    spell.share_buildings / step
                };
        }
        self.hurt_site(id, damage);
    }

    fn help_site(&mut self, id: usize, spell: &Spell) {
        let now = self.now;
        let e = &mut self.sites[id].effects;
        if spell.rage_buildings > 0.0 {
            e.rage = e.rage.max(spell.rage_buildings);
            e.boost_until = now + spell.boost_ms;
        }
        if spell.hide_ms > 0 {
            e.hidden = e.hidden.max(now + spell.hide_ms);
        }
    }

    /// Brings the nearest fallen hero back.
    fn revive(&mut self, spell: &Spell, at: P) {
        let fallen = self
            .heroes
            .iter()
            .filter_map(|h| h.body)
            .filter(|&i| !self.bodies[i].alive);
        let near = fallen
            .map(|i| (dist(self.bodies[i].pos, at), i))
            .filter(|f| f.0 <= spell.revive_radius);
        let Some((_, id)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            self.warnings
                .insert("a Revive Spell found no fallen hero".into());
            return;
        };
        let body = &mut self.bodies[id];
        body.alive = true;
        body.hp = body.max_hp * spell.revive;
        body.target = Target::None;
        body.effects = Effects::default();
        self.living.push(id);
        if let Some(aura) = self.bodies[id].stats.aura.clone() {
            self.cast_aura(aura, id, i32::MAX);
        }
    }

    /// Starts all abilities with this trigger. False if none was left.
    pub(super) fn start_abilities(&mut self, id: usize, trigger: Trigger) -> bool {
        let mut any = false;
        for n in 0..self.bodies[id].abilities.len() {
            let a = &mut self.bodies[id].abilities[n];
            if a.ability.trigger != trigger || a.uses == 0 {
                continue;
            }
            a.uses -= 1;
            any = true;
            // Dying units have no later.
            a.starts = self.now
                + if trigger == Trigger::Death {
                    0
                } else {
                    a.ability.delay
                };
            if a.starts <= self.now {
                self.begin(id, n);
            }
        }
        if any && !self.bodies[id].abilities.is_empty() {
            self.sum_mods(id);
        }
        any
    }

    pub(super) fn begin(&mut self, id: usize, n: usize) {
        let now = self.now;
        let a = &mut self.bodies[id].abilities[n];
        let ability = a.ability.clone();
        a.starts = 0;
        a.active = true;
        a.until = ability.length.map_or(i32::MAX, |l| now + l);
        a.hits = ability.hits.unwrap_or(0);
        if let Some(spawn) = ability
            .spawn
            .as_ref()
            .filter(|_| ability.spawn_per_damage == 0.0)
        {
            a.to_spawn = spawn.count;
            a.next_spawn = now;
        }
        if ability.heal > 0.0 {
            self.heal(id, ability.heal);
        }
        let (team, pos) = (self.bodies[id].team, self.bodies[id].pos);
        if let Some(aura) = ability.aura.clone() {
            self.cast_aura(aura, id, ability.length.map_or(i32::MAX, |l| now + l));
        }
        if let Some(mut spell) = ability.spell.clone() {
            let (delay, mut from) = (spell.first_ms, pos);
            if ability.extra.as_ref().is_some_and(|e| e.boosted) {
                Arc::make_mut(&mut spell).damage *= 1.0 + self.bodies[id].mods.damage;
                Arc::make_mut(&mut spell).min_damage *= 1.0 + self.bodies[id].mods.damage;
            }
            // The Baby Dragon sneezes at its target.
            if ability.extra.is_some()
                && let Some(to) = self.point_of(self.bodies[id].target, pos)
            {
                from = [0, 1].map(|a| 2.0 * pos[a] - to[a]);
            }
            self.push_cast(spell, team, pos, from, delay, Some(id), false, i32::MAX);
        }
        if let Some(extra) = &ability.extra
            && ability.is_tapped()
            && ability.attack.is_some()
        {
            // The new attack has a rhythm of its own, and may reach something else.
            let body = &mut self.bodies[id];
            body.swing = Swing::default();
            if extra.dash.is_some() {
                body.points.clear();
            }
            if extra.toggles {
                body.start_over();
            }
        }
        if let Some(shot) = &ability.shot {
            self.throw(id, shot);
        }
        if ability.stun_ms > 0 {
            match self.bodies[id].target {
                Target::Building(i) => {
                    let e = &mut self.sites[i].effects;
                    e.freeze = e.freeze.max(now + ability.stun_ms);
                }
                Target::Body(i) => {
                    let e = &mut self.bodies[i].effects;
                    e.freeze = e.freeze.max(now + ability.stun_ms);
                }
                Target::None => {}
            }
        }
        if ability.ends_battle_for_unit {
            self.kill(id, true);
        }
    }

    /// An ability's own shot goes at the current target, or its favorite.
    fn throw(&mut self, id: usize, shot: &Arc<Attack>) {
        let body = &self.bodies[id];
        let (pos, team) = (body.pos, body.team);
        let favorite = self.sites.iter().enumerate();
        let favorite =
            favorite.filter(|(_, s)| self.targetable(s) && self.matches(&shot.prefer, s));
        let favorite = favorite.min_by(|a, b| a.1.solid.dist(pos).total_cmp(&b.1.solid.dist(pos)));
        let target = match (body.target, favorite) {
            (Target::None, Some((i, _))) => Target::Building(i),
            (t, _) => t,
        };
        self.shoot(shot, shot.damage[0], team, Some(id), pos, target);
    }

    pub(super) fn step_abilities(&mut self, id: usize) {
        let now = self.now;
        for n in 0..self.bodies[id].abilities.len() {
            let a = &self.bodies[id].abilities[n];
            if a.starts > 0 && now >= a.starts {
                self.begin(id, n);
            }
            if !self.bodies[id].alive {
                return;
            }
            let a = &mut self.bodies[id].abilities[n];
            match a.ability.trigger {
                Trigger::Hurt(every) if a.hurt >= every as f32 && a.uses > 0 => {
                    a.hurt -= every as f32;
                    a.uses -= 1;
                    self.begin(id, n);
                }
                Trigger::Alone => {
                    let radius = a.ability.alone_radius;
                    let me = &self.bodies[id];
                    let friend = |&&i: &&usize| {
                        let b = &self.bodies[i];
                        i != id
                            && b.alive
                            && b.team == me.team
                            && b.stats.flying == me.stats.flying
                            && dist(b.pos, me.pos) <= radius
                    };
                    let alone = !self.living.iter().any(|i| friend(&i));
                    let a = &mut self.bodies[id].abilities[n];
                    a.active = alone;
                    a.until = i32::MAX;
                }
                _ => {}
            }
            self.spawn_from(id, n);
            let a = &mut self.bodies[id].abilities[n];
            if a.active && now >= a.until {
                self.end_ability(id, n);
            }
        }
        self.sum_mods(id);
    }

    fn spawn_from(&mut self, id: usize, n: usize) {
        let now = self.now;
        let (team, pos) = (self.bodies[id].team, self.bodies[id].pos);
        let a = &mut self.bodies[id].abilities[n];
        let Some(spawn) = a.ability.spawn.clone() else {
            return;
        };
        let batch = if a.ability.spawn_per_damage > 0.0 {
            // Yetimites come out as the Yeti loses health.
            if a.hurt < a.ability.spawn_per_damage || a.hits >= spawn.count {
                return;
            }
            a.hurt -= a.ability.spawn_per_damage;
            let batch = a.ability.spawn_batch.min(spawn.count - a.hits);
            a.hits += batch;
            batch
        } else {
            if a.to_spawn == 0 || now < a.next_spawn {
                return;
            }
            let batch = a.ability.spawn_batch.min(a.to_spawn);
            a.to_spawn -= batch;
            a.next_spawn = now + a.ability.spawn_ms;
            batch
        };
        let gift = a.ability.gift.clone();
        for _ in 0..batch {
            let at = self.around(pos, spawn.distance);
            let child = self.spawn(&spawn.unit, team, at);
            if let Some(gift) = &gift {
                let n = self.bodies[child].abilities.len();
                self.bodies[child].abilities.push(AbilityState::new(gift));
                self.begin(child, n);
                self.sum_mods(child);
            }
        }
    }

    pub(super) fn sum_mods(&mut self, id: usize) {
        let body = &mut self.bodies[id];
        let mut m = Mods::default();
        for a in body.abilities.iter().filter(|a| a.active) {
            let b = &a.ability;
            m.speed = m.speed.max(b.speed);
            m.damage += b.damage;
            m.haste += b.haste;
            m.flat += b.flat;
            m.shield = m.shield.max(b.shield);
            m.regen += b.regen;
            m.leech += b.leech;
            m.invisible |= b.invisible;
            m.untouchable |= b.untouchable;
            m.idle |= b.idle;
            if let Some(extra) = &b.extra {
                m.dash = m.dash.or(extra.dash);
                m.rooted |= extra.roots;
            }
            if let Some(change) = &b.attack {
                m.attack = Some(merge(
                    m.attack.as_ref().unwrap_or(&body.stats.attack),
                    change,
                ));
            }
        }
        body.mods = m;
    }
}

/// An ability's row only names what it changes.
fn merge(base: &Arc<Attack>, change: &Attack) -> Arc<Attack> {
    let mut a = (**base).clone();
    if change.range > 0.0 {
        a.range = change.range;
    }
    if change.period > TICK_MS {
        // The damage per hit stays, so a faster attack does more.
        a.windup = a.windup * change.period / a.period.max(1);
        a.period = change.period;
    }
    if change.damage[0] != 0.0 || change.only_spell {
        a.damage = change.damage;
    }
    if change.splash > 0.0 {
        a.splash = change.splash;
    }
    if change.stun_ms > 0 {
        a.stun_ms = change.stun_ms;
    }
    if change.rolls > 0.0 {
        a.rolls = change.rolls;
    }
    if change.share > 0.0 {
        a.share = change.share;
    }
    if change.frost_ms > 0 {
        (a.frost_ms, a.frost) = (change.frost_ms, change.frost);
    }
    if change.poison.is_some() {
        a.poison = change.poison.clone();
    }
    if change.extra_mult > 1.0 {
        (a.extra_mult, a.extra_target) = (change.extra_mult, change.extra_target.clone());
    }
    if change.jumps > 0 {
        (a.jumps, a.jump_range, a.jump_keep) = (change.jumps, change.jump_range, change.jump_keep);
        a.jump_ms = change.jump_ms;
    }
    if change.projectile.is_some() {
        a.projectile = change.projectile.clone();
    }
    Arc::new(a)
}
