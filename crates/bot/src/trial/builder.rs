//! Tries a script on a made-up base of the Builder Base. The script runs once for each
//! village, and the bot does what it leaves, like in the game.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use coc_battle::{
    BUILDER, Base, BuilderArmy, BuilderBase, BuilderBattle, Camp, Card, CardState, Error, GameData,
    Move, Placed, Replay,
};
use coc_script::{Answer, Request, Village};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;

use super::{LONGEST, QUESTIONS, Said, SaidKind, mistake, percent, seen, spot};
use crate::attack::follow::{Unit, Walk, groups};
use crate::attack::playing::Playing;
use crate::attack::scripted::place;
use crate::builder::battle::helps;
use crate::builder::landing::{Standing, around, further, landings};
use crate::builder::script::{FURTHER, building, group_there, named, unit_there};
use crate::config;
use crate::known::Ability;
use crate::known::facts::AllFacts;

const BASES: &str = include_str!("builder.json");

const HEROES: [&str; 2] = ["BB Battle Machine", "BB Battle Copter"];
const HALL: &str = "BB Builder Hall";
const OUTPOST: &str = "BB OTTOs Outpost";
/// How long the bot takes for a tap on a card, and from there until it sees that a camp
/// landed.
const PICKS: i32 = 300;
/// The time between two taps for units of the same card.
const QUICK: i32 = 100;
const CHECKS: i32 = 1250;
/// The same without a script, which needs fewer looks, and what it waits after the hero.
const QUICKER: i32 = 900;
/// How long a battle lasts in each village, in ms.
const LENGTH: i32 = 120_000;
const AFTER_HERO: i32 = 1100;
/// How long a look at the cards takes, how old it may get, and the sleep between two.
const LOOKS: i32 = 300;
const FRESH: i32 = 600;
const SLEEPS: i32 = 300;
/// The same for buildings, which the detector has to find.
const FINDS: i32 = 700;
const RECENT: i32 = 4000;

/// A base to try scripts on, with an army that fits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct BuilderTrialBase {
    pub builder_hall: u32,
    /// How many camps such a village has, with reinforcements.
    pub places: u32,
    pub army: config::BuilderArmy,
}

/// How a script did.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct BuilderTrial {
    /// Why the script stopped, if it's its fault.
    #[schema(required)]
    pub problem: Option<String>,
    /// Of both villages together, up to 200.
    pub percent: u32,
    pub stars: u32,
    /// Those that were attacked.
    pub villages: Vec<Played>,
}

/// What happened in a village.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Played {
    pub log: Vec<Said>,
    pub replay: Replay,
}

/// Level and corner of each building, by its name.
type Buildings = BTreeMap<String, Vec<(u32, i32, i32)>>;

#[derive(Deserialize)]
struct Made {
    builder_hall: u32,
    hero: String,
    troops: Vec<String>,
    villages: Vec<Buildings>,
}

fn bases() -> Vec<Made> {
    serde_json::from_str(BASES).expect("they're checked by a test")
}

pub fn targets(data: &GameData) -> Vec<BuilderTrialBase> {
    let target = |made: Made| BuilderTrialBase {
        builder_hall: made.builder_hall,
        places: camps(data, made.builder_hall).iter().sum(),
        army: config::BuilderArmy {
            hero: made.hero,
            troops: made.troops,
        },
    };
    bases().into_iter().map(target).collect()
}

/// How many camps a village has, and how many reinforcements.
fn camps(data: &GameData, builder_hall: u32) -> [u32; 2] {
    ["BB Army Camp", "BB Reinforcement Camp"].map(|name| data.builder_count(name, builder_hall))
}

/// What the game's tables say.
#[derive(Clone, Copy)]
pub struct Tables<'a> {
    pub facts: &'a AllFacts,
    pub walks: &'a HashMap<String, Walk>,
    pub abilities: &'a HashMap<String, Ability>,
}

