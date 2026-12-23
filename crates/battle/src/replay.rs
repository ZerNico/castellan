//! A recording of a battle for `viewer.html`.

use std::collections::HashMap;

use serde::Serialize;
use utoipa::ToSchema;

use crate::battle::Battle;
use crate::map::P;
use crate::{Base, Loot, Outcome};

/// Steps between two frames.
const EVERY: i32 = 3;

#[derive(Clone, Debug, Default, Serialize, ToSchema)]
pub struct Replay {
    map: f32,
    border: f32,
    buildings: Vec<Building>,
    traps: Vec<TrapMark>,
    units: Vec<Unit>,
    frames: Vec<Frame>,
    /// From, until, x, y, x, y, by the attacker, heals.
    #[allow(
        clippy::type_complexity,
        reason = "the schema can't have a name for it"
    )]
    shots: Vec<(i32, i32, f32, f32, f32, f32, u8, u8)>,
    spells: Vec<SpellMark>,
    outcome: Option<Outcome>,
    #[serde(skip)]
    known: HashMap<usize, f32>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(as = ReplayBuilding)]
struct Building {
    name: String,
    level: u32,
    x: f32,
    y: f32,
    size: f32,
    class: &'static str,
    range: f32,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(as = ReplayTrap)]
struct TrapMark {
    name: String,
    x: f32,
    y: f32,
    size: f32,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(as = ReplayUnit)]
struct Unit {
    name: String,
    level: u32,
    defends: bool,
    flies: bool,
    housing: f32,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(as = ReplaySpell)]
struct SpellMark {
    from: i32,
    to: i32,
    name: String,
    x: f32,
    y: f32,
    radius: f32,
    attacker: bool,
}

#[derive(Clone, Debug, Default, Serialize, ToSchema)]
#[schema(as = ReplayFrame)]
struct Frame {
    t: i32,
    percent: u32,
    stars: u32,
    loot: Loot,
    /// Unit, x, y, health in percent, the middle of what it's after.
    #[allow(
        clippy::type_complexity,
        reason = "the schema can't have a name for it"
    )]
    units: Vec<(u32, f32, f32, u32, Option<(f32, f32)>)>,
    /// Buildings whose health changed: building, percent. -1 means hidden.
    buildings: Vec<(u32, f32)>,
    /// Traps that are used up.
    spent: Vec<u32>,
}

fn round(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

impl Replay {
    pub(crate) fn shot(&mut self, from: i32, to: i32, a: P, b: P, attacker: bool, heals: bool) {
        let [ax, ay, bx, by] = [a[0], a[1], b[0], b[1]].map(round);
        self.shots.push((
            from,
            to.max(from + 80),
            ax,
            ay,
            bx,
            by,
            attacker.into(),
            heals.into(),
        ));
    }

    pub(crate) fn spell(
        &mut self,
        from: i32,
        to: i32,
        name: &str,
        at: P,
        radius: f32,
        attacker: bool,
    ) {
        self.spells.push(SpellMark {
            from,
            to,
            name: name.into(),
            x: at[0],
            y: at[1],
            radius,
            attacker,
        });
    }

    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub(crate) fn finish(&mut self, outcome: &Outcome) {
        self.outcome = Some(outcome.clone());
    }
}

impl Battle<'_> {
    pub(crate) fn start_replay(&self, _base: &Base) -> Replay {
        let mut replay = Replay {
            map: crate::tuning::MAP,
            border: crate::tuning::BORDER,
            ..Replay::default()
        };
        for (name, level, corner, size, class, range) in self.film_sites() {
            let [x, y] = corner;
            replay.buildings.push(Building {
                name,
                level,
                x,
                y,
                size,
                class,
                range,
            });
        }
        for (name, center, size) in self.film_traps() {
            replay.traps.push(TrapMark {
                name,
                x: center[0] - size / 2.0,
                y: center[1] - size / 2.0,
                size,
            });
        }
        replay
    }

    pub(crate) fn film(&mut self) {
        if self.time() / crate::tuning::TICK_MS % EVERY != 0 {
            return;
        }
        let Some(mut replay) = self.take_replay() else {
            return;
        };
        for (name, level, defends, flies, housing) in self.film_new_units(replay.units.len()) {
            replay.units.push(Unit {
                name,
                level,
                defends,
                flies,
                housing,
            });
        }
        let mut frame = Frame {
            t: self.time(),
            percent: self.percent(),
            stars: self.stars(),
            loot: self.loot(),
            ..Frame::default()
        };
        for u in self.film_units() {
            frame.units.push((
                u.0 as u32,
                round(u.1[0]),
                round(u.1[1]),
                (u.2 * 100.0).ceil() as u32,
                u.3.map(|[x, y]| (round(x), round(y))),
            ));
        }
        for (id, health) in self.film_health() {
            if replay.known.insert(id, health) != Some(health) {
                frame
                    .buildings
                    .push((id as u32, (health * 1000.0).round() / 10.0));
            }
        }
        frame.spent = self.film_spent();
        replay.frames.push(frame);
        self.put_replay(replay);
    }
}
