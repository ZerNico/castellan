//! How units think, walk and attack.

use super::*;
use crate::map::{Goal, Path, Walker};
use crate::stats::Prefer;

/// Spots around a building that troops compare.
const SPOTS: usize = 24;

/// Distances closer than this count as equal.
const SAME: f32 = 0.01;

impl Battle<'_> {
    pub(super) fn step_body(&mut self, id: usize) {
        self.step_effects(id);
        if !self.bodies[id].alive {
            return;
        }
        if !self.bodies[id].abilities.is_empty() {
            self.step_abilities(id);
            if !self.bodies[id].alive {
                return;
            }
        }
        let now = self.now;
        let body = &mut self.bodies[id];
        if body.push_until > now {
            let dt = TICK_MS as f32 / 1000.0;
            let limit = [-tuning::BORDER, tuning::MAP + tuning::BORDER - 0.01];
            body.pos = [0, 1].map(|a| (body.pos[a] + body.push[a] * dt).clamp(limit[0], limit[1]));
            body.swing.stop();
            return;
        }
        if body.effects.freeze > now {
            body.swing.stop();
            return;
        }
        if body.idle_until > now {
            return;
        }
        self.release_bunker(id);
        self.summon(id);
        let body = &self.bodies[id];
        if body.mods.idle || (body.stats.speed == 0.0 && body.stats.attack.damage[0] == 0.0) {
            return;
        }
        let attack = body
            .mods
            .attack
            .clone()
            .unwrap_or_else(|| body.stats.attack.clone());
        if attack.damage[0] < 0.0 {
            self.find_patient(id, &attack);
        } else if body.team == Team::Defend {
            self.find_attacker(id, &attack);
        } else {
            self.find_enemy(id, &attack);
        }
        self.fight(id, &attack);
    }

    fn step_effects(&mut self, id: usize) {
        let now = self.now;
        let dt = TICK_MS as f32 / 1000.0;
        let body = &mut self.bodies[id];
        if now >= body.dies_at {
            return self.kill(id, false);
        }
        if now >= body.evolves_at {
            // The Druid turns into a Bear: like dying, but on its own.
            body.evolves_at = i32::MAX;
            return self.kill(id, true);
        }
        let e = &mut body.effects;
        if e.slow_until <= now {
            e.slow = 0.0;
        }
        if e.boost_until <= now {
            (e.rage, e.speed) = (0.0, 0.0);
        }
        if e.haste_until <= now {
            e.haste = 0.0;
        }
        let mut loss = body.stats.decay * dt;
        if e.poison_until > now {
            loss += e.poison * dt;
        } else {
            (e.poison, e.poison_pulses) = (0.0, 0.0);
        }
        if body.mods.regen > 0.0 {
            body.hp = (body.hp + body.mods.regen * dt).min(body.max_hp);
        }
        if loss > 0.0 {
            self.hurt_body(id, loss);
        }
    }

    /// Siege Barracks and Furnace let their troops out over time.
    fn release_bunker(&mut self, id: usize) {
        if self.bodies[id].bunker.is_empty() {
            return;
        }
        let (now, pos, team) = (self.now, self.bodies[id].pos, self.bodies[id].team);
        let mut out = Vec::new();
        for b in &mut self.bodies[id].bunker {
            if b.1 > 0 && now >= b.2 {
                b.1 -= 1;
                b.2 += b.3;
                out.push(b.0.clone());
            }
        }
        self.bodies[id].bunker.retain(|b| b.1 > 0);
        for unit in out {
            let at = self.jitter(pos);
            self.spawn(&unit, team, at);
        }
        if self.bodies[id].bunker.is_empty() && self.bodies[id].stats.speed == 0.0 {
            self.kill(id, false);
        }
    }

    fn summon(&mut self, id: usize) {
        let body = &self.bodies[id];
        let Some(summon) = body.stats.summon.clone() else {
            return;
        };
        if body.summon_ready > 0 {
            if self.now < body.summon_ready {
                return;
            }
            let (pos, team) = (body.pos, body.team);
            self.bodies[id].summon_ready = 0;
            self.bodies[id].summon_at = self.now + summon.cooldown;
            for _ in 0..summon.count {
                if self.bodies[id].summoned.len() >= summon.limit as usize {
                    break;
                }
                let at = self.around(pos, 1.0);
                let child = self.spawn(&summon.unit, team, at);
                self.bodies[id].summoned.push(child);
            }
        } else if self.now >= body.summon_at {
            let there = matches!(body.target, Target::Building(i) if self.reaches(id, &body.stats.attack, i));
            if summon.at_target && !there {
                return;
            }
            let bodies = &self.bodies;
            let left: Vec<usize> = body
                .summoned
                .iter()
                .copied()
                .filter(|&c| bodies[c].alive)
                .collect();
            let room = left.len() < summon.limit as usize;
            let now = self.now;
            let body = &mut self.bodies[id];
            body.summoned = left;
            if room {
                body.summon_ready = now + summon.time.max(1);
                body.idle_until = now + summon.time;
            }
        }
    }

    fn still_there(&self, id: usize, attack: &Attack) -> bool {
        match self.bodies[id].target {
            Target::None => false,
            // Siege machines go on to the Town Hall's remains.
            Target::Building(i) => {
                self.targetable(&self.sites[i]) || self.bodies[id].stats.walk_to_town_hall
            }
            Target::Body(i) => {
                self.can_hit(attack, i) || (attack.damage[0] < 0.0 && self.bodies[i].alive)
            }
        }
    }

    fn set_target(&mut self, id: usize, target: Target) {
        let body = &mut self.bodies[id];
        if body.target != target {
            body.target = target;
            body.points.clear();
            body.wall = None;
            body.swing.stop();
        }
    }

    /// The nearest enemy unit within `radius` that the attack can hit.
    fn nearest_body(&self, id: usize, attack: &Attack, radius: f32) -> Option<usize> {
        let me = &self.bodies[id];
        let mut best: Option<(f32, usize)> = None;
        for &i in &self.living {
            if self.bodies[i].team == me.team || !self.can_hit(attack, i) {
                continue;
            }
            let mut d = dist(self.bodies[i].pos, me.pos);
            if d > radius {
                continue;
            }
            if me.stats.prefers_heroes && self.bodies[i].stats.kind == Kind::Hero {
                d -= 1000.0;
            }
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, i));
            }
        }
        best.map(|b| b.1)
    }

    fn scan_due(&mut self, id: usize) -> bool {
        let due = self.now >= self.bodies[id].scan_at;
        if due {
            self.bodies[id].scan_at = self.now + tuning::SCAN_MS;
        }
        due
    }

    /// Attackers: buildings, and defending units if they don't prefer a class
    /// of buildings that's still there.
    fn find_enemy(&mut self, id: usize, attack: &Attack) {
        let due = self.scan_due(id);
        let mut valid = self.still_there(id, attack);
        // Someone who can't catch an enemy for a while thinks again. Buildings
        // aren't forgotten, however long the way is.
        let forget = self.data.rules.forget_ms;
        let chases = matches!(self.bodies[id].target, Target::Body(_));
        if chases && self.now - self.bodies[id].useful_at > forget {
            self.bodies[id].useful_at = self.now;
            valid = false;
        } else if !valid && self.bodies[id].target != Target::None {
            // Losing a target takes a moment to get over, except for heroes.
            self.set_target(id, Target::None);
            if self.bodies[id].stats.kind != Kind::Hero {
                let [least, most] = tuning::THINK_MS;
                let wait = least + (self.random() * (most - least) as f32) as i32;
                self.bodies[id].scan_at = self.now + wait;
                return;
            }
        }
        let chasing = valid && matches!(self.bodies[id].target, Target::Body(_));
        // Their first choice is a building, and they finish a strike they began.
        let body = &self.bodies[id];
        let free = body.chose && !body.swing.winding && !body.stats.walk_to_town_hall;
        if due && !chasing && free {
            let open = match &attack.prefer {
                Prefer::Any => true,
                Prefer::Class(Class::Wall) => false,
                prefer => !self
                    .sites
                    .iter()
                    .any(|s| self.targetable(s) && self.matches(prefer, s)),
            };
            // Without defenders there's nothing to look for.
            let any = open
                && self
                    .living
                    .iter()
                    .any(|&i| self.bodies[i].team == Team::Defend);
            if any && let Some(enemy) = self.nearest_body(id, attack, tuning::ALERT_RADIUS) {
                return self.set_target(id, Target::Body(enemy));
            }
        }
        let idle = self.bodies[id].target == Target::None;
        let hero = self.bodies[id].stats.kind == Kind::Hero;
        if valid || (idle && !due && !hero) {
            return;
        }
        // A pet helps its hero first.
        let master = self.bodies[id].master.filter(|&m| self.bodies[m].alive);
        if let (Some(m), Prefer::Any) = (master, &attack.prefer) {
            let target = self.bodies[m].target;
            let fits = match target {
                Target::None => false,
                Target::Building(i) => self.targetable(&self.sites[i]),
                Target::Body(i) => self.can_hit(attack, i),
            };
            if fits {
                self.set_target(id, target);
                if let Target::Building(site) = target
                    && let Some(path) = self.path_to(id, attack, site, f32::INFINITY)
                {
                    self.follow(id, path);
                }
                return;
            }
        }
        self.choose_building(id, attack);
    }

    /// The nearest few by distance, then the one with the cheapest way there.
    fn choose_building(&mut self, id: usize, attack: &Attack) {
        let pos = self.bodies[id].pos;
        let to_hall = self.bodies[id].stats.walk_to_town_hall;
        let hits_walls = self.bodies[id]
            .stats
            .crew
            .as_ref()
            .is_some_and(|c| c.hits_walls);
        let breaker = attack.prefer == Prefer::Class(Class::Wall) && !to_hall && !hits_walls;
        if breaker && self.choose_wall(id, attack) {
            return;
        }
        let hall = Prefer::Class(Class::TownHall);
        let prefer = if to_hall { &hall } else { &attack.prefer };
        let wanted = |s: &Site| match prefer {
            Prefer::Any | Prefer::Class(Class::Wall) => true,
            p => self.matches(p, s),
        };
        let any = to_hall
            || self
                .sites
                .iter()
                .any(|s| self.targetable(s) && s.stats.class != Class::Wall && wanted(s));
        // The shortlist goes by straight distance to the solid part. If that's
        // equal, the one whose middle is closer wins. Buildings behind the first
        // few only win if the way there is a good deal shorter.
        let size = self.data.rules.targets;
        let extra = self.data.rules.extra_target;
        let keep = self.data.rules.targets_most;
        let mut near: Vec<(f32, f32, usize)> = Vec::with_capacity(keep + 1);
        for (i, s) in self.sites.iter().enumerate() {
            let hall = to_hall && s.stats.class == Class::TownHall;
            let wall = s.stats.class == Class::Wall;
            if !hall
                && ((wall && !(hits_walls && s.alive && self.is_joined(s.center)))
                    || !self.targetable(s)
                    || (any && !wanted(s))
                    || to_hall)
            {
                continue;
            }
            let new = (s.solid.dist(pos), dist(s.center, pos), i);
            let at = near.partition_point(|n| {
                n.0 < new.0 - SAME || ((n.0 - new.0).abs() <= SAME && n.1 <= new.1)
            });
            if at < keep {
                near.insert(at, new);
                near.truncate(keep);
            }
        }
        if near.is_empty() {
            return;
        }
        // One that's in range already wins.
        if let Some(&(.., site)) = near[..size.min(near.len())]
            .iter()
            .find(|n| self.reaches(id, attack, n.2))
        {
            self.bodies[id].chose = true;
            return self.set_target(id, Target::Building(site));
        }
        let mut best: Option<(f32, usize, Path)> = None;
        for (n, &(d, _, site)) in near.iter().enumerate() {
            let penalty = if n < size { 0.0 } else { extra };
            let limit = best.as_ref().map_or(f32::INFINITY, |b| b.0) - penalty;
            if d - attack.range > limit {
                break;
            }
            if let Some(path) = self.path_to(id, attack, site, limit) {
                let walls = path.walls.iter().map(|&w| {
                    let wall = &self.sites[usize::from(w)];
                    tuning::TARGET_WALL_TILES * wall.hp / wall.stats.hp
                });
                let cost = path.length + walls.sum::<f32>();
                if cost < limit - SAME {
                    best = Some((cost + penalty, site, path));
                }
            }
        }
        match best {
            Some((_, site, mut path)) => {
                let body = &self.bodies[id];
                let picked = (body.chose || body.stats.flying)
                    && self.pick_spot(id, attack, site, &mut path);
                self.set_target(id, Target::Building(site));
                self.follow(id, path);
                self.bodies[id].to_spot = picked;
            }
            None => self.set_target(id, Target::Building(near[0].2)),
        }
        self.bodies[id].chose = true;
    }

    /// Troops compare spots around a building from where they are now and go all
    /// the way to a near one, with a bit of chance. So groups spread around it.
    /// False if they just go until it's in range.
    fn pick_spot(&mut self, id: usize, attack: &Attack, site: usize, path: &mut Path) -> bool {
        let body = &self.bodies[id];
        let (stats, pos) = (&body.stats, body.pos);
        let straight = stats.underground || stats.walk_to_town_hall || stats.steady;
        if !path.walls.is_empty() || (straight && !stats.flying) {
            return false;
        }
        let solid = self.sites[site].solid;
        let (flying, steady) = (stats.flying, stats.steady);
        let chance = match (steady, flying) {
            (true, _) => 0.0,
            (_, true) => tuning::AIR_SPOT_CHANCE,
            _ => tuning::SPOT_CHANCE,
        };
        let mut best = (f32::INFINITY, pos);
        for n in 0..SPOTS {
            let (sin, cos) = (n as f32 / SPOTS as f32 * std::f32::consts::TAU).sin_cos();
            // From where it can just reach the edge of the solid part.
            let far = if flying && attack.range < tuning::ABOVE {
                tuning::ABOVE
            } else {
                solid.half / sin.abs().max(cos.abs()) + attack.range.max(0.3)
            } - 0.05;
            let spot = [solid.center[0] + cos * far, solid.center[1] + sin * far];
            let blocked = !flying && !self.map.is_free(spot);
            let penalty = if blocked {
                self.data.rules.blocked_spot
            } else {
                0.0
            };
            let cost = dist(pos, spot) + penalty + self.random() * chance;
            if cost < best.0 {
                best = (cost, spot);
            }
        }
        let spot = best.1;
        let from = path.points.get(1).copied().unwrap_or(pos);
        if flying {
            path.points = vec![spot];
        } else if self.map.clear_line(from, spot) {
            let last = path.points.len().min(1);
            path.points.splice(..last, [spot]);
        } else {
            let square = Square {
                center: spot,
                half: 0.0,
            };
            let goal = self.map.spot(spot);
            match self.path(id, goal, square, 0.3, f32::INFINITY) {
                Some(way) if way.walls.is_empty() => path.points = way.points,
                _ => return false,
            }
        }
        true
    }

    /// Wall Breakers want the nearest building that has a wall on the way, then
    /// any wall with at least two neighbors. False if there's neither.
    fn choose_wall(&mut self, id: usize, attack: &Attack) -> bool {
        let pos = self.bodies[id].pos;
        let radius = self.data.global("WALL_BREAKER_SMART_RADIUS", 2500.0) / 100.0;
        let most = self.data.global("WALL_BREAKER_SMART_CNT_LIMIT", 30.0) as usize;
        let same = |&&i: &&usize| {
            self.bodies[i].alive && self.bodies[i].stats.attack.prefer == attack.prefer
        };
        let is_wall = |s: &Site| s.stats.class == Class::Wall;
        if self.living.iter().filter(same).count() <= most {
            let near = self
                .sites
                .iter()
                .enumerate()
                .filter(|(_, s)| !is_wall(s) && self.targetable(s));
            let near = near
                .map(|(i, s)| (dist(s.center, pos), i))
                .filter(|n| n.0 <= radius);
            let mut near: Vec<(f32, usize)> = near.collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, site) in near {
                if let Some(path) = self.path_to(id, attack, site, f32::INFINITY)
                    && !path.walls.is_empty()
                {
                    self.set_target(id, Target::Building(site));
                    self.follow(id, path);
                    return true;
                }
            }
        }
        let near = self
            .sites
            .iter()
            .enumerate()
            .filter(|(_, s)| s.alive && is_wall(s) && self.is_joined(s.center));
        let Some((_, wall)) = near
            .map(|(i, s)| (dist(s.center, pos), i))
            .min_by(|a, b| a.0.total_cmp(&b.0))
        else {
            return false;
        };
        if let Some(path) = self.path_to(id, attack, wall, f32::INFINITY) {
            self.set_target(id, Target::Building(wall));
            self.follow(id, path);
        }
        true
    }

    /// Whether a wall has at least two neighbors.
    fn is_joined(&self, at: P) -> bool {
        let walls = self
            .sites
            .iter()
            .filter(|s| s.alive && s.stats.class == Class::Wall);
        walls.filter(|s| dist(s.center, at) < 1.5).count() > 2
    }

    fn follow(&mut self, id: usize, path: Path) {
        let wall = path.walls.first().map(|&w| usize::from(w));
        let body = &mut self.bodies[id];
        if wall != body.wall {
            body.swing.stop();
        }
        body.points = path.points;
        body.to_spot = false;
        body.wall = wall;
        if let Some(wall) = wall {
            self.pick_wall(wall);
        }
    }

    /// Whether a building is in range from here, measured to its solid part. Who
    /// has no range and flies goes over its middle.
    fn reaches(&self, id: usize, attack: &Attack, site: usize) -> bool {
        let (body, site) = (&self.bodies[id], &self.sites[site]);
        if body.stats.flying && attack.range < tuning::ABOVE {
            dist(site.center, body.pos) <= tuning::ABOVE
        } else {
            site.solid.dist(body.pos) <= attack.range + 0.05
        }
    }

    /// The first building or wall on a straight line.
    fn first_on_line(&self, from: P, to: P, skip: Option<usize>) -> Option<u16> {
        let length = dist(from, to).max(0.01);
        let way = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
        let hit = |s: &Site| {
            let steps = (length * 4.0) as i32;
            (0..=steps)
                .map(|n| n as f32 / 4.0)
                .find(|d| s.solid.dist([from[0] + way[0] * d, from[1] + way[1] * d]) < 0.2)
        };
        let on_line = self
            .sites
            .iter()
            .enumerate()
            .filter(|(i, s)| s.alive && !s.hidden && Some(*i) != skip);
        let hits = on_line.filter_map(|(i, s)| Some((hit(s)?, i)));
        hits.min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1 as u16)
    }

    fn path_to(&mut self, id: usize, attack: &Attack, site: usize, limit: f32) -> Option<Path> {
        let solid = self.sites[site].solid;
        self.path(id, Goal::Building(site as u16), solid, attack.range, limit)
    }

    fn path(
        &mut self,
        id: usize,
        goal: Goal,
        target: Square,
        range: f32,
        limit: f32,
    ) -> Option<Path> {
        let body = &self.bodies[id];
        let pos = body.pos;
        let edge = target.nearest(pos);
        let far = dist(pos, edge);
        let straight = Path {
            points: vec![if body.stats.flying {
                target.center
            } else {
                edge
            }],
            length: (far - range).max(0.0),
            walls: Vec::new(),
        };
        if body.stats.flying || body.stats.underground {
            return Some(straight);
        }
        if body.stats.walk_to_town_hall {
            // The Wall Wrecker goes straight through everything.
            let skip = match goal {
                Goal::Building(i) => Some(usize::from(i)),
                Goal::Spot(_) => None,
            };
            let first = self.first_on_line(pos, edge, skip);
            return Some(Path {
                walls: first.into_iter().collect(),
                ..straight
            });
        }
        // Stop short of the edge, that's where the building begins.
        let stop = (range.max(0.3) / far.max(0.01)).min(1.0);
        let end = [0, 1].map(|a| edge[a] + (pos[a] - edge[a]) * stop);
        if self.map.clear_line(pos, end) {
            return Some(straight);
        }
        let weight = match body.team {
            // They jump: `ENABLE_DEFENDING_ALLIANCE_TROOP_JUMP`.
            Team::Defend => tuning::JUMP_WEIGHT,
            Team::Attack => body.stats.wall_weight,
        };
        self.map
            .path(pos, goal, target, range, Walker::new(range, weight), limit)
    }

    /// Defending units go for the nearest attacker. Heroes stay near home.
    fn find_attacker(&mut self, id: usize, attack: &Attack) {
        if self.still_there(id, attack) || !self.scan_due(id) {
            return;
        }
        self.set_target(id, Target::None);
        let radius = if self.bodies[id].home.is_some() {
            tuning::GUARD_RADIUS
        } else {
            f32::INFINITY
        };
        if let Some(enemy) = self.nearest_body(id, attack, radius) {
            self.set_target(id, Target::Body(enemy));
        }
    }

    /// Healers stay with the closest group of ground troops until it's gone.
    fn find_patient(&mut self, id: usize, attack: &Attack) {
        let master = self.bodies[id].master.filter(|&m| self.bodies[m].alive);
        if let Some(m) = master {
            return self.set_target(id, Target::Body(m));
        }
        if matches!(self.bodies[id].target, Target::Body(i) if self.bodies[i].alive)
            || !self.scan_due(id)
        {
            return;
        }
        let me = &self.bodies[id];
        let fits = |i: usize| {
            let b = &self.bodies[i];
            let layer = if b.stats.flying {
                attack.air
            } else {
                attack.ground
            };
            i != id
                && b.team == me.team
                && b.alive
                && layer
                && b.stats.healable
                && b.stats.heal_weight != Some(0.0)
        };
        let mut near: Vec<(f32, usize)> = self
            .living
            .iter()
            .filter(|&&i| fits(i))
            .map(|&i| (dist(self.bodies[i].pos, me.pos), i))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let group = |i: usize| -> f32 {
            let at = self.bodies[i].pos;
            let close = near
                .iter()
                .filter(|n| dist(self.bodies[n.1].pos, at) <= attack.splash.max(0.1));
            close.map(|n| self.bodies[n.1].stats.housing).sum()
        };
        let best = near
            .iter()
            .find(|n| group(n.1) > tuning::HEAL_MIN_HOUSING)
            .map(|n| n.1);
        self.set_target(id, best.map_or(Target::None, Target::Body));
    }

    fn fight(&mut self, id: usize, attack: &Arc<Attack>) {
        let now = self.now;
        if let Some(w) = self.bodies[id].wall
            && (!self.sites[w].alive || self.map.can_jump(self.sites[w].center))
        {
            self.pass_wall(id, attack);
        }
        // They finish their hit first.
        if !self.bodies[id].swing.winding
            && std::mem::take(&mut self.bodies[id].opened)
            && self.bodies[id].wall.is_some()
            && let Target::Building(site) = self.bodies[id].target
            && let Some(path) = self.path_to(id, attack, site, f32::INFINITY)
        {
            self.follow(id, path);
        }
        let body = &self.bodies[id];
        let pos = body.pos;
        let square = match body.target {
            Target::None => {
                self.bodies[id].swing.step(attack, TICK_MS, false);
                return;
            }
            Target::Building(i) => self.sites[i].solid,
            Target::Body(i) => Square {
                center: self.bodies[i].pos,
                half: 0.0,
            },
        };
        // Troops chasing someone who moves need a new way now and then.
        if let Target::Body(_) = body.target
            && (dist(square.center, body.aimed_at) > 1.5 || body.points.is_empty())
        {
            let goal = self.map.spot(square.center);
            if let Some(path) = self.path(id, goal, square, attack.range, f32::INFINITY) {
                self.follow(id, path);
            }
            self.bodies[id].aimed_at = square.center;
        }
        let body = &self.bodies[id];
        let mut victim = body.target;
        let mut near = match body.target {
            // Flying troops go all the way to the spot they picked.
            Target::Building(i) => {
                self.reaches(id, attack, i) && (body.points.is_empty() || !body.to_spot)
            }
            _ => square.dist(pos) <= attack.range + 0.05,
        };
        if !near && let Some(w) = body.wall {
            near = self.sites[w].solid.dist(pos) <= attack.range.max(0.5);
            victim = Target::Building(w);
        }
        if body.stats.walk_to_town_hall && square.dist(pos) <= attack.range.min(0.6) {
            // Siege machines break apart at the Town Hall or its remains.
            return self.kill(id, true);
        }
        let mut can_hit = near;
        if near {
            self.bodies[id].useful_at = now;
        }
        let body = &self.bodies[id];
        if body.stats.shoots_moving {
            // Hits whatever is below on its way.
            let below = self
                .sites
                .iter()
                .enumerate()
                .filter(|(_, s)| self.targetable(s));
            let below = below
                .map(|(i, s)| (s.solid.dist(pos), i))
                .filter(|b| b.0 <= attack.range);
            let below = below.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            can_hit = below.is_some();
            victim = below.map_or(Target::None, |b| Target::Building(b.1));
        }
        if !near {
            self.advance(id, square);
        }
        let surfaced = {
            let body = &mut self.bodies[id];
            let was_below = body.below;
            body.below = body.stats.underground && !near;
            was_below && !body.below
        };
        if surfaced {
            self.start_abilities(id, Trigger::Surface);
        }
        let body = &mut self.bodies[id];
        let slowed = 1.0 - body.effects.slow;
        let haste = (1.0 + body.mods.haste + body.effects.haste).max(0.0);
        let dt = (TICK_MS as f32 * slowed * haste) as i32;
        let aimed = body.swing.aimed;
        let fires = body.swing.step(attack, dt, can_hit);
        if can_hit {
            body.swing.aimed += dt;
        }
        if !fires {
            return;
        }
        let rage = if body.effects.boost_until > now {
            body.effects.rage
        } else {
            0.0
        };
        let boost = 1.0 + rage.max(body.mods.damage);
        let stage = attack
            .stage_ms
            .iter()
            .filter(|&&at| at > 0 && aimed >= at)
            .count();
        let mut damage = attack.damage[stage] * boost + body.mods.flat;
        if damage < 0.0 {
            damage *= self.heal_stack(id);
        }
        let team = self.bodies[id].team;
        self.shoot(attack, damage, team, Some(id), pos, victim);
        self.after_hit(id, attack);
    }

    fn after_hit(&mut self, id: usize, attack: &Attack) {
        let leech = self.bodies[id].mods.leech;
        if leech > 0.0 {
            self.heal(id, leech);
        }
        let body = &mut self.bodies[id];
        for a in body.abilities.iter_mut().filter(|a| a.active && a.hits > 0) {
            a.hits -= 1;
            if a.hits == 0 {
                a.until = self.now;
            }
        }
        if attack.charges.is_some() && body.alive {
            body.charges = body.charges.saturating_sub(1);
            if body.charges == 0 {
                self.kill(id, false);
            }
        }
    }

    /// Several healers on one unit heal less.
    fn heal_stack(&self, id: usize) -> f32 {
        let target = self.bodies[id].target;
        let same = |i: &&usize| {
            let b = &self.bodies[**i];
            **i < id && b.alive && b.target == target && b.stats.attack.damage[0] < 0.0
        };
        let before = self.living.iter().filter(same).count();
        let steps = &self.data.rules.heal_stack;
        steps.get(before).or(steps.last()).copied().unwrap_or(1.0)
    }

    /// The wall is gone: go on to the same target.
    fn pass_wall(&mut self, id: usize, attack: &Attack) {
        self.bodies[id].wall = None;
        self.bodies[id].swing.stop();
        if let Target::Building(site) = self.bodies[id].target
            && let Some(path) = self.path_to(id, attack, site, f32::INFINITY)
        {
            self.follow(id, path);
        }
    }

    fn advance(&mut self, id: usize, square: Square) {
        let now = self.now;
        let body = &mut self.bodies[id];
        let e = &body.effects;
        let boost = if e.boost_until > now { e.speed } else { 0.0 };
        let mut speed = (body.stats.speed + boost.max(body.mods.speed)) * (1.0 - e.slow);
        if let Some(dash) = body.mods.dash {
            speed = dash;
        }
        if body.stats.speed == 0.0 || body.mods.rooted {
            speed = 0.0;
        }
        let mut left = speed * TICK_MS as f32 / 1000.0;
        while left > 0.0 {
            let to = match body.points.last() {
                Some(&p) => p,
                None => square.nearest(body.pos),
            };
            let d = dist(body.pos, to);
            if d > left {
                body.pos = [0, 1].map(|a| body.pos[a] + (to[a] - body.pos[a]) * left / d);
                return;
            }
            body.pos = to;
            left -= d;
            if body.points.pop().is_none() {
                return;
            }
        }
    }
}