/// Plays a script against the base of a Builder Hall, with an army of the same one. An
/// error is what's wrong with the question, not with the script.
pub async fn run(
    data: &GameData,
    tables: Tables<'_>,
    script: &str,
    builder_hall: u32,
    army: &config::BuilderArmy,
) -> Result<BuilderTrial, Error> {
    let made = bases().into_iter().find(|b| b.builder_hall == builder_hall);
    let made =
        made.ok_or_else(|| Error(format!("There's no base for Builder Hall {builder_hall}")))?;
    let army = bring(data, builder_hall, army)?;
    // The same script and army always play the same battle.
    play(data, tables, script, &base(made), &army, 1).await
}

/// The same against any base, and with an army of any levels.
pub async fn play(
    data: &GameData,
    tables: Tables<'_>,
    script: &str,
    base: &BuilderBase,
    army: &BuilderArmy,
    seed: u64,
) -> Result<BuilderTrial, Error> {
    let mut battle = BuilderBattle::filmed(data, base, army, seed)?;
    let start = Instant::now();
    let (mut problem, mut logs) = (None, Vec::new());
    let own = battle.cards().len();
    loop {
        let mut fight = Fight::new(battle, tables, own);
        if let Err(why) = fight.play(script, start).await {
            // It would most likely stop again, but the bot tries, too.
            problem = problem.or(Some(why));
        }
        problem = problem.or_else(|| mistake(&fight.log));
        fight.rest();
        logs.push(fight.log);
        battle = fight.battle;
        if !battle.go_on()? {
            break;
        }
    }
    let (outcome, replays) = battle.finish()?;
    let villages = logs.into_iter().zip(replays);
    Ok(BuilderTrial {
        problem,
        percent: outcome.percent,
        stars: outcome.stars,
        villages: villages
            .map(|(log, replay)| Played { log, replay })
            .collect(),
    })
}

fn base(made: Made) -> BuilderBase {
    let village = |buildings: Buildings| {
        let hall = [HALL, OUTPOST].iter().find_map(|name| buildings.get(*name));
        let (x, y) = hall.map_or((20, 20), |hall| (hall[0].1, hall[0].2));
        let placed = buildings.iter().flat_map(|(name, all)| {
            all.iter().enumerate().map(move |(n, at)| Placed {
                name: name.clone(),
                level: Some(at.0),
                x: at.1,
                y: at.2,
                // Every other trap is for the air, and they throw away from the hall.
                alt: name.ends_with("Mine") && n % 2 == 1,
                facing: ((at.2 - y) as f32).atan2((at.1 - x) as f32).to_degrees(),
                ..Placed::default()
            })
        });
        Base {
            buildings: placed.collect(),
            ..Base::default()
        }
    };
    BuilderBase {
        villages: made.villages.into_iter().map(village).collect(),
    }
}

/// As many camps as a Builder Hall allows, at the highest levels it allows.
fn bring(
    data: &GameData,
    builder_hall: u32,
    army: &config::BuilderArmy,
) -> Result<BuilderArmy, Error> {
    let camp = |name: &String, table: &str| {
        if !name.starts_with(BUILDER) || !data.names(table).contains(&name.as_str()) {
            return Err(Error(format!("There's no {name}")));
        }
        Ok(Camp {
            name: name.clone(),
            level: data.builder_level(name, builder_hall)?,
        })
    };
    let last = army.troops.last();
    let last = last.ok_or_else(|| Error("The army is empty".into()))?;
    let [own, more] = camps(data, builder_hall);
    let all = (0..own + more).map(|n| {
        let troop = army.troops.get(n as usize).unwrap_or(last);
        camp(troop, "characters")
    });
    let mut camps: Vec<Camp> = all.collect::<Result<_, _>>()?;
    let reinforcements = camps.split_off(own as usize);
    let hut = "BB Healing Hut";
    let healing_hut = match data.builder_count(hut, builder_hall) {
        0 => 0,
        _ => data.builder_level(hut, builder_hall)?,
    };
    let mut others = HEROES.iter().filter(|name| **name != army.hero);
    let other = others.find(|name| data.builder_has(name, builder_hall));
    Ok(BuilderArmy {
        hero: Some(camp(&army.hero, "heroes")?),
        other_hero: other
            .map(|name| camp(&name.to_string(), "heroes"))
            .transpose()?,
        camps,
        reinforcements,
        healing_hut,
        health: Vec::new(),
    })
}

