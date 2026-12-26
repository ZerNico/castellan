//! The battle itself: setup, the public interface and one time step.

mod bodies;
mod builder;
mod combat;
mod defense;
mod magic;

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::Serialize;

use crate::map::{Map, P, Square, dist};
use crate::stats::{Ability, Attack, Building, Class, Kind, Spell, Trap, Trigger, Unit};
use crate::tuning::{self, TICK_MS};
use crate::{
    Action, Army, BUILDER, Base, Error, GameData, Loot, Outcome, Placed, Plan, Replay, Squad,
};

pub(crate) use builder::Crew;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Team {
    Attack,
    Defend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Target {
    #[default]
    None,
    Building(usize),
    Body(usize),
}

/// Things that wear off. Times are when they end.
#[derive(Clone, Debug, Default)]
struct Effects {
    freeze: i32,
    slow_until: i32,
    slow: f32,
    boost_until: i32,
    rage: f32,
    speed: f32,
    haste_until: i32,
    haste: f32,
    hidden: i32,
    shield_until: i32,
    shield: f32,
    undying: i32,
    poison_until: i32,
    poison: f32,
    poison_pulses: f32,
}

/// The rhythm of an attack: wind up, hit, cool down.
#[derive(Clone, Debug, Default)]
struct Swing {
    cooling: bool,
    cool: i32,
    wind: i32,
    winding: bool,
    /// Already hit this target, so there's no head start.
    settled: bool,
    burst_left: i32,
    burst_wait: i32,
    /// Time on the same target, for attacks that heat up.
    aimed: i32,
}

impl Swing {
    /// How many times it fires in this step.
    fn step(&mut self, attack: &Attack, dt: i32, can_hit: bool) -> bool {
        if self.burst_left > 0 && can_hit {
            self.cool -= dt;
            self.burst_wait -= dt;
            if self.burst_wait > 0 {
                return false;
            }
            self.burst_left -= 1;
            self.burst_wait += attack.burst_ms;
            return true;
        }
        self.burst_left = 0;
        if self.cooling {
            self.cool -= dt;
            if self.cool > 0 {
                return false;
            }
            self.cooling = false;
            if can_hit && self.settled {
                // The rest of this step already counts, so the rate is exact.
                self.winding = true;
                self.wind = attack.windup + self.cool;
                self.cool = 0;
                return self.release(attack);
            }
            self.cool = 0;
        }
        if !can_hit {
            self.winding = false;
            self.settled = false;
            self.aimed = 0;
            return false;
        }
        if !self.winding {
            self.winding = true;
            let head = if self.settled { 0 } else { attack.head_start };
            self.wind = attack.windup - head;
        }
        self.wind -= dt;
        self.release(attack)
    }

    fn release(&mut self, attack: &Attack) -> bool {
        if self.wind > 0 {
            return false;
        }
        self.winding = false;
        self.cooling = true;
        self.settled = true;
        self.cool = attack.period - attack.windup + self.wind.max(-TICK_MS);
        self.burst_left = attack.burst - 1;
        self.burst_wait = attack.burst_ms;
        true
    }

    fn stop(&mut self) {
        self.winding = false;
        self.settled = false;
        self.aimed = 0;
        self.burst_left = 0;
    }
}

#[derive(Clone, Debug)]
struct AbilityState {
    ability: Ability,
    uses: u32,
    starts: i32,
    active: bool,
    until: i32,
    hits: u32,
    to_spawn: u32,
    next_spawn: i32,
    hurt: f32,
    /// Builder Base: from when on it can be used again.
    ready_at: i32,
}

impl AbilityState {
    fn new(ability: &Ability) -> Self {
        Self {
            ability: ability.clone(),
            uses: ability.uses,
            starts: 0,
            active: false,
            until: 0,
            hits: 0,
            to_spawn: 0,
            next_spawn: 0,
            hurt: 0.0,
            ready_at: 0,
        }
    }
}

/// What a unit's active abilities add up to.
#[derive(Clone, Debug, Default)]
struct Mods {
    speed: f32,
    damage: f32,
    haste: f32,
    flat: f32,
    shield: f32,
    regen: f32,
    leech: f32,
    invisible: bool,
    untouchable: bool,
    idle: bool,
    /// Moves this fast, whatever it's else.
    dash: Option<f32>,
    rooted: bool,
    attack: Option<Arc<Attack>>,
}

struct Body {
    stats: Arc<Unit>,
    team: Team,
    pos: P,
    hp: f32,
    max_hp: f32,
    alive: bool,
    idle_until: i32,
    target: Target,
    points: Vec<P>,
    /// What blocks the way: a wall, or any building for the Wall Wrecker.
    wall: Option<usize>,
    /// Whether it had a building as its target before.
    chose: bool,
    /// Goes on to the end of its way, even if its target is in range before.
    to_spot: bool,
    /// A wall fell somewhere else, so there may be a better way now.
    opened: bool,
    /// When it last hit or was in position. Too long ago means a new target.
    useful_at: i32,
    /// Where the target was when the path was made.
    aimed_at: P,
    scan_at: i32,
    swing: Swing,
    charges: u32,
    effects: Effects,
    abilities: Vec<AbilityState>,
    mods: Mods,
    master: Option<usize>,
    below: bool,
    push: P,
    push_until: i32,
    dies_at: i32,
    cargo: Vec<(Arc<Unit>, u32)>,
    bunker: Vec<(Arc<Unit>, u32, i32, i32)>,
    summon_at: i32,
    summon_ready: i32,
    summoned: Vec<usize>,
    evolves_at: i32,
    home: Option<P>,
    deployed: bool,
    /// Builder Base: the card it belongs to, and since when its ability charges.
    crew: Option<usize>,
    charging: i32,
}

struct Site {
    stats: Arc<Building>,
    corner: P,
    /// Of equally near ones lightning takes the lowest.
    order: f32,
    center: P,
    /// The part troops can't walk through.
    solid: Square,
    hp: f32,
    alive: bool,
    hidden: bool,
    awake: bool,
    attack: Option<Arc<Attack>>,
    targets: Vec<usize>,
    swing: Swing,
    effects: Effects,
    facing: P,
    loot: Loot,
    /// Walls: when a troop last picked it, and what it costs a path.
    picked_at: i32,
    noise: f32,
    quakes: u32,
    quakes_seen: u32,
    spell_ready: i32,
    spell_mode: usize,
    wakes_at: i32,
}

impl Site {
    /// The tiles it takes, not only the solid middle.
    fn footprint(&self) -> Square {
        Square {
            center: self.center,
            half: self.stats.size / 2.0,
        }
    }
}

struct TrapSite {
    stats: Arc<Trap>,
    center: P,
    air: bool,
    facing: P,
    spent: bool,
}

/// Something in flight or a fuse.
struct Shot {
    due: i32,
    from: P,
    point: P,
    target: Target,
    team: Team,
    attack: Arc<Attack>,
    damage: f32,
    shooter: Option<usize>,
    /// Jumped here from another target, so it doesn't start a chain itself.
    jumped: bool,
}

struct Cast {
    spell: Arc<Spell>,
    team: Team,
    pos: P,
    from: P,
    next: i32,
    left: u32,
    owner: Option<usize>,
    follows: bool,
    until: i32,
    jump_on: bool,
    room: f32,
    to_spawn: Vec<(Arc<Unit>, u32, i32, i32)>,
}

struct Sprung {
    due: i32,
    trap: usize,
    victim: Option<usize>,
}

struct HeroSlot {
    unit: Arc<Unit>,
    pet: Option<Arc<Unit>>,
    /// Its body, once deployed.
    body: Option<usize>,
}

struct Stock {
    unit: Arc<Unit>,
    left: u32,
}

/// One attack. Same input and seed, same battle.
pub struct Battle<'a> {
    data: &'a GameData,
    now: i32,
    length: i32,
    /// When the first unit or spell came. The time only counts from then on.
    began: Option<i32>,
    rng: u64,
    map: Map,
    sites: Vec<Site>,
    traps: Vec<TrapSite>,
    /// Walls that troops chose lately.
    picked: Vec<usize>,
    bodies: Vec<Body>,
    living: Vec<usize>,
    shots: Vec<Shot>,
    casts: Vec<Cast>,
    sprung: Vec<Sprung>,
    troops: Vec<Stock>,
    recalled: Vec<Body>,
    spells: Vec<(Arc<Spell>, u32)>,
    heroes: Vec<HeroSlot>,
    siege: Vec<Stock>,
    crews: Vec<Crew>,
    ride: Vec<(Arc<Unit>, u32)>,
    guards: Vec<Arc<Unit>>,
    guards_next: i32,
    housing_used: f32,
    count: u32,
    destroyed: u32,
    town_hall_down: bool,
    taken: Loot,
    warnings: BTreeSet<String>,
    replay: Option<Replay>,
}

