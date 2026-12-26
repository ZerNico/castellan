//! Attacks in the Builder Base: one or two villages, a hero and camps.
//!
//! Each village is a [`Battle`] of its own. Who survives the first one goes on to the
//! second, with the reinforcements.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::battle::{Battle, Crew};
use crate::{Army, Base, Error, GameData, Outcome, Replay};

/// How everything from there is called in the game's tables.
pub const BUILDER: &str = "BB ";

/// The opponent's villages, the second is only there from Builder Hall 6 on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuilderBase {
    pub villages: Vec<Base>,
}

/// A kind of troop, or a hero. The level is the one the game shows, so a Boxer Giant
/// begins at 3.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Camp {
    pub name: String,
    pub level: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BuilderArmy {
    pub hero: Option<Camp>,
    pub camps: Vec<Camp>,
    /// They only come to the second village.
    pub reinforcements: Vec<Camp>,
    /// The attacker's other hero, who fights in the second village if the first one fell.
    pub other_hero: Option<Camp>,
    /// The attacker's Healing Hut, 0 without one.
    pub healing_hut: u32,
    /// How much health is left of the hero and each camp at the start, in percent. All of it
    /// if nothing is said. For a second village on its own.
    pub health: Vec<u32>,
}

/// Cards count from 0: the hero if there's one, the camps, the reinforcements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Move {
    /// Places one unit of a card.
    Deploy {
        card: usize,
        x: f32,
        y: f32,
    },
    Ability {
        card: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimedMove {
    /// 1 or 2.
    #[serde(default = "first")]
    pub village: usize,
    /// Milliseconds since that village's battle began.
    pub at: i32,
    #[serde(flatten)]
    pub action: Move,
}

fn first() -> usize {
    1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CardState {
    Ready,
    Fighting,
    Gone,
}

/// What a card shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Card {
    pub unit: String,
    pub hero: bool,
    pub state: CardState,
    /// From 0 to 1.
    pub health: f32,
    pub usable: bool,
    /// Whether an ability that works only once was used.
    pub spent: bool,
    /// How many times a hero's ability is charged.
    pub charges: u32,
}

/// How an attack ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BuilderOutcome {
    /// Up to 200.
    pub percent: u32,
    /// Up to 6.
    pub stars: u32,
    /// One for each village that was attacked.
    pub villages: Vec<Outcome>,
}

struct Slot {
    unit: String,
    hero: bool,
}

/// An attack that's stepped by hand. Same input and seed, same battle.
pub struct BuilderBattle<'a> {
    data: &'a GameData,
    base: BuilderBase,
    battle: Battle<'a>,
    slots: Vec<Slot>,
    reinforcements: Vec<Camp>,
    other_hero: Option<Camp>,
    recovery: f32,
    seed: u64,
    films: bool,
    done: Vec<(Outcome, Replay)>,
}

impl<'a> BuilderBattle<'a> {
    pub fn new(
        data: &'a GameData,
        base: &BuilderBase,
        army: &BuilderArmy,
        seed: u64,
    ) -> Result<Self, Error> {
        Self::start(data, base, army, seed, false)
    }

    /// With a recording of each village.
    pub fn filmed(
        data: &'a GameData,
        base: &BuilderBase,
        army: &BuilderArmy,
        seed: u64,
    ) -> Result<Self, Error> {
        Self::start(data, base, army, seed, true)
    }

    fn start(
        data: &'a GameData,
        base: &BuilderBase,
        army: &BuilderArmy,
        seed: u64,
        films: bool,
    ) -> Result<Self, Error> {
        if !(1..=2).contains(&base.villages.len()) {
            return Err(Error("a base has one or two villages".into()));
        }
        // What's wrong with the second one shouldn't show in the middle of the battle.
        for camp in army.reinforcements.iter().chain(&army.other_hero) {
            data.crew_unit(&camp.name, camp.level)?;
        }
        if let Some(second) = base.villages.get(1) {
            Battle::new(data, second, &Army::default(), seed)?;
        }
        let mut attack = Self {
            data,
            base: base.clone(),
            battle: open(data, &base.villages[0], seed, films)?,
            slots: Vec::new(),
            reinforcements: army.reinforcements.clone(),
            other_hero: army.other_hero.clone(),
            recovery: data.recovery(army.healing_hut)?,
            seed,
            films,
            done: Vec::new(),
        };
        for (card, camp) in army.hero.iter().chain(&army.camps).enumerate() {
            attack.enlist(camp)?;
            if let Some(&left) = army.health.get(card) {
                attack.battle.weaken(card, left as f32 / 100.0);
            }
        }
        Ok(attack)
    }

    fn enlist(&mut self, camp: &Camp) -> Result<(), Error> {
        let unit = self.data.crew_unit(&camp.name, camp.level)?;
        self.slots.push(Slot {
            unit: camp.name.clone(),
            hero: self.data.has("heroes", &camp.name),
        });
        self.battle.enlist(Crew::new(&unit));
        Ok(())
    }