struct Fight<'a> {
    battle: BuilderBattle<'a>,
    tables: Tables<'a>,
    /// What the last look showed, and when it was.
    cards: Vec<Card>,
    looked: i32,
    units: Vec<Unit>,
    damage: u32,
    standing: Vec<Standing>,
    found: i32,
    /// The base before anything happened.
    whole: Vec<Standing>,
    /// How long it takes to see that a camp landed.
    checks: i32,
    /// When each card was placed or its ability was used.
    used: Vec<i32>,
    /// Which cards had several units, and are gray once those are placed.
    many: Vec<bool>,
    /// How many cards the first village had.
    own: usize,
    log: Vec<Said>,
    /// How much was asked since time went on for that.
    asked: u32,
}

impl<'a> Fight<'a> {
    fn new(battle: BuilderBattle<'a>, tables: Tables<'a>, own: usize) -> Self {
        let cards = battle.cards();
        let mut fight = Self {
            tables,
            used: vec![0; cards.len()],
            many: vec![false; cards.len()],
            own,
            cards,
            looked: 0,
            units: Vec::new(),
            damage: battle.percent(),
            standing: Vec::new(),
            found: 0,
            whole: Vec::new(),
            checks: CHECKS,
            log: Vec::new(),
            asked: 0,
            battle,
        };
        fight.find();
        fight.whole = fight.standing.clone();
        fight
    }

    async fn play(&mut self, script: &str, start: Instant) -> Result<(), String> {
        let mut playing = Playing::start(script, Village::Builder);
        loop {
            if start.elapsed() > LONGEST {
                return Err("The script takes too long".into());
            }
            match playing.next().await? {
                Some(request) => playing.answer(self.give(request)),
                None => return Ok(()),
            }
        }
    }

    /// What the bot does after a script: places what's left and uses abilities.
    fn rest(&mut self) {
        self.checks = QUICKER;
        self.place_all();
        while !self.battle.over() {
            self.look();
            for card in 0..self.cards.len() {
                match self.cards[card].state {
                    CardState::Ready => {
                        let places = self.safest();
                        if !places.into_iter().any(|at| self.land(card, at)) {
                            return;
                        }
                    }
                    CardState::Fighting if self.wants(card) => self.tap(card),
                    _ => {}
                }
            }
            self.pass(SLEEPS);
        }
    }

    /// Places everyone who's ready, the hero first, on one of the bot's own landings.
    fn place_all(&mut self) {
        self.look();
        let ready =
            |(card, shown): (usize, &Card)| (shown.state == CardState::Ready).then_some(card);
        let ready: Vec<usize> = self.cards.iter().enumerate().filter_map(ready).collect();
        let Some((first, others)) = ready.split_first() else {
            return;
        };
        for landing in landings(&self.whole) {
            if !self.land(*first, landing[0]) {
                continue;
            }
            if self.cards[*first].hero {
                self.pass(AFTER_HERO);
            }
            for (i, card) in others.iter().enumerate() {
                self.land(*card, landing[(i + 1) % landing.len()]);
            }
            return;
        }
    }

    fn wants(&self, card: usize) -> bool {
        let shown = &self.cards[card];
        let charges = shown.hero.then_some(shown.charges as usize);
        let ability = self.tables.abilities.get(&shown.unit).copied();
        let since = (self.time() - self.used[card]).max(0);
        let since = Duration::from_millis(since as u64);
        shown.usable && helps(charges, ability, f64::from(shown.health), since)
    }

    /// Places on the edge, those that the fewest defenses reach first.
    fn safest(&self) -> Vec<(f64, f64)> {
        let danger = |at: &(f64, f64)| {
            let reaches = |one: &&Standing| {
                let facts = self.tables.facts.get(&format!("{BUILDER}{}", one.name));
                let range = facts.map_or(0.0, |facts| facts.range);
                (one.at.0 - at.0).hypot(one.at.1 - at.1) <= range
            };
            self.standing.iter().filter(reaches).count()
        };
        let mut edge = self.edge();
        edge.sort_by_key(danger);
        edge
    }

