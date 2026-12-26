//! Shots, damage, healing and dying.

use super::*;
use crate::stats::{Blast, Prefer, Wave};

impl Battle<'_> {
    pub(super) fn spawn(&mut self, unit: &Arc<Unit>, team: Team, pos: P) -> usize {
        let id = self.bodies.len();
        let abilities = unit.abilities.iter().map(AbilityState::new);
        self.bodies.push(Body {
            stats: unit.clone(),
            team,
            pos,
            hp: unit.hp,
            max_hp: unit.hp,
            alive: true,
            idle_until: self.now + unit.idle_ms,
            target: Target::None,
            points: Vec::new(),
            wall: None,
            chose: false,
            to_spot: false,
            opened: false,
            useful_at: self.now,
            aimed_at: pos,
            // Units take turns looking around.
            scan_at: self.now + (id as i32 % 5) * TICK_MS,
            swing: Swing::default(),
            charges: unit.attack.charges.unwrap_or(0),
            effects: Effects::default(),
            abilities: abilities.collect(),
            mods: Mods::default(),
            master: None,
            below: false,
            push: [0.0; 2],
            push_until: 0,
            dies_at: i32::MAX,
            cargo: Vec::new(),
            bunker: unit
                .bunker
                .iter()
                .map(|b| {
                    let gap = unit.bunker_ms / b.count as i32;
                    (b.unit.clone(), b.count, self.now + unit.idle_ms, gap)
                })
                .collect(),
            summon_at: self.now + unit.idle_ms + unit.summon.as_ref().map_or(0, |s| s.first),
            summon_ready: 0,
            summoned: Vec::new(),
            evolves_at: if unit.evolve_ms > 0 {
                self.now + unit.evolve_ms
            } else {
                i32::MAX
            },
            home: None,
            deployed: false,
            crew: None,
            charging: self.now,
        });
        self.living.push(id);
        if let Some(aura) = unit.aura.clone() {
            self.cast_aura(aura, id, i32::MAX);
        }
        self.start_abilities(id, Trigger::Always);
        id
    }

    /// Fires at a target: right away, or as something that flies there.
    pub(super) fn shoot(
        &mut self,
        attack: &Arc<Attack>,
        damage: f32,
        team: Team,
        shooter: Option<usize>,
        from: P,
        target: Target,
    ) {
        let Some(mut point) = self.point_of(target, from) else {
            return;
        };
        let scatter = attack.projectile.as_ref().map_or(0.0, |p| p.scatter);
        if scatter > 0.0 {
            // Anywhere in the circle.
            let (turn, far) = (self.random() * std::f32::consts::TAU, self.random().sqrt());
            point = [
                point[0] + turn.cos() * far * scatter,
                point[1] + turn.sin() * far * scatter,
            ];
        }
        let due = match &attack.projectile {
            None => self.now,
            Some(p) if p.fixed_ms > 0 => self.now + p.fixed_ms + p.delay_ms,
            Some(p) if p.speed > 0.0 => {
                self.now + (dist(from, point) / p.speed * 1000.0) as i32 + p.delay_ms
            }
            Some(p) => self.now + p.delay_ms,
        };
        let shot = Shot {
            due,
            from,
            point,
            target,
            team,
            attack: attack.clone(),
            damage,
            shooter,
            jumped: false,
        };
        if let Some(replay) = &mut self.replay {
            replay.shot(
                self.now,
                due,
                from,
                point,
                team == Team::Attack,
                damage < 0.0,
            );
        }
        if due <= self.now {
            self.land(shot)
        } else {
            self.shots.push(shot)
        }
    }

    /// Where a shot from `from` hits a target.
    pub(super) fn point_of(&self, target: Target, from: P) -> Option<P> {
        match target {
            Target::None => None,
            Target::Building(i) => Some(self.sites[i].solid.nearest(from)),
            Target::Body(i) => Some(self.bodies[i].pos),
        }
    }

    pub(super) fn step_shots(&mut self) {
        let mut i = 0;
        while i < self.shots.len() {
            if self.shots[i].due <= self.now {
                let shot = self.shots.swap_remove(i);
                self.land(shot);
            } else {
                i += 1;
            }
        }
    }

    fn land(&mut self, shot: Shot) {
        let attack = shot.attack.clone();
        let homing = attack.projectile.as_ref().is_none_or(|p| p.homing);
        let mut point = shot.point;
        if let (true, Target::Body(i)) = (homing, shot.target)
            && self.bodies[i].alive
        {
            point = self.bodies[i].pos;
        }
        if let (true, Target::Building(i)) = (homing, shot.target) {
            point = self.sites[i].center;
        }
        if shot.damage < 0.0 {
            return self.heal_area(&shot, point);
        }
        if let Some((radius, extra)) = attack.pierce {
            self.pierce(&shot, point, radius, extra);
        } else if attack.splash > 0.0 {
            let center = match shot.shooter {
                Some(i) if attack.from_self => self.bodies[i].pos,
                None if attack.from_self => shot.from,
                _ => point,
            };
            self.area(&attack, shot.damage, shot.team, center, shot.target);
            if let Some(wave) = attack.wave {
                let boost = shot.damage / attack.damage[0].max(1.0);
                self.wave(&attack, wave, boost, shot.team, center);
            }
        } else {
            self.hit(&attack, shot.damage, shot.team, shot.target, shot.from);
        }
        self.jump_on(&shot);
        self.spike(&shot);
        if let Some(spell) = attack.projectile.as_ref().and_then(|p| p.hit_spell.clone()) {
            self.cast_from(spell, shot.team, point, shot.from, 0);
        }
    }

    /// Chains and bounces to the nearest others. They start at the middle of a
    /// building, not at the edge that was hit.
    fn jump_on(&mut self, shot: &Shot) {
        let attack = &shot.attack;
        if attack.jumps == 0 || shot.jumped {
            return;
        }
        if attack.rolls > 0.0 {
            return self.roll_on(shot);
        }
        let middle = |battle: &Self, target| match target {
            Target::None => None,
            Target::Building(i) => Some(battle.sites[i].center),
            Target::Body(i) => Some(battle.bodies[i].pos),
        };
        let mut done = vec![shot.target];
        let Some(mut at) = middle(self, shot.target) else {
            return;
        };
        let mut damage = shot.damage;
        for n in 1..=attack.jumps as i32 {
            if !attack.fans || n == 1 {
                damage *= attack.jump_keep;
            }
            let Some(next) = self.nearest_enemy(shot.team, attack, at, attack.jump_range, &done)
            else {
                break;
            };
            let from = at;
            let to = middle(self, next).unwrap_or(at);
            done.push(next);
            if !attack.fans {
                at = to;
            }
            let jump = Shot {
                due: self.now + n * attack.jump_ms,
                from,
                point: to,
                target: next,
                team: shot.team,
                attack: attack.clone(),
                damage,
                shooter: shot.shooter,
                jumped: true,
            };
            if attack.jump_ms > 0 {
                self.shots.push(jump);
            } else if attack.splash > 0.0 {
                self.area(attack, damage, shot.team, to, next);
            } else {
                self.hit(attack, damage, shot.team, next, from);
            }
        }
    }

    /// A boulder lands again further along the same line, and hits what's there.
    fn roll_on(&mut self, shot: &Shot) {
        let length = dist(shot.from, shot.point);
        if length < 0.01 {
            return;
        }
        let way = [0, 1].map(|a| (shot.point[a] - shot.from[a]) / length);
        let speed = shot.attack.projectile.as_ref().map_or(0.0, |p| p.speed);
        let mut from = shot.point;
        for n in 1..=shot.attack.jumps {
            let far = shot.attack.rolls * n as f32;
            let point = [0, 1].map(|a| shot.point[a] + way[a] * far);
            let time = if speed > 0.0 {
                far / speed * 1000.0
            } else {
                0.0
            };
            self.shots.push(Shot {
                due: self.now + time as i32,
                from,
                point,
                target: Target::None,
                team: shot.team,
                attack: shot.attack.clone(),
                damage: shot.damage,
                shooter: shot.shooter,
                jumped: true,
            });
            from = point;
        }
    }

    /// The Spiky Tower throws spikes at who hits it.
    fn spike(&mut self, shot: &Shot) {
        let (Target::Building(i), Some(by)) = (shot.target, shot.shooter) else {
            return;
        };
        let site = &self.sites[i];
        let Some((attack, pause)) = site.stats.spikes.clone() else {
            return;
        };
        let frozen = site.effects.freeze > self.now;
        if !site.alive || frozen || site.spell_ready > self.now || shot.team == Team::Defend {
            return;
        }
        let center = site.center;
        self.sites[i].spell_ready = self.now + pause;
        self.shoot(&attack, 0.0, Team::Defend, None, center, Target::Body(by));
    }

    fn nearest_enemy(
        &self,
        team: Team,
        attack: &Attack,
        at: P,
        range: f32,
        skip: &[Target],
    ) -> Option<Target> {
        let mut best = (range, None);
        for &i in &self.living {
            if self.bodies[i].team != team
                && self.can_hit(attack, i)
                && !skip.contains(&Target::Body(i))
            {
                let d = dist(self.bodies[i].pos, at);
                if d <= best.0 {
                    best = (d, Some(Target::Body(i)));
                }
            }
        }
        // The one recorded bolt that had the choice went to a hero, though a
        // building was nearer.
        if team == Team::Attack && attack.ground && best.1.is_none() {
            for (i, s) in self.sites.iter().enumerate() {
                if self.targetable(s)
                    && s.stats.class != Class::Wall
                    && !skip.contains(&Target::Building(i))
                {
                    let d = s.footprint().dist(at);
                    let wins = match best.1 {
                        Some(Target::Building(b)) => s.order < self.sites[b].order,
                        Some(_) => false,
                        None => true,
                    };
                    if d < best.0 || (d == best.0 && wins) {
                        best = (d, Some(Target::Building(i)));
                    }
                }
            }
        }
        best.1
    }

    fn pierce(&mut self, shot: &Shot, point: P, radius: f32, extra: f32) {
        let length = dist(shot.from, point).max(0.01);
        let way = [
            (point[0] - shot.from[0]) / length,
            (point[1] - shot.from[1]) / length,
        ];
        let reach = length + extra;
        let close = |p: P, half: f32| {
            let v = [p[0] - shot.from[0], p[1] - shot.from[1]];
            let along = (v[0] * way[0] + v[1] * way[1]).clamp(0.0, reach);
            let nearest = [shot.from[0] + way[0] * along, shot.from[1] + way[1] * along];
            Square { center: p, half }.dist(nearest) <= radius
        };
        for n in 0..self.living.len() {
            let i = self.living[n];
            let b = &self.bodies[i];
            if b.alive && b.team != shot.team && self.layer(&shot.attack, i) && close(b.pos, 0.0) {
                self.hit(
                    &shot.attack,
                    shot.damage,
                    shot.team,
                    Target::Body(i),
                    shot.from,
                );
            }
        }
        if shot.team == Team::Attack {
            for i in 0..self.sites.len() {
                let s = &self.sites[i];
                if s.alive && !s.hidden && close(s.center, s.solid.half) {
                    self.hit(
                        &shot.attack,
                        shot.damage,
                        shot.team,
                        Target::Building(i),
                        shot.from,
                    );
                }
            }
        }
    }

    fn layer(&self, attack: &Attack, body: usize) -> bool {
        if self.bodies[body].stats.flying {
            attack.air
        } else {
            attack.ground
        }
    }

    /// Whether a unit can be picked as a target.
    pub(super) fn can_hit(&self, attack: &Attack, body: usize) -> bool {
        let b = &self.bodies[body];
        b.alive
            && !b.below
            && !b.mods.invisible
            && !b.mods.untouchable
            && b.effects.hidden <= self.now
            && self.layer(attack, body)
    }

    pub(super) fn targetable(&self, site: &Site) -> bool {
        site.alive && !site.hidden && site.effects.hidden <= self.now
    }

    /// Full damage to everything around a point: units by their middle,
    /// buildings and walls by the edge of their footprint.
    pub(super) fn area(&mut self, attack: &Attack, damage: f32, team: Team, at: P, target: Target) {
        for n in 0..self.living.len() {
            let i = self.living[n];
            let b = &self.bodies[i];
            if b.alive
                && b.team != team
                && self.layer(attack, i)
                && dist(b.pos, at) <= attack.splash
            {
                self.hit(attack, damage, team, Target::Body(i), at);
            }
        }
        if team == Team::Attack {
            for i in 0..self.sites.len() {
                let s = &self.sites[i];
                let spared = s.stats.class == Class::Wall && attack.spares_walls;
                let near = target == Target::Building(i) || s.footprint().dist(at) < attack.splash;
                if s.alive && !s.hidden && near && !spared {
                    self.hit(attack, damage, team, Target::Building(i), at);
                }
            }
        }
    }

    /// The second circle, for everything that the first didn't reach.
    fn wave(&mut self, attack: &Attack, wave: Wave, boost: f32, team: Team, at: P) {
        let damage = |d: f32| {
            let t = ((d - wave.start) / (wave.end - wave.start).max(0.01)).clamp(0.0, 1.0);
            boost * (wave.damage + (wave.least - wave.damage) * t)
        };
        let reached = attack.splash..wave.end;
        for n in 0..self.living.len() {
            let i = self.living[n];
            let d = dist(self.bodies[i].pos, at);
            if reached.contains(&d) && self.layer(attack, i) {
                self.hit(attack, damage(d), team, Target::Body(i), at);
            }
        }
        for i in 0..self.sites.len() {
            let d = self.sites[i].footprint().dist(at);
            if team == Team::Attack && !self.sites[i].hidden && reached.contains(&d) {
                self.hit(attack, damage(d), team, Target::Building(i), at);
            }
        }
    }

    pub(super) fn matches(&self, prefer: &Prefer, site: &Site) -> bool {
        match prefer {
            Prefer::Any => false,
            Prefer::Building(name) => site.stats.name == *name,
            Prefer::Class(class) => {
                site.stats.class == *class
                    || site.stats.also == Some(*class)
                    // Awake Town Halls and armed huts are defenses too.
                    || (*class == Class::Defense
                        && site.stats.counts_as_defense_awake
                        && site.awake
                        && site.attack.is_some())
            }
        }
    }

    fn hit(&mut self, attack: &Attack, damage: f32, team: Team, target: Target, from: P) {
        match target {
            Target::None => {}
            Target::Building(i) => {
                let site = &self.sites[i];
                if !site.alive {
                    return;
                }
                let mut damage = damage + attack.share * site.stats.hp;
                if attack.prefer_mult != 1.0 && self.matches(&attack.prefer, site) {
                    damage *= attack.prefer_mult;
                }
                if attack.extra_mult != 1.0 && self.matches(&attack.extra_target, site) {
                    damage *= attack.extra_mult;
                }
                if attack.frost_ms > 0 {
                    let until = self.now + attack.frost_ms;
                    slow(&mut self.sites[i].effects, until, attack.frost);
                }
                if attack.stun_ms > 0 {
                    let e = &mut self.sites[i].effects;
                    e.freeze = e.freeze.max(self.now + attack.stun_ms);
                }
                self.hurt_site(i, damage);
            }
            Target::Body(i) => {
                if !self.bodies[i].alive || self.bodies[i].team == team {
                    return;
                }
                let now = self.now;
                let body = &mut self.bodies[i];
                let mut damage = damage + attack.share * body.max_hp;
                if body.stats.kind == Kind::Hero {
                    damage *= attack.hero_mult;
                }
                if attack.frost_ms > 0 {
                    slow(&mut body.effects, now + attack.frost_ms, attack.frost);
                }
                if let Some((poison, length)) = &attack.poison {
                    let effects = &mut body.effects;
                    effects.poison_until = now + length;
                    effects.poison = effects.poison.max(poison.poison);
                    effects.poison_pulses += 1.0;
                    slow(effects, now + length, -poison.speed);
                }
                if attack.pushback > 0.0 && body.stats.housing <= attack.push_housing {
                    push(body, from, attack.pushback, now);
                }
                self.hurt_body(i, damage);
            }
        }
    }

    pub(super) fn hurt_site(&mut self, id: usize, damage: f32) {
        let now = self.now;
        let site = &mut self.sites[id];
        if !site.alive || damage <= 0.0 {
            return;
        }
        let shield = if site.effects.shield_until > now {
            site.effects.shield
        } else {
            0.0
        };
        let damage = (damage * (1.0 - shield)).min(site.hp);
        site.hp -= damage;
        if site.stats.wake_damaged && !site.awake {
            site.awake = true;
        }
        // Storages and collectors pay out with every hit.
        let share = match (site.stats.loot_when_destroyed, site.hp <= 0.01) {
            (true, true) => 1.0,
            (true, false) => 0.0,
            (false, _) => damage / site.stats.hp,
        };
        self.taken.gold += site.loot.gold * share;
        self.taken.elixir += site.loot.elixir * share;
        self.taken.dark += site.loot.dark * share;
        if site.hp > 0.01 {
            let quarter = |hp: f32| (hp / site.stats.hp * 4.0).ceil();
            if site.stats.class == Class::Wall && quarter(site.hp) != quarter(site.hp + damage) {
                self.price_wall(id);
            }
            return;
        }
        site.hp = 0.0;
        site.alive = false;
        let (solid, stats, center) = (site.solid, site.stats.clone(), site.center);
        self.map.clear(solid);
        if stats.class == Class::Wall {
            // Whoever is at another wall looks for a new way.
            for body in &mut self.bodies {
                body.opened |= body.wall.is_some_and(|w| w != id);
            }
            return;
        }
        self.destroyed += 1;
        // Its weapon wakes up at 51% too, not only when it's hit.
        if self.destroyed * 100 > 50 * self.count {
            for site in self.sites.iter_mut().filter(|s| s.stats.wake_damaged) {
                site.awake = true;
            }
        }
        self.town_hall_down |= stats.class == Class::TownHall;
        if stats.name == "Clan Castle" {
            self.guards.clear();
        }
        if let Some(spawn) = &stats.leaves {
            for _ in 0..spawn.count {
                let at = self.around(center, spawn.distance);
                self.spawn(&spawn.unit, Team::Defend, at);
            }
        }
        if let Some(blast) = &stats.blast {
            self.fuse(blast, Team::Defend, center, blast.hits_air, None);
        }
        if let Some(spell) = &stats.blast_spell {
            let delay = stats.blast.as_ref().map_or(0, |b| b.delay);
            self.cast_from(spell.clone(), Team::Defend, center, center, delay);
        }
        let limit =
            self.data
                .global("HIDDEN_BUILDING_APPEAR_DESTRUCTION_PERCENTAGE", 50.0) as u32;
        if self.destroyed * 100 > limit * self.count {
            self.reveal(|_| true);
        }
    }

    /// Shows hidden Teslas. Every attacker thinks again when one appears.
    pub(super) fn reveal(&mut self, which: impl Fn(&Site) -> bool) {
        let mut any = false;
        for id in 0..self.sites.len() {
            let site = &mut self.sites[id];
            if site.hidden && site.alive && which(site) {
                site.hidden = false;
                any = true;
                let solid = site.solid;
                self.map.block(solid, None);
            }
        }
        if any {
            for &i in &self.living {
                let body = &mut self.bodies[i];
                if body.team == Team::Attack && matches!(body.target, Target::Building(_)) {
                    body.target = Target::None;
                }
            }
        }
    }

    /// A death blast after its delay.
    pub(super) fn fuse(
        &mut self,
        blast: &Blast,
        team: Team,
        at: P,
        air: bool,
        like: Option<&Attack>,
    ) {
        let mut attack = Attack {
            splash: blast.radius,
            air,
            ground: true,
            prefer_mult: 1.0,
            extra_mult: 1.0,
            hero_mult: 1.0,
            ..Attack::default()
        };
        if let Some(like) = like {
            attack.prefer = like.prefer.clone();
            attack.prefer_mult = like.prefer_mult;
        }
        self.shots.push(Shot {
            due: self.now + blast.delay,
            from: at,
            point: at,
            target: Target::None,
            team,
            attack: Arc::new(attack),
            damage: blast.damage,
            shooter: None,
            jumped: false,
        });
    }

    pub(super) fn hurt_body(&mut self, id: usize, damage: f32) {
        let now = self.now;
        let body = &mut self.bodies[id];
        if !body.alive || damage <= 0.0 {
            return;
        }
        let mut shield = body.mods.shield;
        if body.effects.shield_until > now {
            shield = shield.max(body.effects.shield);
        }
        let damage = damage * (1.0 - shield);
        body.hp -= damage;
        if body.effects.undying > now {
            body.hp = body.hp.max(1.0);
        }
        for a in &mut body.abilities {
            a.hurt += damage;
        }
        if body.hp > 0.01 {
            return;
        }
        self.kill(id, true);
    }

    /// `by_enemy` is false for suicide attacks, which leave no death blast.
    pub(super) fn kill(&mut self, id: usize, by_enemy: bool) {
        if by_enemy && self.last_ability(id) {
            return;
        }
        // Heroes use their ability before they fall.
        let is_hero =
            self.bodies[id].stats.kind == Kind::Hero && self.bodies[id].team == Team::Attack;
        if by_enemy && is_hero && self.bodies[id].crew.is_none() {
            self.bodies[id].hp = 1.0;
            if self.start_abilities(id, Trigger::Player) && self.bodies[id].hp > 1.0 {
                return;
            }
        }
        let body = &mut self.bodies[id];
        body.hp = 0.0;
        body.alive = false;
        let (stats, team, pos, master) = (body.stats.clone(), body.team, body.pos, body.master);
        let cargo = std::mem::take(&mut body.cargo);
        let bunker = std::mem::take(&mut body.bunker);
        let crew = body.crew;
        if by_enemy && let Some(blast) = &stats.leaves {
            self.fuse(blast, team, pos, blast.hits_air, Some(&stats.attack));
        }
        if let Some(spawn) = stats
            .death_spawn
            .as_ref()
            .filter(|_| by_enemy || !stats.spawn_on_attack)
        {
            for _ in 0..spawn.count {
                let at = self.around(pos, spawn.distance);
                let child = self.spawn(&spawn.unit, team, at);
                self.bodies[child].master = master;
                if spawn.unit.crew.as_ref().is_some_and(|c| c.carries) {
                    self.bodies[child].crew = crew;
                }
            }
        }
        let inside = cargo
            .into_iter()
            .chain(bunker.into_iter().map(|b| (b.0, b.1)));
        for (unit, count) in inside {
            for _ in 0..count {
                let at = self.jitter(pos);
                self.spawn(&unit, team, at);
            }
        }
        self.start_abilities(id, Trigger::Death);
        // Pets of a fallen hero go on alone.
        for n in 0..self.living.len() {
            let pet = self.living[n];
            if self.bodies[pet].alive && self.bodies[pet].master == Some(id) {
                self.start_abilities(pet, Trigger::MasterDeath);
            }
        }
    }

    fn heal_area(&mut self, shot: &Shot, at: P) {
        let attack = &shot.attack;
        let Target::Body(first) = shot.target else {
            return;
        };
        for n in 0..self.living.len() {
            let i = self.living[n];
            let b = &self.bodies[i];
            let near = i == first || (attack.splash > 0.0 && dist(b.pos, at) <= attack.splash);
            if b.alive
                && b.team == shot.team
                && near
                && self.layer(attack, i)
                && Some(i) != shot.shooter
            {
                let is_hero = b.stats.kind == Kind::Hero;
                self.heal(
                    i,
                    -shot.damage * if is_hero { attack.hero_mult } else { 1.0 },
                );
            }
        }
    }

    pub(super) fn heal(&mut self, id: usize, amount: f32) {
        let body = &mut self.bodies[id];
        if body.stats.healable {
            body.hp = (body.hp + amount).min(body.max_hp);
        }
    }
}

/// The strongest slowdown counts, `by` is a share.
pub(super) fn slow(effects: &mut Effects, until: i32, by: f32) {
    if by > 0.0 {
        effects.slow = effects.slow.max(by);
        effects.slow_until = effects.slow_until.max(until);
    }
}

pub(super) fn push(body: &mut Body, from: P, tiles: f32, now: i32) {
    let away = [body.pos[0] - from[0], body.pos[1] - from[1]];
    let length = (away[0] * away[0] + away[1] * away[1]).sqrt().max(0.01);
    body.push = away.map(|v| v / length * tuning::PUSH_SPEED);
    body.push_until = now + (tiles / tuning::PUSH_SPEED * 1000.0) as i32;
    body.points.clear();
}

/// Throws a unit so many tiles along a way of length 1.
pub(super) fn shove(body: &mut Body, way: P, tiles: f32, ms: i32, now: i32) {
    body.push = way.map(|v| v * tiles * 1000.0 / ms as f32);
    body.push_until = now + ms;
    body.start_over();
}
