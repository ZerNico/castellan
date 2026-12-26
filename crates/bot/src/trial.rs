//! Tries an attack script on a made-up base in the battle simulator, without the game.
//!
//! Everything takes as long as it does for the bot: picking a card, every tap, and
//! looking what's going on. So a script that's too slow here is too slow in the game.

pub mod builder;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::{Duration, Instant};

use coc_battle::{
    Action, Army, Base, Battle, Error, GameData, Guard, Hero, Loot, Placed, Replay, Squad, State,
};
use coc_script::{Answer, Place, Request, Village};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;

use crate::attack::aim::{self, Busy};
use crate::attack::follow::{Unit, Walk, groups, walk};
use crate::attack::playing::Playing;
use crate::attack::scripted::{fighter, group, place};
use crate::known::facts::{self, AllFacts};
use crate::known::{self, Ability};

const BASES: &str = include_str!("trial/bases.json");

/// Places of scripts count from the middle of the map, the simulator's from a corner.
const MIDDLE: f64 = 22.0;
/// The map's tiles, with the border where units can land.
const TILES: std::ops::Range<i32> = -3..47;
/// How long the bot takes to pick a card, for each tap, and to see what landed.
const PICKS: i32 = 900;
const TAPS: i32 = 200;
const CHECKS: i32 = 600;
/// How long a look takes, and how old it may get before the next one.
const LOOKS: i32 = 1100;
const FRESH: i32 = 1000;
/// How long the bot sleeps between two looks while a script waits.
const SLEEPS: i32 = 200;
/// So many questions take one step of the battle.
const QUESTIONS: u32 = 64;
/// How long the whole thing may take for real.
const LONGEST: Duration = Duration::from_secs(20);
/// How many units an army may have.
const MOST: u32 = 400;

/// How many of a unit, spell, hero or siege machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Amount {
    pub name: String,
    #[schema(maximum = 300)]
    pub count: u32,
}

/// A base to try scripts on, with an army that fits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct TrialBase {
    pub town_hall: u32,
    pub army: Vec<Amount>,
}

/// How a script did.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Trial {
    /// Why the script stopped, if it's its fault.
    #[schema(required)]
    pub problem: Option<String>,
    pub log: Vec<Said>,
    pub replay: Replay,
}

/// What a script did, or what came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SaidKind {
    /// It logged this.
    Log,
    /// Something it did in the battle.
    Did,
    /// Something it wanted that wasn't possible.
    Refused,
    /// A mistake in it.
    Problem,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Said {
    /// Milliseconds since the start.
    pub at: i32,
    pub kind: SaidKind,
    pub text: String,
}

#[derive(Deserialize)]
struct Made {
    town_hall: u32,
    army: Vec<(String, u32)>,
    /// How many of each troop are in its Clan Castle.
    castle: Vec<(String, u32)>,
    /// The tiles its heroes stand on.
    heroes: Vec<(String, i32, i32)>,
    /// Level and corner of each building, by its name.
    buildings: BTreeMap<String, Vec<(u32, i32, i32)>>,
}

fn bases() -> Vec<Made> {
    serde_json::from_str(BASES).expect("they're checked by a test")
}

pub fn targets() -> Vec<TrialBase> {
    let target = |made: Made| TrialBase {
        town_hall: made.town_hall,
        army: made
            .army
            .into_iter()
            .map(|(name, count)| Amount { name, count })
            .collect(),
    };
    bases().into_iter().map(target).collect()
}

/// What the game's tables say.
pub struct Tables {
    pub data: GameData,
    pub facts: AllFacts,
    pub walks: HashMap<String, Walk>,
    /// How many tiles every spell reaches around its middle.
    pub spells: HashMap<String, f64>,
    /// What tapping the troops of the Builder Base does.
    pub abilities: HashMap<String, Ability>,
}