    fn time(&self) -> i32 {
        self.battle.village().time()
    }

    fn pass(&mut self, ms: i32) {
        let end = self.time() + ms;
        while self.time() < end && !self.battle.over() {
            self.battle.step();
        }
    }

    fn look(&mut self) {
        self.pass(LOOKS);
        self.cards = self.battle.cards();
        self.damage = self.battle.percent();
        self.looked = self.time();
        let units = self.battle.village().state().units.into_iter();
        let ours = units.filter(|u| !u.defends).map(|u| Unit {
            place: seen([u.x, u.y]),
            name: u.name,
            ours: true,
            sure: 1.0,
            card: u.card,
        });
        self.units = ours.collect();
    }

    fn find(&mut self) {
        let buildings = self.battle.village().state().buildings.into_iter();
        let standing = buildings.filter(|b| b.health > 0.0 && b.name != "BB Wall");
        self.standing = standing
            .map(|b| Standing {
                name: b.name.trim_start_matches(BUILDER).into(),
                at: seen([b.x, b.y]),
                size: f64::from(b.size),
            })
            .collect();
        self.found = self.time();
    }

    fn edge(&self) -> Vec<(f64, f64)> {
        let free = |at: &(f64, f64)| {
            let at = coc_script::Place { x: at.0, y: at.1 };
            self.battle.village().can_deploy(spot(at)).is_ok()
        };
        around(&self.whole).into_iter().filter(free).collect()
    }

    fn give(&mut self, request: Request) -> Answer {
        self.asked += 1;
        if self.asked >= QUESTIONS {
            self.asked = 0;
            self.pass(1);
        }
        if !self.battle.over() && self.time() - self.looked > FRESH {
            self.look();
        }
        if self.battle.over() {
            return Answer::Over;
        }
        let done = Answer::Is(Value::Null);
        match request {
            Request::Army => Answer::Is(self.army()),
            Request::Buildings => {
                if self.time() - self.found > RECENT {
                    self.pass(FINDS);
                    self.find();
                }
                let standing = self.standing.iter();
                Answer::Is(standing.map(|b| building(b, self.tables.facts)).collect())
            }
            Request::Groups => {
                let weight =
                    |name: &str| self.tables.walks.get(name).map_or(5.0, |walk| walk.weight);
                let placed = self.units.iter().filter(|unit| unit.card.is_some());
                let placed: Vec<Unit> = placed.cloned().collect();
                Answer::Is(groups(&placed, &weight).iter().map(group_there).collect())
            }
            Request::Units => Answer::Is(self.units.iter().map(unit_there).collect()),
            Request::Edge => {
                let edge = self.edge().into_iter();
                Answer::Is(edge.map(|(x, y)| place(x, y)).collect())
            }
            Request::Village => Answer::Is(json!(self.battle.number())),
            Request::Time => Answer::Is(json!(f64::from(self.time()) / 1000.0)),
            Request::TimeLeft => Answer::Is(json!((LENGTH - self.time()).max(0) / 1000)),
            Request::Damage => Answer::Is(json!(self.damage)),
            Request::Place { card, at } => {
                let refuses = self.refuses(card);
                let landed = refuses.is_none() && self.land(card, (at.x, at.y));
                if landed {
                    self.say(SaidKind::Did, self.name(card).into());
                } else {
                    let why = format!("{} can't land there", self.name(card));
                    self.say(SaidKind::Refused, refuses.unwrap_or(why));
                }
                Answer::Is(landed.into())
            }
            Request::Tap { card } => {
                // Like in the game, where it can fall before the tap.
                let fights = self.state(card) == Some(CardState::Fighting);
                let usable = fights && self.cards[card].usable;
                if usable {
                    self.tap(card);
                    self.say(SaidKind::Did, format!("Ability of {}", self.name(card)));
                }
                Answer::Is(usable.into())
            }
            Request::Wait { seconds } => {
                let end = self.time() + (seconds.clamp(0.0, 200.0) * 1000.0) as i32;
                loop {
                    let rest = end - self.time();
                    if rest <= 0 {
                        break done;
                    }
                    self.pass(rest.min(SLEEPS));
                    self.look();
                    if self.battle.over() {
                        break Answer::Over;
                    }
                }
            }
            Request::Log { text } => {
                self.say(SaidKind::Log, text);
                done
            }
            Request::Problem { text } => {
                self.say(SaidKind::Problem, text);
                done
            }
            _ => Answer::Wrong("Only in the home village".into()),
        }
    }