    /// The battle in the village that's attacked now.
    pub fn village(&self) -> &Battle<'a> {
        &self.battle
    }

    /// 1 or 2.
    pub fn number(&self) -> usize {
        self.done.len() + 1
    }

    pub fn act(&mut self, action: &Move) -> Result<(), Error> {
        match *action {
            Move::Deploy { card, x, y } => self.battle.land_crew(card, [x, y]),
            Move::Ability { card } => self.battle.tap_crew(card),
        }
    }

    /// Whether the battle in this village is over.
    pub fn over(&self) -> bool {
        self.battle.over()
    }

    pub fn step(&mut self) {
        self.battle.step();
    }

    /// Goes on to the second village. False if there's none, or it isn't open because
    /// something still stands in the first one.
    pub fn go_on(&mut self) -> Result<bool, Error> {
        let next = self.base.villages.get(self.number());
        let Some(next) = next.filter(|_| self.battle.percent() >= 100) else {
            return Ok(false);
        };
        let mut battle = open(self.data, next, self.seed, self.films)?;
        for card in 0..self.slots.len() {
            let mut crew = self.battle.withdraw(card, self.recovery);
            let slot = &mut self.slots[card];
            if slot.hero
                && crew.waiting.is_empty()
                && let Some(other) = self.other_hero.take()
            {
                crew = Crew::new(&self.data.crew_unit(&other.name, other.level)?);
                slot.unit = other.name;
            }
            battle.enlist(crew);
        }
        let before = std::mem::replace(&mut self.battle, battle);
        self.done.push(before.finish());
        for camp in std::mem::take(&mut self.reinforcements) {
            self.enlist(&camp)?;
        }
        Ok(true)
    }

    /// Of both villages together, up to 200.
    pub fn percent(&self) -> u32 {
        let done = self.done.iter().map(|(outcome, _)| outcome.percent);
        done.sum::<u32>() + self.battle.percent()
    }

    /// Of both villages together, up to 6.
    pub fn stars(&self) -> u32 {
        let done = self.done.iter().map(|(outcome, _)| outcome.stars);
        done.sum::<u32>() + self.battle.stars()
    }

    pub fn cards(&self) -> Vec<Card> {
        let card = |(card, slot): (usize, &Slot)| {
            let waits = self
                .battle
                .crew(card)
                .is_some_and(|crew| !crew.waiting.is_empty());
            let health = self.battle.crew_health(card);
            Card {
                unit: slot.unit.clone(),
                hero: slot.hero,
                state: match (waits, health > 0.0) {
                    (true, _) => CardState::Ready,
                    (false, true) => CardState::Fighting,
                    (false, false) => CardState::Gone,
                },
                health,
                usable: self.battle.crew_usable(card),
                spent: self.battle.crew_spent(card),
                charges: self.battle.crew_charges(card),
            }
        };
        self.slots.iter().enumerate().map(card).collect()
    }

    /// Plays a plan to the end. What can't be done is skipped and listed in the
    /// warnings.
    pub fn run(
        data: &GameData,
        base: &BuilderBase,
        army: &BuilderArmy,
        plan: &[TimedMove],
        seed: u64,
    ) -> Result<BuilderOutcome, Error> {
        let mut attack = BuilderBattle::new(data, base, army, seed)?;
        attack.play(plan)?;
        Ok(attack.finish()?.0)
    }

    /// Like [`BuilderBattle::run`], with a recording of each village for the viewer.
    pub fn record(
        data: &GameData,
        base: &BuilderBase,
        army: &BuilderArmy,
        plan: &[TimedMove],
        seed: u64,
    ) -> Result<(BuilderOutcome, Vec<Replay>), Error> {
        let mut attack = BuilderBattle::filmed(data, base, army, seed)?;
        attack.play(plan)?;
        attack.finish()
    }

    fn play(&mut self, plan: &[TimedMove]) -> Result<(), Error> {
        loop {
            let village = self.number();
            let mut moves: Vec<_> = plan.iter().filter(|m| m.village == village).collect();
            moves.sort_by_key(|m| m.at);
            let mut moves = moves.into_iter().peekable();
            while !self.over() && (moves.peek().is_some() || self.battle.is_busy()) {
                while let Some(next) = moves.next_if(|m| m.at <= self.battle.time()) {
                    if let Err(e) = self.act(&next.action) {
                        self.battle.warn(format!("skipped at {} ms: {e}", next.at));
                    }
                }
                self.step();
            }
            if !self.go_on()? {
                return Ok(());
            }
        }
    }

    /// Lets everyone in this village fight on until the end.
    pub fn finish(mut self) -> Result<(BuilderOutcome, Vec<Replay>), Error> {
        self.done.push(self.battle.finish());
        let (villages, replays): (Vec<Outcome>, Vec<Replay>) = self.done.into_iter().unzip();
        let outcome = BuilderOutcome {
            percent: villages.iter().map(|v| v.percent).sum(),
            stars: villages.iter().map(|v| v.stars).sum(),
            villages,
        };
        Ok((outcome, replays))
    }
}

fn open<'a>(data: &'a GameData, base: &Base, seed: u64, films: bool) -> Result<Battle<'a>, Error> {
    if films {
        Battle::filmed(data, base, &Army::default(), seed)
    } else {
        Battle::new(data, base, &Army::default(), seed)
    }
}