impl Tables {
    pub fn load(assets: &Path) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self {
            data: GameData::load(&assets.join("tables/logic"))?,
            facts: known::building_facts(assets)?,
            walks: known::walks(assets)?,
            spells: known::spells(assets)?,
            abilities: known::abilities(assets)?,
        })
    }

    /// For tests, which are skipped without the game's data.
    #[cfg(test)]
    pub fn for_tests() -> Option<Self> {
        let usual = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
        let data = std::env::var("CASTELLAN_DATA").unwrap_or(usual.into());
        let assets = Path::new(&data).join("assets");
        let load = || Self::load(&assets).expect("the game's tables can be read");
        assets.exists().then(load)
    }
}

/// Plays a script against the base of a Town Hall. An error is what's wrong with the
/// question, not with the script.
pub async fn run(
    tables: &Tables,
    script: &str,
    town_hall: u32,
    army: &[Amount],
) -> Result<Trial, Error> {
    let made = bases().into_iter().find(|b| b.town_hall == town_hall);
    let made = made.ok_or_else(|| Error(format!("There's no base for Town Hall {town_hall}")))?;
    if army.iter().map(|a| a.count).sum::<u32>() > MOST {
        return Err(Error(format!("The army is too large, {MOST} is the most")));
    }
    fight(tables, script, &base(&tables.data, made), (town_hall, army)).await
}

/// Plays a script against any base, with an army at the levels usual for a Town Hall.
pub async fn fight(
    tables: &Tables,
    script: &str,
    base: &Base,
    (town_hall, army): (u32, &[Amount]),
) -> Result<Trial, Error> {
    let data = &tables.data;
    let brought = bring(data, town_hall, army)?;
    // The same script and army always play the same battle.
    let battle = Battle::filmed(data, base, &brought.army, 1)?;
    let mut fight = Fight {
        tables,
        busy: Busy::default(),
        facing: base.buildings.iter().map(|b| b.facing).collect(),
        offers: base.loot,
        look: battle.state(),
        battle,
        cards: brought.cards,
        log: Vec::new(),
        asked: 0,
        ended: false,
    };
    let start = Instant::now();
    let mut playing = Playing::start(script, Village::Home);
    let mut problem = None;
    loop {
        if start.elapsed() > LONGEST {
            problem = Some("The script takes too long".into());
            break;
        }
        match playing.next().await {
            Ok(Some(request)) => playing.answer(fight.give(request)),
            Ok(None) => break,
            Err(why) => {
                problem = Some(why);
                break;
            }
        }
    }
    let (_, replay) = if fight.ended {
        fight.battle.give_up()
    } else {
        fight.battle.finish()
    };
    Ok(Trial {
        problem: problem.or_else(|| mistake(&fight.log)),
        log: fight.log,
        replay,
    })
}

fn base(data: &GameData, made: Made) -> Base {
    let hall = made.town_hall;
    let castle = made.castle.into_iter().map(|(name, count)| Squad {
        level: usual(data, "characters", &name, hall),
        name,
        count,
    });
    let heroes = made.heroes.into_iter().map(|(name, x, y)| Guard {
        level: usual(data, "heroes", &name, hall),
        name,
        x: x as f32 + 0.5,
        y: y as f32 + 0.5,
    });
    let (castle, heroes) = (castle.collect(), heroes.collect());
    let buildings = made.buildings.into_iter().flat_map(|(name, all)| {
        all.into_iter().map(move |(level, x, y)| Placed {
            name: name.clone(),
            level: Some(level),
            x,
            y,
            ..Placed::default()
        })
    });
    let much = 50_000.0 * made.town_hall as f32;
    Base {
        buildings: buildings.collect(),
        castle,
        heroes,
        loot: Loot {
            gold: much,
            elixir: much,
            dark: if made.town_hall > 6 {
                much / 100.0
            } else {
                0.0
            },
        },
    }
}

/// The level people usually have something at.
pub fn usual(data: &GameData, table: &str, name: &str, town_hall: u32) -> u32 {
    let levels = data.levels(table, name);
    (levels * town_hall / 17).clamp(1, levels.max(1))
}