    fn say(&mut self, kind: SaidKind, text: String) {
        let at = self.time();
        self.log.push(Said { at, kind, text });
    }

    /// Why a card can't be placed, if so. The same words as in the game.
    fn refuses(&self, card: usize) -> Option<String> {
        match self.state(card) {
            None => Some(format!("There's no card {card}")),
            Some(CardState::Ready) => None,
            Some(_) => Some(format!("{} is already placed", self.name(card))),
        }
    }

    /// What a card looks like in the game.
    fn state(&self, card: usize) -> Option<CardState> {
        Some(match self.cards.get(card)?.state {
            CardState::Fighting if self.many[card] => CardState::Gone,
            state => state,
        })
    }

    /// Places a camp, a bit further out if it can't land there.
    fn land(&mut self, card: usize, at: (f64, f64)) -> bool {
        let count = self.whole.len().max(1) as f64;
        let sum = self.whole.iter().fold((0.0, 0.0), |sum: (f64, f64), one| {
            (sum.0 + one.at.0, sum.1 + one.at.1)
        });
        let middle = (sum.0 / count, sum.1 / count);
        for tiles in FURTHER {
            let (x, y) = further(middle, at, tiles);
            self.pass(PICKS);
            let [x, y] = spot(coc_script::Place { x, y });
            let landed = self.battle.act(&Move::Deploy { card, x, y }).is_ok();
            if landed {
                self.used[card] = self.time();
                // A tap only places one unit, and the bot goes on with the others.
                loop {
                    self.pass(QUICK);
                    if self.battle.act(&Move::Deploy { card, x, y }).is_err() {
                        break;
                    }
                    self.many[card] = true;
                }
            }
            self.pass(self.checks - LOOKS);
            self.look();
            if landed {
                return true;
            }
        }
        false
    }

    fn tap(&mut self, card: usize) {
        self.pass(PICKS);
        // It may be used up or gone since the last look, then nothing happens.
        let _ = self.battle.act(&Move::Ability { card });
        self.used[card] = self.time();
        (self.cards[card].usable, self.cards[card].charges) = (false, 0);
    }

    /// What scripts call it. The game's card doesn't tell which hero it is.
    fn name(&self, card: usize) -> &str {
        match self.cards.get(card) {
            Some(shown) if shown.hero => "Hero",
            Some(shown) => shown.unit.trim_start_matches(BUILDER),
            None => "It",
        }
    }

    fn army(&self) -> Value {
        let cards = self.cards.iter().enumerate().map(|(n, card)| {
            let ability = self.tables.abilities.get(&card.unit);
            json!({
                "card": n,
                "unit": self.name(n),
                "hero": card.hero,
                "state": self.state(n),
                "health": percent(card.health),
                "fresh": self.battle.number() > 1 && n >= self.own,
                "usable": card.usable && !self.many[n],
                "spent": card.spent && ability == Some(&Ability::Once),
                "charges": card.charges,
                "ability": ability.map(|ability| named(*ability)),
            })
        });
        cards.collect()
    }
}

#[cfg(test)]
mod tests {
    use coc_script::Template;

    use super::*;

    /// The game's tables, so tests are skipped without `data/`.
    struct Game {
        data: GameData,
        facts: AllFacts,
        walks: HashMap<String, Walk>,
        abilities: HashMap<String, Ability>,
    }