/// A look at the battle for scripts.
#[derive(Clone, Debug, Serialize)]
pub struct State {
    pub time: i32,
    pub percent: u32,
    pub stars: u32,
    pub loot: Loot,
    pub buildings: Vec<BuildingState>,
    pub units: Vec<UnitState>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BuildingState {
    /// Place in the base's list. Traps aren't in here, hidden Teslas neither.
    pub id: usize,
    #[serde(rename = "type")]
    pub name: String,
    pub level: u32,
    pub health: f32,
    /// Its middle, and how many tiles it's wide.
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnitState {
    pub id: usize,
    pub name: String,
    pub defends: bool,
    pub x: f32,
    pub y: f32,
    pub health: f32,
    /// The building it goes for or attacks, and the wall it breaks on the way.
    pub target: Option<usize>,
    pub wall: Option<usize>,
    /// The card of the Builder Base it was placed from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<usize>,
}

impl<'a> Battle<'a> {
    pub fn new(data: &'a GameData, base: &Base, army: &Army, seed: u64) -> Result<Self, Error> {
        let town_hall = base
            .buildings
            .iter()
            .find(|b| {
                ["Town Hall", "BB Builder Hall", "BB OTTOs Outpost"].contains(&b.name.as_str())
            })
            .and_then(|b| b.level);
        let builder = base.buildings.iter().any(|b| b.name.starts_with(BUILDER));
        let length = if builder {
            data.global("ATTACK_LENGTH_VILLAGE2_SEC", 120.0)
        } else {
            data.global("ATTACK_LENGTH_SEC", 180.0)
        };
        let mut battle = Self {
            data,
            now: 0,
            length: length as i32 * 1000,
            began: None,
            rng: seed ^ 0x9e37_79b9_7f4a_7c15,
            map: Map::new(),
            sites: Vec::new(),
            traps: Vec::new(),
            picked: Vec::new(),
            bodies: Vec::new(),
            living: Vec::new(),
            shots: Vec::new(),
            casts: Vec::new(),
            sprung: Vec::new(),
            troops: Vec::new(),
            recalled: Vec::new(),
            spells: Vec::new(),
            heroes: Vec::new(),
            siege: Vec::new(),
            crews: Vec::new(),
            ride: Vec::new(),
            guards: Vec::new(),
            guards_next: 0,
            housing_used: 0.0,
            count: 0,
            destroyed: 0,
            town_hall_down: false,
            taken: Loot::default(),
            warnings: BTreeSet::new(),
            replay: None,
        };
        for placed in &base.buildings {
            battle.place(placed, town_hall)?;
        }
        battle.share_loot(base, town_hall.zip(army.town_hall));
        for squad in &base.castle {
            let unit = battle.unit("characters", &squad.name, squad.level)?;
            battle.guards.extend((0..squad.count).map(|_| unit.clone()));
        }
        for guard in &base.heroes {
            let unit = battle.unit("heroes", &guard.name, guard.level)?;
            let id = battle.spawn(&unit, Team::Defend, [guard.x, guard.y]);
            battle.bodies[id].home = Some([guard.x, guard.y]);
        }
        battle.post_guards();
        battle.supply(army)?;
        Ok(battle)
    }

    fn supply(&mut self, army: &Army) -> Result<(), Error> {
        for squad in &army.troops {
            let unit = self.unit("characters", &squad.name, squad.level)?;
            if unit.kind == Kind::Siege {
                return Err(Error(format!(
                    "{} belongs in siege, not troops",
                    squad.name
                )));
            }
            self.troops.push(Stock {
                unit,
                left: squad.count,
            });
        }
        for squad in &army.siege {
            let unit = self.unit("characters", &squad.name, squad.level)?;
            self.siege.push(Stock {
                unit,
                left: squad.count,
            });
        }
        for squad in &army.castle {
            let unit = self.unit("characters", &squad.name, squad.level)?;
            self.ride.push((unit, squad.count));
        }
        for squad in &army.spells {
            let spell = self.data.spell(&squad.name, squad.level)?;
            self.warnings.extend(spell.warnings.iter().cloned());
            self.spells.push((spell, squad.count));
        }
        for hero in &army.heroes {
            let items: Vec<(String, u32)> = match &hero.items {
                Some(items) => items.iter().map(|i| (i.name.clone(), i.level)).collect(),
                None => {
                    let items = self.data.default_items(&hero.name).into_iter();
                    items.map(|item| (item.to_string(), 1)).collect()
                }
            };
            let unit = Arc::new(
                self.data
                    .hero(&hero.name, hero.level, &items, army.town_hall)?,
            );
            self.warnings.extend(unit.warnings.iter().cloned());
            let pet = match &hero.pet {
                None => None,
                Some(pet) => {
                    self.warnings
                        .insert(format!("{}: pets are approximated", pet.name));
                    Some(self.unit("pets", &pet.name, pet.level)?)
                }
            };
            self.heroes.push(HeroSlot {
                unit,
                pet,
                body: None,
            });
        }
        Ok(())
    }

    fn unit(&mut self, table: &'static str, name: &str, level: u32) -> Result<Arc<Unit>, Error> {
        let unit = self.data.unit(table, name, level)?;
        self.warnings.extend(unit.warnings.iter().cloned());
        Ok(unit)
    }

    fn place(&mut self, placed: &Placed, town_hall: Option<u32>) -> Result<(), Error> {
        let name = placed.name.as_str();
        let is_trap = self.data.has("traps", name);
        let table = if is_trap { "traps" } else { "buildings" };
        let level = match placed.level {
            Some(level) => level,
            None => {
                let level = self
                    .data
                    .best_level(table, name, town_hall.unwrap_or(u32::MAX));
                self.warnings
                    .insert(format!("{name}: unknown level, counted as {level}"));
                level
            }
        };
        let corner = [placed.x as f32, placed.y as f32];
        let fits = |size: f32| {
            let ok = corner.iter().all(|v| *v >= 0.0 && v + size <= tuning::MAP);
            if ok {
                Ok(())
            } else {
                Err(Error(format!("{name} at {corner:?} is off the map")))
            }
        };
        if is_trap {
            let stats = self.data.trap(name, level)?;
            fits(stats.size)?;
            self.warnings.extend(stats.warnings.iter().cloned());
            let center = corner.map(|v| v + stats.size / 2.0);
            let angle = placed.facing.to_radians();
            self.traps.push(TrapSite {
                stats,
                center,
                air: placed.alt,
                facing: [angle.cos(), angle.sin()],
                spent: false,
            });
            return Ok(());
        }
        let stats = self.data.building(name, level)?;
        fits(stats.size)?;
        self.warnings.extend(stats.warnings.iter().cloned());
        let center = corner.map(|v| v + stats.size / 2.0);
        let id = self.sites.len();
        let solid = Square {
            center,
            half: stats.solid / 2.0,
        };
        let is_wall = stats.class == Class::Wall;
        if !stats.hidden {
            self.map.block(solid, is_wall.then_some(id as u16));
        }
        let spell_mode = match &placed.mode {
            None => 0,
            Some(mode) => {
                let at = stats.spell_mode.iter().position(|m| m.0 == *mode);
                at.ok_or_else(|| Error(format!("{name} level {level} has no mode {mode}")))?
            }
        };
        self.count += u32::from(!is_wall);
        let noise = self.random() * tuning::WALL_NOISE;
        let chance = self.random();
        let order = placed.order.unwrap_or(chance);
        let angle = placed.facing.to_radians();
        self.sites.push(Site {
            corner,
            order,
            center,
            solid,
            hp: stats.hp,
            alive: true,
            hidden: stats.hidden,
            awake: stats.wake_housing == 0.0 && !stats.wake_damaged && stats.wake_ms == 0,
            attack: if placed.empty {
                None
            } else if placed.alt && stats.alt.is_some() {
                stats.alt.clone()
            } else {
                stats.attack.clone()
            },
            targets: Vec::new(),
            swing: Swing::default(),
            effects: Effects::default(),
            facing: [angle.cos(), angle.sin()],
            loot: placed.loot.unwrap_or_default(),
            picked_at: -1_000_000,
            noise,
            quakes: 0,
            quakes_seen: 0,
            spell_ready: 0,
            spell_mode,
            wakes_at: stats.wake_ms,
            stats,
        });
        if is_wall {
            self.price_wall(id);
        }
        Ok(())
    }

    /// Splits the total loot between buildings that hold some: collectors are
    /// full, storages and the Town Hall have the rest. `halls` are the Town Hall
    /// levels of both sides, they change what collectors pay. Buildings whose
    /// loot is known keep that, the others share what's left.
    fn share_loot(&mut self, base: &Base, halls: Option<(u32, u32)>) {
        if base.loot == Loot::default() {
            return;
        }
        self.warnings
            .insert("how the loot is split between buildings is a guess".into());
        // Traps aren't sites, and hold nothing.
        let places = base.buildings.iter();
        let places = places.filter(|b| !self.data.has("traps", &b.name));
        let known: Vec<bool> = places.map(|b| b.loot.is_some()).collect();
        let factor = halls.map_or(1.0, |(d, a)| self.data.loot_factor(d, a));
        type Slot = fn(&mut Loot) -> &mut f32;
        let kinds: [(&str, f32, f32, Slot); 3] = [
            ("Gold", base.loot.gold, 0.5, |l| &mut l.gold),
            ("Elixir", base.loot.elixir, 0.5, |l| &mut l.elixir),
            ("DarkElixir", base.loot.dark, 0.75, |l| &mut l.dark),
        ];
        for (kind, total, share, slot) in kinds {
            let mut total = total;
            for (site, _) in self.sites.iter_mut().zip(&known).filter(|(_, k)| **k) {
                total -= *slot(&mut site.loot);
            }
            let stores = |b: &Building| match kind {
                "Gold" => b.gold > 0.0,
                "Elixir" => b.elixir > 0.0,
                _ => b.dark > 0.0,
            };
            let collected = |b: &Building| match &b.collects {
                Some((r, max)) if r == kind => max * tuning::COLLECTOR_FILL * share * factor,
                _ => 0.0,
            };
            let (mut storages, mut has_hall, mut from_collectors) = (0.0, false, 0.0);
            for (site, _) in self.sites.iter().zip(&known).filter(|(_, k)| !**k) {
                from_collectors += collected(&site.stats);
                if stores(&site.stats) {
                    match site.stats.class {
                        Class::TownHall => has_hall = true,
                        _ => storages += 1.0,
                    }
                }
            }
            let scale = if storages == 0.0 && !has_hall || from_collectors > total {
                total.max(0.0) / from_collectors.max(1.0)
            } else {
                1.0
            };
            let rest = (total - from_collectors * scale).max(0.0);
            let hall_part = match (has_hall, storages) {
                (false, _) => 0.0,
                (true, 0.0) => 1.0,
                (true, _) if kind == "DarkElixir" => tuning::TOWN_HALL_DARK_SHARE,
                (true, n) => 1.0 / (n + 1.0),
            };
            for (site, _) in self.sites.iter_mut().zip(&known).filter(|(_, k)| !**k) {
                let part = if !stores(&site.stats) {
                    0.0
                } else if site.stats.class == Class::TownHall {
                    hall_part
                } else {
                    (1.0 - hall_part) / storages
                };
                *slot(&mut site.loot) += rest * part + collected(&site.stats) * scale;
            }
        }
    }

    /// Plays a plan to the end. Actions that can't be done are skipped and
    /// listed in the warnings.
    pub fn run(
        data: &GameData,
        base: &Base,
        army: &Army,
        plan: &Plan,
        seed: u64,
    ) -> Result<Outcome, Error> {
        let mut battle = Battle::new(data, base, army, seed)?;
        battle.play(plan);
        Ok(battle.outcome())
    }

    /// Like [`Battle::run`], with a recording for the viewer.
    pub fn record(
        data: &GameData,
        base: &Base,
        army: &Army,
        plan: &Plan,
        seed: u64,
    ) -> Result<(Outcome, Replay), Error> {
        let mut battle = Battle::filmed(data, base, army, seed)?;
        battle.play(plan);
        Ok(battle.finish())
    }

    /// Like [`Battle::new`], with a recording.
    pub fn filmed(data: &'a GameData, base: &Base, army: &Army, seed: u64) -> Result<Self, Error> {
        let mut battle = Battle::new(data, base, army, seed)?;
        battle.replay = Some(battle.start_replay(base));
        Ok(battle)
    }

    /// Lets everyone fight on until the end.
    pub fn finish(mut self) -> (Outcome, Replay) {
        self.play(&Plan::default());
        self.give_up()
    }

    /// Ends the battle now.
    pub fn give_up(mut self) -> (Outcome, Replay) {
        let outcome = self.outcome();
        let mut replay = self.replay.take().unwrap_or_default();
        replay.finish(&outcome);
        (outcome, replay)
    }

    fn play(&mut self, plan: &Plan) {
        let mut actions: Vec<_> = plan.0.iter().collect();
        actions.sort_by_key(|a| a.at);
        let mut next = 0;
        while !self.over() {
            while let Some(timed) = actions.get(next).filter(|a| a.at <= self.now) {
                if let Err(e) = self.act(&timed.action) {
                    self.warnings
                        .insert(format!("skipped at {} ms: {e}", timed.at));
                }
                next += 1;
            }
            if next == actions.len() && !self.is_busy() {
                break;
            }
            self.step();
        }
    }

    /// Time is up, everything is destroyed, or the attacker has nothing left.
    pub fn over(&self) -> bool {
        // Nobody waits forever to begin.
        let late = self.began.is_none() && self.now >= self.length;
        if late || self.time_left() == 0 || (self.count > 0 && self.percent() == 100) {
            return true;
        }
        let stock = self.troops.iter().chain(&self.siege).any(|s| s.left > 0)
            || self.heroes.iter().any(|h| h.body.is_none())
            || self.spells.iter().any(|s| {
                s.1 > 0 && (s.0.damage > 0.0 || s.0.share_buildings > 0.0 || !s.0.spawns.is_empty())
            })
            || !self.ride.is_empty()
            || !self.recalled.is_empty()
            || self.crews.iter().any(|crew| !crew.waiting.is_empty());
        !self.is_busy() && !stock
    }

    /// Whether anything goes on without another deploy.
    pub(crate) fn is_busy(&self) -> bool {
        let pending = !self.shots.is_empty() || !self.sprung.is_empty() || self.casting();
        self.fighting() || pending
    }

    pub(crate) fn warn(&mut self, what: String) {
        self.warnings.insert(what);
    }

    /// Whether something the attacker cast still works. A defender's aura never ends.
    fn casting(&self) -> bool {
        self.casts.iter().any(|cast| cast.team == Team::Attack)
    }

    /// Healers alone can't win anything, the game ends the battle then.
    fn fighting(&self) -> bool {
        self.living.iter().any(|&i| {
            let b = &self.bodies[i];
            let heals = b.stats.attack.damage[0] < 0.0 && b.evolves_at == i32::MAX;
            b.team == Team::Attack && (!heals || b.stats.kind != Kind::Troop)
        })
    }

    /// Deploys, casts or uses an ability right now.
    pub fn act(&mut self, action: &Action) -> Result<(), Error> {
        let none = |what: &str| Error(format!("no {what} left"));
        match action {
            Action::Deploy { unit, x, y, count } => {
                let at = [*x, *y];
                self.can_deploy(at)?;
                for _ in 0..*count {
                    // One alone lands right where it's put.
                    let spot = if *count == 1 { at } else { self.jitter(at) };
                    self.deploy(unit, spot).ok_or_else(|| none(unit))?;
                }
            }
            Action::Spell { spell, x, y } => {
                let stock = self
                    .spells
                    .iter_mut()
                    .find(|s| s.0.name == *spell && s.1 > 0);
                let stock = stock.ok_or_else(|| none(spell))?;
                stock.1 -= 1;
                let spell = stock.0.clone();
                let weight = self.data.global("SPELL_HOUSING_COST_MULTIPLIER", 500.0) / 100.0;
                self.housing_used += spell.housing * weight;
                self.cast(spell, Team::Attack, [*x, *y], None);
            }
            Action::Ability { unit } => {
                let hero = self.heroes.iter().position(|h| h.unit.name == *unit);
                let id = match hero {
                    Some(h) => self.heroes[h].body,
                    None => self.living.iter().copied().find(|&i| {
                        let b = &self.bodies[i];
                        b.team == Team::Attack
                            && b.stats.kind == Kind::Siege
                            && b.stats.name == *unit
                    }),
                };
                let id = id.filter(|&i| self.bodies[i].alive);
                let id = id.ok_or_else(|| Error(format!("{unit} isn't in the battle")))?;
                if !self.start_abilities(id, Trigger::Player) {
                    return Err(Error(format!("{unit} has no ability left")));
                }
            }
        }
        self.began.get_or_insert(self.now);
        Ok(())
    }

    /// Troops can't be dropped on or next to standing buildings.
    pub fn can_deploy(&self, at: P) -> Result<(), Error> {
        let inside = at
            .iter()
            .all(|v| (-tuning::BORDER..tuning::MAP + tuning::BORDER).contains(v));
        let blocked = self.sites.iter().any(|s| {
            let zone = Square {
                center: s.center,
                half: s.stats.size / 2.0 + 1.0,
            };
            s.alive && !s.hidden && zone.dist(at) == 0.0
        });
        if inside && !blocked {
            Ok(())
        } else {
            Err(Error(format!("can't deploy at {at:?}")))
        }
    }

    fn deploy(&mut self, name: &str, at: P) -> Option<()> {
        if let Some(i) = self.recalled.iter().position(|b| b.stats.name == name) {
            let mut body = self.recalled.remove(i);
            body.pos = at;
            body.alive = true;
            body.target = Target::None;
            body.idle_until = self.now + tuning::DEPLOY_IDLE_MS;
            body.useful_at = self.now;
            let (id, aura) = (self.bodies.len(), body.stats.aura.clone());
            self.living.push(id);
            self.bodies.push(body);
            if let Some(aura) = aura {
                self.cast_aura(aura, id, i32::MAX);
            }
            return Some(());
        }
        if let Some(stock) = self
            .troops
            .iter_mut()
            .find(|s| s.unit.name == name && s.left > 0)
        {
            stock.left -= 1;
            let unit = stock.unit.clone();
            self.housing_used += unit.housing;
            let id = self.spawn(&unit, Team::Attack, at);
            self.bodies[id].deployed = true;
            return Some(());
        }
        if let Some(h) = self
            .heroes
            .iter()
            .position(|h| h.unit.name == name && h.body.is_none())
        {
            let (unit, pet) = (self.heroes[h].unit.clone(), self.heroes[h].pet.clone());
            let id = self.spawn(&unit, Team::Attack, at);
            self.heroes[h].body = Some(id);
            self.housing_used += unit.housing;
            if let Some(pet) = pet {
                let spot = self.jitter(at);
                let pet = self.spawn(&pet, Team::Attack, spot);
                self.bodies[pet].master = Some(id);
            }
            return Some(());
        }
        if let Some(stock) = self
            .siege
            .iter_mut()
            .find(|s| s.unit.name == name && s.left > 0)
        {
            stock.left -= 1;
            let unit = stock.unit.clone();
            self.housing_used += unit.housing;
            let id = self.spawn(&unit, Team::Attack, at);
            self.bodies[id].cargo = std::mem::take(&mut self.ride);
            self.bodies[id].deployed = true;
            return Some(());
        }
        if name == "Clan Castle" && !self.ride.is_empty() {
            for (unit, count) in std::mem::take(&mut self.ride) {
                for _ in 0..count {
                    let spot = self.jitter(at);
                    self.spawn(&unit, Team::Attack, spot);
                }
            }
            return Some(());
        }
        None
    }

    /// Tells the map what getting through a wall costs right now.
    fn price_wall(&mut self, id: usize) {
        let wall = &self.sites[id];
        let time = self.data.rules.picked_wall_ms;
        let picked = self.now < wall.picked_at + time;
        let health = if picked {
            tuning::WALL_HEALTH_PICKED
        } else {
            tuning::WALL_HEALTH
        };
        // Quarters are close enough, and spare the paths some updates.
        let left = (wall.hp / wall.stats.hp * 4.0).ceil() / 4.0;
        self.map.set_wall(
            id,
            wall.solid,
            tuning::WALL_BASE + wall.noise + health * left,
        );
    }

    fn pick_wall(&mut self, id: usize) {
        if self.sites[id].stats.class == Class::Wall {
            let new = !self.picked.contains(&id);
            self.sites[id].picked_at = self.now;
            if new {
                self.picked.push(id);
                self.price_wall(id);
            }
        }
    }

    fn step_picked(&mut self) {
        let time = self.data.rules.picked_wall_ms;
        let (now, sites) = (self.now, &self.sites);
        let old: Vec<usize> = self
            .picked
            .iter()
            .copied()
            .filter(|&i| now >= sites[i].picked_at + time)
            .collect();
        for id in old {
            self.picked.retain(|&i| i != id);
            if self.sites[id].alive {
                self.price_wall(id);
            }
        }
    }

    /// Advances the battle by [`tuning::TICK_MS`].
    pub fn step(&mut self) {
        self.now += TICK_MS;
        self.step_casts();
        self.step_traps();
        self.step_castle();
        self.step_sites();
        self.step_picked();
        for n in 0..self.living.len() {
            let id = self.living[n];
            if self.bodies[id].alive {
                self.step_body(id);
            }
        }
        self.step_shots();
        let bodies = &self.bodies;
        self.living.retain(|&i| bodies[i].alive);
        if self.replay.is_some() {
            self.film();
        }
    }

    pub fn time(&self) -> i32 {
        self.now
    }

    /// Until the battle ends, in ms.
    pub fn time_left(&self) -> i32 {
        let fought = self.began.map_or(0, |began| self.now - began);
        (self.length - fought).max(0)
    }

    /// Whether a hero that's fighting still has an ability to tap.
    pub fn has_ability(&self, hero: &str) -> bool {
        let of = |h: &&HeroSlot| h.unit.name == hero;
        let body = self.heroes.iter().find(of).and_then(|h| h.body);
        body.is_some_and(|id| {
            let body = &self.bodies[id];
            let left = |a: &AbilityState| a.ability.trigger == Trigger::Player && a.uses > 0;
            body.alive && body.abilities.iter().any(left)
        })
    }

    /// Destroyed buildings in percent, rounded up like the game does.
    pub fn percent(&self) -> u32 {
        (self.destroyed * 100).div_ceil(self.count.max(1))
    }

    pub fn stars(&self) -> u32 {
        // The game goes by the rounded number, so 49.1% earns the first star.
        u32::from(self.percent() >= 50)
            + u32::from(self.town_hall_down)
            + u32::from(self.percent() == 100)
    }

    /// `id` counts buildings in the base's list, without traps.
    pub fn is_destroyed(&self, id: usize) -> bool {
        self.sites.get(id).is_some_and(|s| !s.alive)
    }

    /// A deployed hero's health from 0 to 1.
    pub fn hero_health(&self, name: &str) -> Option<f32> {
        let id = self.heroes.iter().find(|h| h.unit.name == name)?.body?;
        let body = &self.bodies[id];
        Some(if body.alive {
            body.hp / body.max_hp
        } else {
            0.0
        })
    }

    pub fn state(&self) -> State {
        let seen = self.sites.iter().enumerate().filter(|(_, s)| !s.hidden);
        let buildings = seen.map(|(id, s)| BuildingState {
            id,
            name: s.stats.name.clone(),
            level: s.stats.level,
            health: s.hp.max(0.0) / s.stats.hp,
            x: s.center[0],
            y: s.center[1],
            size: s.stats.size,
        });
        let units = self.living.iter().map(|&id| {
            let b = &self.bodies[id];
            UnitState {
                id,
                name: b.stats.name.clone(),
                defends: b.team == Team::Defend,
                x: b.pos[0],
                y: b.pos[1],
                health: b.hp / b.max_hp,
                target: match b.target {
                    Target::Building(id) => Some(id),
                    _ => None,
                },
                wall: b.wall,
                card: b.crew,
            }
        });
        State {
            time: self.now,
            percent: self.percent(),
            stars: self.stars(),
            loot: self.loot(),
            buildings: buildings.collect(),
            units: units.collect(),
        }
    }

    pub fn loot(&self) -> Loot {
        Loot {
            gold: self.taken.gold.round(),
            elixir: self.taken.elixir.round(),
            dark: self.taken.dark.round(),
        }
    }

    pub fn outcome(&self) -> Outcome {
        let mut survivors: Vec<Squad> = Vec::new();
        let mut lost: Vec<Squad> = Vec::new();
        let add = |list: &mut Vec<Squad>, unit: &Unit, count: u32| match list
            .iter_mut()
            .find(|s| s.name == unit.name && s.level == unit.level)
        {
            Some(squad) => squad.count += count,
            None if count > 0 => list.push(Squad {
                name: unit.name.clone(),
                level: unit.level,
                count,
            }),
            None => {}
        };
        for stock in self.troops.iter().chain(&self.siege) {
            add(&mut survivors, &stock.unit, stock.left);
        }
        for one in self.crews.iter().flat_map(|crew| &crew.waiting) {
            add(&mut survivors, &one.unit, 1);
        }
        for body in &self.recalled {
            add(&mut survivors, &body.stats, 1);
        }
        for body in self.bodies.iter().filter(|b| b.deployed) {
            add(
                if body.alive {
                    &mut survivors
                } else {
                    &mut lost
                },
                &body.stats,
                1,
            );
        }
        for HeroSlot { unit, body, .. } in &self.heroes {
            let dead = body.is_some_and(|i| !self.bodies[i].alive);
            add(if dead { &mut lost } else { &mut survivors }, unit, 1);
        }
        Outcome {
            percent: self.percent(),
            stars: self.stars(),
            loot: self.loot(),
            time: self.now,
            survivors,
            lost,
            warnings: self.warnings.iter().cloned().collect(),
        }
    }

    fn random(&mut self) -> f32 {
        // SplitMix64
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn jitter(&mut self, at: P) -> P {
        at.map(|v| v + (self.random() * 2.0 - 1.0) * tuning::DEPLOY_JITTER)
    }

    fn around(&mut self, at: P, radius: f32) -> P {
        at.map(|v| v + (self.random() * 2.0 - 1.0) * radius)
    }
}

/// What the recorder sees.
impl Battle<'_> {
    pub(crate) fn take_replay(&mut self) -> Option<Replay> {
        self.replay.take()
    }

    pub(crate) fn put_replay(&mut self, replay: Replay) {
        self.replay = Some(replay);
    }

    pub(crate) fn film_sites(
        &self,
    ) -> impl Iterator<Item = (String, u32, P, f32, &'static str, f32)> {
        self.sites.iter().map(|s| {
            let class = match s.stats.class {
                Class::TownHall => "hall",
                Class::Defense => "defense",
                Class::Resource => "resource",
                Class::Wall => "wall",
                Class::Other => "other",
            };
            let range = s.attack.as_ref().map_or(0.0, |a| a.range);
            (
                s.stats.name.clone(),
                s.stats.level,
                s.corner,
                s.stats.size,
                class,
                range,
            )
        })
    }

    pub(crate) fn film_traps(&self) -> impl Iterator<Item = (String, P, f32)> {
        self.traps
            .iter()
            .map(|t| (t.stats.name.clone(), t.center, t.stats.size))
    }

    pub(crate) fn film_new_units(&self, from: usize) -> Vec<(String, u32, bool, bool, f32)> {
        let unit = |b: &Body| {
            let s = &b.stats;
            (
                s.name.clone(),
                s.level,
                b.team == Team::Defend,
                s.flying,
                s.housing,
            )
        };
        self.bodies[from..].iter().map(unit).collect()
    }

    /// Number, place, health and the middle of what it's after.
    pub(crate) fn film_units(&self) -> impl Iterator<Item = (usize, P, f32, Option<P>)> {
        self.living.iter().map(|&i| {
            let body = &self.bodies[i];
            let after = match (body.wall, body.target) {
                (Some(id), _) | (None, Target::Building(id)) => Some(self.sites[id].center),
                (None, Target::Body(id)) => Some(self.bodies[id].pos),
                (None, Target::None) => None,
            };
            (i, body.pos, body.hp.max(0.0) / body.max_hp, after)
        })
    }

    pub(crate) fn film_health(&self) -> impl Iterator<Item = (usize, f32)> {
        self.sites
            .iter()
            .enumerate()
            .map(|(i, s)| (i, if s.hidden { -0.001 } else { s.hp / s.stats.hp }))
    }

    pub(crate) fn film_spent(&self) -> Vec<u32> {
        let spent = self.traps.iter().enumerate().filter(|(_, t)| t.spent);
        spent.map(|(i, _)| i as u32).collect()
    }
}