/// A hero's first items, at the level people usually have them.
fn worn(data: &GameData, hero: &str, town_hall: u32) -> Vec<Squad> {
    let items = data.default_items(hero).into_iter();
    let item = |name: &str| Squad {
        level: usual(data, "character_items", name, town_hall),
        name: name.into(),
        count: 1,
    };
    items.map(item).collect()
}

/// A card on the bar.
struct Card {
    name: String,
    kind: &'static str,
    left: u32,
}

struct Brought {
    army: Army,
    cards: Vec<Card>,
}

/// Units at levels that are usual for a Town Hall.
fn bring(data: &GameData, town_hall: u32, wanted: &[Amount]) -> Result<Brought, Error> {
    let mut army = Army {
        town_hall: Some(town_hall),
        ..Army::default()
    };
    let mut cards = Vec::new();
    for Amount { name, count } in wanted.iter().filter(|a| a.count > 0) {
        let table = ["characters", "heroes", "spells"]
            .into_iter()
            .find(|table| data.names(table).contains(&name.as_str()));
        let table = table.ok_or_else(|| Error(format!("There's no {name}")))?;
        let level = usual(data, table, name, town_hall);
        let squad = Squad {
            name: name.clone(),
            level,
            count: *count,
        };
        let siege = table == "characters" && data.is_siege(name);
        let (kind, left) = match table {
            "heroes" => {
                army.heroes.push(Hero {
                    name: name.clone(),
                    level,
                    items: Some(worn(data, name, town_hall)),
                    pet: None,
                });
                ("hero", 1)
            }
            "spells" => {
                army.spells.push(squad);
                ("spell", *count)
            }
            _ if siege => {
                army.siege.push(Squad { count: 1, ..squad });
                ("siege", 1)
            }
            _ => {
                army.troops.push(squad);
                ("troop", *count)
            }
        };
        cards.push(Card {
            name: name.clone(),
            kind,
            left,
        });
    }
    if cards.is_empty() {
        return Err(Error("The army is empty".into()));
    }
    // As the game sorts its bar.
    let order = ["troop", "siege", "hero", "spell"];
    cards.sort_by_key(|card| order.iter().position(|kind| *kind == card.kind));
    Ok(Brought { army, cards })
}

struct Fight<'a> {
    battle: Battle<'a>,
    cards: Vec<Card>,
    tables: &'a Tables,
    /// Which defenses have units in reach.
    busy: Busy,
    /// Where each building of the base is turned to, in degrees.
    facing: Vec<f32>,
    /// All that can be taken.
    offers: Loot,
    /// What the last look showed.
    look: State,
    log: Vec<Said>,
    /// How much was asked since time went on for that.
    asked: u32,
    /// Whether the script ended the battle.
    ended: bool,
}

/// The first mistake in a script.
fn mistake(log: &[Said]) -> Option<String> {
    let first = log.iter().find(|said| said.kind == SaidKind::Problem);
    first.map(|said| said.text.clone())
}