    impl Game {
        fn load() -> Option<Self> {
            let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/assets");
            let assets = std::path::Path::new(assets);
            Some(Self {
                data: GameData::load(&assets.join("tables/logic")).ok()?,
                facts: crate::known::building_facts(assets).ok()?,
                walks: crate::known::walks(assets).ok()?,
                abilities: crate::known::abilities(assets).ok()?,
            })
        }

        async fn run(
            &self,
            script: &str,
            hall: u32,
            army: &config::BuilderArmy,
        ) -> Result<BuilderTrial, Error> {
            let tables = Tables {
                facts: &self.facts,
                walks: &self.walks,
                abilities: &self.abilities,
            };
            run(&self.data, tables, script, hall, army).await
        }
    }

    #[tokio::test]
    async fn the_example_plays_everywhere() {
        let Some(game) = Game::load() else {
            return;
        };
        for target in targets(&game.data) {
            let hall = target.builder_hall;
            let script = Template::Example.text(Village::Builder);
            let trial = game.run(script, hall, &target.army).await.unwrap();
            assert_eq!(trial.problem, None, "Builder Hall {hall}");
            eprintln!(
                "Builder Hall {hall}: {}%, {} stars",
                trial.percent, trial.stars
            );
            assert!(trial.percent > 25, "Builder Hall {hall}");
            for village in &trial.villages {
                let outcome = village.replay.outcome().unwrap();
                assert!(outcome.time <= 120_064, "{outcome:?}");
                assert_eq!(outcome.warnings, Vec::<String>::new());
            }
        }
    }

    fn logged(trial: &BuilderTrial, village: usize) -> Vec<&str> {
        let log = trial.villages[village].log.iter();
        let logged = log.filter(|said| said.kind == SaidKind::Log);
        logged.map(|said| said.text.as_str()).collect()
    }

    #[tokio::test]
    async fn scripts_know_where_units_are() {
        let Some(game) = Game::load() else {
            return;
        };
        let script = r#"
            const [hero, witch] = battle.ready();
            const [at] = battle.edge;
            battle.deploy(witch, at);
            const [one] = battle.units(witch);
            log(one.name, one.card === witch.card, distance(one, at) < 1);
            log(battle.units("Battle Machine").length, battle.groups[0].counts["Night Witch"]);
            battle.deploy(hero, at);
            log(battle.units(hero)[0].name, distance(battle.units(hero)[0], at) < 5);
        "#;
        let army = config::BuilderArmy {
            hero: "BB Battle Machine".into(),
            troops: vec!["BB Night Witch".into()],
        };
        let hall = targets(&game.data)[0].builder_hall;
        let trial = game.run(script, hall, &army).await.unwrap();
        assert_eq!(trial.problem, None);
        let log = logged(&trial, 0);
        let expected = ["Night Witch true true", "0 1", "Battle Machine true"];
        assert_eq!(log, expected);
    }

    #[tokio::test]
    async fn a_card_with_several_is_gone_once_they_are_placed() {
        let Some(game) = Game::load() else {
            return;
        };
        let script = r#"
            const [hero, many] = battle.army;
            battle.deploy(many, battle.sides[0]);
            log(hero.unit, battle.army[1].state, battle.units(many).length > 1);
        "#;
        let army = config::BuilderArmy {
            hero: "BB Battle Machine".into(),
            troops: vec!["BB Raged Barbarian".into()],
        };
        let trial = game.run(script, 8, &army).await.unwrap();
        assert_eq!(logged(&trial, 0), ["Hero gone true"]);
    }