impl Fight<'_> {
    fn say(&mut self, kind: SaidKind, text: String) {
        let at = self.battle.time();
        self.log.push(Said { at, kind, text });
    }

    fn pass(&mut self, ms: i32) {
        let end = self.battle.time() + ms;
        while self.battle.time() < end && !self.battle.over() {
            self.battle.step();
        }
    }

    fn look(&mut self) {
        self.pass(LOOKS);
        self.look = self.battle.state();
        let units = self.units().into_iter().map(|unit| {
            let walk = self.tables.walks.get(&unit.name);
            (unit.place, walk.is_some_and(|walk| walk.flies))
        });
        let units: Vec<_> = units.collect();
        let standing = self.look.buildings.iter().filter(|b| b.health > 0.0);
        let standing = standing.map(|b| (b.name.as_str(), seen([b.x, b.y])));
        let now = Duration::from_millis(self.look.time.max(0) as u64);
        self.busy.look(standing, &units, &self.tables.facts, now);
    }

    fn give(&mut self, request: Request) -> Answer {
        // Without this one that only asks for the time would never end. A question takes about a
        // millisecond, and the battle goes on in larger steps.
        self.asked += 1;
        if self.asked >= QUESTIONS {
            self.asked = 0;
            self.pass(1);
        }
        if self.battle.over() {
            return Answer::Over;
        }
        let looks = matches!(
            request,
            Request::Buildings
                | Request::Groups
                | Request::Units
                | Request::Heroes
                | Request::Loot
                | Request::Damage
        );
        if looks && self.battle.time() - self.look.time > FRESH {
            self.look();
        }
        let done = Answer::Is(Value::Null);
        match request {
            Request::Army => Answer::Is(self.army()),
            Request::Buildings => Answer::Is(self.buildings()),
            Request::Groups => {
                let weight = |name: &str| walk(&self.tables.walks, name).weight;
                Answer::Is(groups(&self.units(), &weight).iter().map(group).collect())
            }
            Request::Units => Answer::Is(self.units().iter().map(fighter).collect()),
            Request::Heroes => Answer::Is(self.heroes()),
            Request::Damage => Answer::Is(json!(self.look.percent)),
            Request::Loot => {
                let left = |of: fn(&Loot) -> f32| (of(&self.offers) - of(&self.look.loot)).max(0.0);
                Answer::Is(json!({
                    "gold": left(|loot| loot.gold),
                    "elixir": left(|loot| loot.elixir),
                    "darkElixir": left(|loot| loot.dark),
                }))
            }
            Request::TimeLeft => Answer::Is(json!(self.battle.time_left() / 1000)),
            Request::Edge => Answer::Is(self.edge()),
            Request::Time => Answer::Is(json!(f64::from(self.battle.time()) / 1000.0)),
            Request::Deploy { unit, at } => Answer::Is(json!(self.deploy(&unit, &at))),
            Request::Cast { spell, at } => Answer::Is(self.cast(&spell, at).into()),
            Request::Cover {
                spell,
                target,
                others,
            } => match self.tables.spells.get(&spell) {
                Some(radius) => {
                    let (x, y) = aim::cover(*radius, &target, &others, |_| true);
                    Answer::Is(place(x, y))
                }
                None => Answer::Wrong(format!("There's no {spell}")),
            },
            Request::Ability { hero } => {
                let is = |card: &Card| card.kind == "hero" && card.name == hero && card.left == 0;
                if !self.cards.iter().any(is) {
                    self.say(SaidKind::Refused, format!("{hero} isn't fighting"));
                    return Answer::Is(false.into());
                }
                self.pass(PICKS / 2);
                let action = Action::Ability { unit: hero.clone() };
                let used = self.battle.act(&action).is_ok();
                if used {
                    self.say(SaidKind::Did, format!("Ability of {hero}"));
                }
                Answer::Is(used.into())
            }
            Request::Wait { seconds } => {
                let end = self.battle.time() + (seconds.clamp(0.0, 200.0) * 1000.0) as i32;
                loop {
                    self.look();
                    if self.battle.over() {
                        return Answer::Over;
                    }
                    let rest = end - self.battle.time();
                    if rest <= 0 {
                        return done;
                    }
                    self.pass(rest.min(SLEEPS));
                }
            }
            Request::End => {
                self.say(SaidKind::Did, "Ended the battle".into());
                self.ended = true;
                Answer::Over
            }
            Request::Log { text } => {
                self.say(SaidKind::Log, text);
                done
            }
            Request::Problem { text, .. } => {
                self.say(SaidKind::Problem, text);
                done
            }
            Request::Village | Request::Place { .. } | Request::Tap { .. } => {
                Answer::Wrong("Only in the Builder Base".into())
            }
        }
    }

    /// The card that still has some of a unit.
    fn card(&mut self, name: &str, spell: bool) -> Option<usize> {
        let fits = |card: &Card| (card.kind == "spell") == spell && card.name == name;
        let at = self
            .cards
            .iter()
            .position(|card| fits(card) && card.left > 0);
        if at.is_none() {
            self.say(SaidKind::Refused, format!("There's no {name} left"));
        }
        at
    }

    fn deploy(&mut self, unit: &str, at: &[Place]) -> u32 {
        let (mut landed, mut rest) = (0, at);
        // Several cards can have the same unit.
        while !rest.is_empty()
            && let Some(card) = self.card(unit, false)
        {
            self.pass(PICKS);
            let (now, later) = rest.split_at(rest.len().min(self.cards[card].left as usize));
            rest = later;
            let mut placed = 0;
            for place in now {
                let [x, y] = spot(*place);
                let (unit, count) = (unit.into(), 1);
                let done = self.battle.act(&Action::Deploy { unit, x, y, count });
                placed += u32::from(done.is_ok());
                self.pass(TAPS);
            }
            self.cards[card].left -= placed;
            landed += placed;
            self.pass(CHECKS);
            if placed == 0 {
                self.say(SaidKind::Refused, format!("{unit} can't land there"));
                break;
            }
        }
        self.look();
        if landed > 0 {
            self.say(SaidKind::Did, format!("{landed} {unit}"));
        }
        landed
    }

    fn cast(&mut self, spell: &str, at: Place) -> bool {
        let Some(card) = self.card(spell, true) else {
            return false;
        };
        let [x, y] = spot(at);
        let map = TILES.start as f32..TILES.end as f32;
        if !map.contains(&x) || !map.contains(&y) {
            let why = format!("{spell} can't be cast at {:.1}, {:.1}", at.x, at.y);
            self.say(SaidKind::Refused, why);
            return false;
        }
        self.pass(PICKS);
        let action = Action::Spell {
            spell: spell.into(),
            x,
            y,
        };
        let cast = self.battle.act(&action).is_ok();
        if cast {
            self.cards[card].left -= 1;
            self.say(SaidKind::Did, spell.into());
        }
        self.pass(CHECKS);
        cast
    }

    fn army(&self) -> Value {
        let cards = self.cards.iter();
        cards
            .map(|c| json!({ "name": c.name, "kind": c.kind, "count": c.left }))
            .collect()
    }

    fn buildings(&self) -> Value {
        let standing = self.look.buildings.iter();
        let standing = standing.filter(|b| b.health > 0.0 && b.name != "Wall");
        let now = Duration::from_millis(self.battle.time().max(0) as u64);
        standing
            .map(|b| {
                let size = f64::from(b.size);
                let (at, facts) = (seen([b.x, b.y]), self.tables.facts.get(&b.name));
                let mut value = facts::building(&b.name, at, size, facts);
                value["busy"] = json!(self.busy.seconds(at, now));
                let turned = (b.name == "Air Sweeper").then(|| self.facing.get(b.id));
                let turned = turned
                    .flatten()
                    .map(|turned| facts::step(f64::from(*turned)));
                value["facing"] = json!(turned);
                value
            })
            .collect()
    }

    fn heroes(&self) -> Value {
        let heroes = self.cards.iter().filter(|card| card.kind == "hero");
        let fighting = heroes.filter_map(|card| {
            let unit = self.look.units.iter();
            let unit = unit
                .filter(|u| !u.defends)
                .find(|unit| unit.name == card.name)?;
            let ready = self.battle.has_ability(&card.name);
            Some(json!({ "name": card.name, "health": percent(unit.health), "ready": ready }))
        });
        fighting.collect()
    }

    /// Those of the army. The bot doesn't follow what they summon.
    fn units(&self) -> Vec<Unit> {
        let brought = |name: &str| self.cards.iter().any(|card| card.name == name);
        let ours = self.look.units.iter();
        ours.filter(|u| !u.defends && brought(&u.name))
            .map(|u| Unit {
                name: u.name.clone(),
                ours: true,
                place: seen([u.x, u.y]),
                sure: 1.0,
                card: None,
            })
            .collect()
    }

    /// Free tiles right outside of where nobody can land.
    fn edge(&self) -> Value {
        let free = |x: i32, y: i32| {
            let middle = [x as f32 + 0.5, y as f32 + 0.5];
            self.battle.can_deploy(middle).is_ok()
        };
        let inside = |x: i32, y: i32| TILES.contains(&x) && TILES.contains(&y);
        // Pockets inside of the base are no good, so it walks in from a corner.
        let mut outside = std::collections::BTreeSet::new();
        let mut open = vec![(TILES.start, TILES.start)];
        while let Some((x, y)) = open.pop() {
            if inside(x, y) && free(x, y) && outside.insert((x, y)) {
                open.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
            }
        }
        let close = |x: i32, y: i32| {
            let mut near = (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y)));
            near.any(|(x, y)| inside(x, y) && !free(x, y))
        };
        let edge = outside.into_iter().filter(|(x, y)| close(*x, *y));
        edge.map(|(x, y)| {
            let (x, y) = seen([x as f32 + 0.5, y as f32 + 0.5]);
            place(x, y)
        })
        .collect()
    }
}

fn percent(part: f32) -> u32 {
    (part * 100.0).round() as u32
}

fn spot(at: Place) -> [f32; 2] {
    [(at.x + MIDDLE) as f32, (at.y + MIDDLE) as f32]
}

fn seen([x, y]: [f32; 2]) -> (f64, f64) {
    (f64::from(x) - MIDDLE, f64::from(y) - MIDDLE)
}

#[cfg(test)]
mod tests {
    use coc_script::Template;

    use super::*;

    #[tokio::test]
    async fn the_example_plays_everywhere() {
        let Some(game) = Tables::for_tests() else {
            return;
        };
        for TrialBase { town_hall, army } in targets() {
            let script = Template::Example.text(Village::Home);
            let trial = run(&game, script, town_hall, &army).await.unwrap();
            assert_eq!(trial.problem, None, "Town Hall {town_hall}");
            let outcome = trial.replay.outcome().unwrap();
            // A last hero can take all the time for the rest of a base.
            let ends = outcome.time < 180_000 || outcome.percent > 90;
            assert!(outcome.percent > 10 && ends, "Town Hall {town_hall}");
        }
    }

    #[tokio::test]
    async fn says_what_a_script_did() {
        let Some(game) = Tables::for_tests() else {
            return;
        };
        let army = [("Giant", 3), ("Rage", 1)].map(|(name, count)| Amount {
            name: name.into(),
            count,
        });
        let script = r#"
            const start = battle.closest(battle.find("Town Hall")[0]);
            battle.deploy("Giant", start, 3);
            log(battle.left("Giant"), battle.units("Giant").length, battle.time > 2);
            log(battle.cast("Rage", { x: 60, y: 60 }), battle.cast("Rage", start));
            log(battle.deploy("Archer", start));
            nothing();
        "#;
        let trial = run(&game, script, 4, &army).await.unwrap();
        let said = trial.log.iter().map(|one| (one.kind, one.text.as_str()));
        let expected = [
            (SaidKind::Did, "3 Giant"),
            (SaidKind::Log, "0 3 true"),
            (SaidKind::Refused, "Rage can't be cast at 60.0, 60.0"),
            (SaidKind::Did, "Rage"),
            (SaidKind::Log, "false true"),
            (SaidKind::Refused, "There's no Archer left"),
            (SaidKind::Log, "0"),
        ];
        assert_eq!(said.take(7).collect::<Vec<_>>(), expected);
        let problem = trial.problem.unwrap();
        assert!(problem.starts_with("Line 7: "), "{problem}");
        assert!(run(&game, script, 5, &army).await.is_err());
        assert!(run(&game, script, 4, &[]).await.is_err());
    }