    #[tokio::test]
    async fn cards_tell_who_is_new_in_the_second_village() {
        let Some(game) = Game::load() else {
            return;
        };
        let bot = Template::Bot.text(Village::Builder);
        let script = format!(
            "log(battle.army.map((one) => [one.fresh, one.health < 100, one.spent]));\n{bot}"
        );
        let mut seconds = 0;
        for target in targets(&game.data) {
            let hall = target.builder_hall;
            let trial = game.run(&script, hall, &target.army).await.unwrap();
            let read = |village: usize| -> Vec<[bool; 3]> {
                serde_json::from_str(logged(&trial, village)[0]).unwrap()
            };
            let first = read(0);
            assert!(first.iter().all(|one| *one == [false; 3]));
            if trial.villages.len() > 1 {
                seconds += 1;
                let second = read(1);
                let (own, fresh) = second.split_at(first.len());
                assert!(own.iter().all(|[fresh, ..]| !fresh));
                assert!(fresh.iter().all(|one| *one == [true, false, false]));
                assert!(own.iter().any(|[_, hurt, _]| *hurt), "{own:?}");
            }
        }
        assert!(seconds > 0);
    }

    #[tokio::test]
    async fn the_ready_attacks_play_everywhere() {
        let Some(game) = Game::load() else {
            return;
        };
        let (witch, pekka) = ("BB Night Witch", "BB Power PEKKA");
        for (template, troops) in [
            (Template::Bot, [witch, witch]),
            (Template::Bot, [pekka, witch]),
            (Template::Bot, ["BB Beta Minion", "BB Cannon Cart"]),
        ] {
            let army = config::BuilderArmy {
                hero: "BB Battle Machine".into(),
                troops: troops.map(String::from).to_vec(),
            };
            for target in targets(&game.data) {
                let (script, hall) = (template.text(Village::Builder), target.builder_hall);
                let trial = game.run(script, hall, &army).await.unwrap();
                assert_eq!(trial.problem, None, "{template:?}, Builder Hall {hall}");
            }
        }
    }

    #[tokio::test]
    async fn a_script_sees_and_does_what_it_does_in_the_game() {
        let Some(game) = Game::load() else {
            return;
        };
        let army = config::BuilderArmy {
            hero: "BB Battle Machine".into(),
            troops: vec!["BB Bomber".into(), "BB Power PEKKA".into()],
        };
        let script = r#"
            log(battle.village, battle.army.length, battle.damage);
            const [hero, bomber] = battle.army;
            log(hero.hero, hero.state, bomber.unit, bomber.ability, bomber.health);
            const { x, y } = battle.sides[0];
            battle.deploy(bomber, { x, y });
            log(battle.army[1].state, battle.time < 2);
            battle.ability(battle.army[1]);
            log(battle.army[1].usable, battle.ready().length);
            log(battle.deploy(battle.army[1], { x, y }), battle.timeLeft > 100);
            nothing();
        "#;
        let trial = game.run(script, 10, &army).await.unwrap();
        assert_eq!(
            logged(&trial, 0),
            [
                "1 7 0",
                "true ready Bomber again 100",
                "fighting true",
                "false 6",
                "false true"
            ]
        );
        let refused = |said: &Said| said.kind == SaidKind::Refused;
        let refused = trial.villages[0].log.iter().find(|said| refused(said));
        assert_eq!(refused.unwrap().text, "Bomber is already placed");
        let problem = trial.problem.unwrap();
        assert!(problem.starts_with("Line 11: "), "{problem}");
        // The bot does the rest.
        assert!(trial.percent > 20, "{}", trial.percent);
        let odd = config::BuilderArmy {
            hero: "Barbarian King".into(),
            ..army.clone()
        };
        assert!(game.run(script, 10, &odd).await.is_err());
        assert!(game.run(script, 4, &army).await.is_err());
        let endless = game
            .run("while (true) battle.time;", 5, &army)
            .await
            .unwrap();
        assert!(endless.villages[0].replay.outcome().is_some());
    }

    #[test]
    fn the_bases_fit_their_builder_halls() {
        let Some(game) = Game::load() else {
            return;
        };
        for made in bases() {
            let hall = made.builder_hall;
            let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
            for (name, all) in made.villages.iter().flatten() {
                *counts.entry(name).or_default() += all.len() as u32;
            }
            for (name, count) in counts {
                let most = game.data.builder_count(name, hall).max(1);
                assert!(
                    count <= most,
                    "Builder Hall {hall}: {count} {name}, not {most}"
                );
            }
        }
    }
}