    #[tokio::test]
    async fn the_battle_ends_when_a_script_says_so() {
        let Some(game) = Tables::for_tests() else {
            return;
        };
        let army = [("Giant", 5), ("Archer Queen", 1)].map(|(name, count)| Amount {
            name: name.into(),
            count,
        });
        let script = r#"
            const [side] = battle.sides;
            log(battle.ability("Archer Queen"));
            battle.deploy("Archer Queen", side);
            log(battle.heroes[0].ready, battle.ability("Archer Queen"));
            battle.deploy("Giant", side, 5);
            battle.wait(5);
            battle.end();
        "#;
        let trial = run(&game, script, 12, &army).await.unwrap();
        assert_eq!(trial.problem, None);
        let logged = trial.log.iter().filter(|one| one.kind == SaidKind::Log);
        let logged: Vec<&str> = logged.map(|one| one.text.as_str()).collect();
        assert_eq!(logged, ["false", "true true"]);
        let (end, outcome) = (trial.log.last().unwrap(), trial.replay.outcome().unwrap());
        assert_eq!(end.text, "Ended the battle");
        assert!((outcome.time - end.at).abs() < 100, "{outcome:?}");
    }

    #[tokio::test]
    async fn freezes_what_has_been_shooting_and_what_is_around_it() {
        let Some(game) = Tables::for_tests() else {
            return;
        };
        let army = [("Giant", 10), ("Freeze", 1)].map(|(name, count)| Amount {
            name: name.into(),
            count,
        });
        let script = r#"
            const [side] = battle.sides;
            log("quiet", battle.defenses.every(({ busy }) => busy === 0));
            battle.deploy("Giant", side, 10);
            const shooting = () => battle.defenses.find(({ busy }) => busy >= 2);
            log("shoots", battle.waitUntil(() => shooting() !== undefined, 30));
            const target = shooting()!;
            const place = battle.cover("Freeze", target);
            const reaches = (one: Building, at: Place) => distance(one, at) <= 3.1;
            const hit = (at: Place) => battle.defenses.filter((one) => reaches(one, at)).length;
            log("more", hit(place) >= hit(target), reaches(target, place));
            battle.cast("Freeze", place);
        "#;
        let trial = run(&game, script, 12, &army).await.unwrap();
        assert_eq!(trial.problem, None);
        let said = trial.log.iter().filter(|one| one.kind == SaidKind::Log);
        let said: Vec<&str> = said.map(|one| one.text.as_str()).collect();
        assert_eq!(said, ["quiet true", "shoots true", "more true true"]);
    }

    #[tokio::test]
    async fn dragons_win_against_what_is_usual() {
        let Some(game) = Tables::for_tests() else {
            return;
        };
        let army = [
            ("Electro Dragon", 8),
            ("Balloon", 8),
            ("Stone Slammer", 1),
            ("Rage", 4),
            ("Freeze", 3),
            ("Barbarian King", 1),
            ("Archer Queen", 1),
            ("Grand Warden", 1),
        ];
        let army = army.map(|(name, count)| Amount {
            name: name.into(),
            count,
        });
        let script = Template::ElectroDragons.text(Village::Home);
        // It's an army of Town Hall 12.
        for town_hall in [10, 12] {
            let trial = run(&game, script, town_hall, &army).await.unwrap();
            assert_eq!(trial.problem, None, "Town Hall {town_hall}");
            let outcome = trial.replay.outcome().unwrap();
            let (percent, stars) = (outcome.percent, outcome.stars);
            assert!(
                stars >= 2,
                "Town Hall {town_hall}: {percent}%, {stars} stars"
            );
        }
        // It also gets by without most of it.
        let trial = run(&game, script, 8, &army[1..2]).await.unwrap();
        assert_eq!(trial.problem, None);
    }
}
