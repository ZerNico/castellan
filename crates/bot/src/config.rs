//! What the user can choose. Everything has a default, and a file only needs
//! what's different.

use coc_vision::Loot;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::limits::{Action, Limit};

/// How long the text of a request can be.
const REQUEST: usize = 100;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub farming: Farming,
    pub collect: Collect,
    pub upgrades: Upgrades,
    /// What heroes wear, for ore. What nobody wears only if it's named.
    pub equipment: Choice,
    /// In the Pet House.
    pub pets: Choice,
    /// How much loot upgrades at home always leave.
    pub keep: Keep,
    /// Whether the Lab Assistant and the Builder's Apprentice work every day.
    pub helpers: bool,
    pub super_troops: SuperTroops,
    pub obstacles: Obstacles,
    pub builder: Builder,
    /// When it plays. Always if there are none.
    pub playing: Vec<Hours>,
    /// Breaks now and then, with the game closed.
    pub breaks: Option<Breaks>,
    pub limits: Vec<Limit>,
    pub recovery: Recovery,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Farming {
    pub on: bool,
    /// A base is attacked by the first one it fits.
    pub rules: Vec<Rule>,
    /// Whether rules only count loot that there's still room for.
    pub only_what_fits: bool,
    /// Which of the armies saved in the game to attack with, counted from 1.
    /// `None` takes the one that's set.
    #[schema(minimum = 1)]
    pub army: Option<u32>,
    /// Whether the clan is asked for troops while the castle has room.
    pub request: bool,
    /// What it says then, in plain letters. If it's empty the text stays as it is in the game.
    #[schema(max_length = 100)]
    pub request_text: String,
    pub donate: Donate,
    /// Whether it takes on challenges of the Clan Games that attacks fulfill anyway.
    pub clan_games: bool,
    /// Units that are placed before all others, in this order.
    pub first: Vec<String>,
    /// Whether spells that help while farming are cast.
    pub spells: bool,
    /// Whether a model finds every unit, so spells land where most of the army is. It needs
    /// more of the processor. Otherwise it's only what moves.
    pub find_units: bool,
    /// Heroes use their abilities below this health in percent. `None` never
    /// uses them.
    pub ability_health: Option<u32>,
    /// Seconds to rest at home after an attack, at least and at most.
    pub rest: Range,
}

/// What clan mates get of the troops, spells and sieges they ask for. It costs elixir or dark
/// elixir, never gems.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Donate {
    pub give: Give,
    /// The ones that are meant by `give`. If someone asks for nothing in particular, only
    /// `Give::Only` gives any, in this order.
    pub units: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Give {
    #[default]
    Nothing,
    Everything,
    Only,
    Except,
}

impl Donate {
    /// Whether this one may be given away. One without a name isn't in any list.
    pub fn gives(&self, unit: Option<&str>) -> bool {
        match self.give {
            Give::Nothing => false,
            Give::Everything => true,
            Give::Only => unit.is_some_and(|unit| self.names(unit)),
            Give::Except => unit.is_some_and(|unit| !self.names(unit)),
        }
    }

    fn names(&self, unit: &str) -> bool {
        self.units.iter().any(|name| name == unit)
    }

    /// Which one goes first, the lowest.
    pub fn rank(&self, unit: Option<&str>) -> usize {
        let place = |unit| self.units.iter().position(|name| name == unit);
        unit.and_then(place).unwrap_or(self.units.len())
    }
}

/// Which bases to attack, and how. `None` doesn't matter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    pub on: bool,
    /// The least loot, all of what's given.
    pub gold: Option<u32>,
    pub elixir: Option<u32>,
    pub gold_and_elixir: Option<u32>,
    pub dark_elixir: Option<u32>,
    /// The least elixir collectors that are full, or at least half full. Then
    /// nobody has been there for a while.
    pub full_collectors: Option<u32>,
    pub half_full_collectors: Option<u32>,
    /// The highest and the lowest Town Hall. One that can't be read doesn't fit.
    pub town_hall: Option<u32>,
    pub town_hall_from: Option<u32>,
    /// The id of the script that plays the attack. `None` is the bot itself, with
    /// what follows.
    pub script: Option<String>,
    /// What the attack goes for.
    pub goal: Goal,
    /// From how many sides troops come.
    #[schema(minimum = 1, maximum = 4)]
    pub sides: u32,
    pub end: End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// The most loot that's close to an edge.
    Loot,
    /// Drills and the storage. Lightning goes on the drills.
    DarkElixir,
    /// The Town Hall, and as much of the base as possible.
    Stars,
}

/// When to go home before a battle is over: at the first of these.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct End {
    /// After this many seconds without new loot.
    pub no_loot: Option<u32>,
    /// After this many seconds without new damage.
    pub no_damage: Option<u32>,
    /// At this damage in percent.
    pub damage: Option<u32>,
    /// With the first star.
    pub star: bool,
    /// Once only so much gold and elixir is left.
    pub loot_left: Option<u32>,
    /// After this many seconds of battle.
    pub seconds: Option<u32>,
    /// But not before this damage. 50 is a star.
    pub not_before: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub from: u32,
    pub to: u32,
}

/// A part of some days, in minutes after midnight. It can go into the next one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Hours {
    #[schema(maximum = 1439)]
    pub from: u32,
    #[schema(maximum = 1439)]
    pub to: u32,
    /// On which days it begins.
    #[serde(default = "every_day")]
    #[schema(min_items = 1)]
    pub days: Vec<Weekday>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

pub fn every_day() -> Vec<Weekday> {
    use Weekday::*;
    vec![
        Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday,
    ]
}

/// How many minutes it plays until a break, and how long that is. Anything from the least to
/// the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Breaks {
    pub play: Range,
    pub rest: Range,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Keep {
    pub gold: u32,
    pub elixir: u32,
    pub dark_elixir: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Collect {
    /// From mines, collectors, drills and the loot cart.
    pub on: bool,
    /// What the shop gives away for free.
    pub gifts: bool,
    /// What achievements, the season's challenges and the heroes' journey give.
    pub rewards: bool,
    /// Sells what doesn't fit for gems. Otherwise such a reward waits until there's room.
    pub sell_extras: bool,
    /// From the treasury, once gold and elixir are both below this percent of what fits.
    #[schema(minimum = 1, maximum = 100)]
    pub treasury: Option<u32>,
}

/// Super troops that are kept active, for dark elixir. Each works for three days.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SuperTroops {
    /// By their names in the game's tables. There can be two at a time.
    #[schema(max_items = 2)]
    pub active: Vec<String>,
    /// How much dark elixir always stays.
    pub keep: u32,
}

/// Trees and stones that grow again. Removing them costs gold or elixir and
/// can give gems. Those from events are always left.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Obstacles {
    pub on: bool,
}

/// What happens when playing is interrupted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Recovery {
    /// Minutes to wait after someone opened the village on another device.
    #[schema(maximum = 720)]
    pub elsewhere: u32,
    /// Hours after which the game is closed and opened again. `None` never does.
    #[schema(minimum = 1, maximum = 48)]
    pub restart: Option<u32>,
}

/// Visits to the Builder Base.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Builder {
    pub on: bool,
    /// Hours between two visits.
    #[schema(minimum = 1, maximum = 48)]
    pub every: u32,
    pub collect: bool,
    /// Starts the clock tower's boost, which is free.
    pub boost: bool,
    /// Whether it battles until the star bonus is collected, instead of `battles` times.
    pub star_bonus: bool,
    /// How many battles in each visit otherwise.
    #[schema(maximum = 20)]
    pub battles: u32,
    /// The id of the script that plays them. `None` is the bot itself.
    pub script: Option<String>,
    /// Its own upgrades. The Town Hall is the Builder Hall there.
    pub upgrades: Upgrades,
}

/// Spends what can't be taken back, so all of it is off until the user wants it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Upgrades {
    pub buildings: Choice,
    /// Upgraded once nothing else can be.
    pub walls: Walls,
    /// Whether buildings that aren't there yet are placed, too. The game picks
    /// the place. New walls only if the Town Hall may be upgraded, which needs them.
    pub new_buildings: bool,
    /// Whether the Town Hall may be upgraded, which makes stronger bases come up.
    pub town_hall: bool,
    /// Troops, spells and sieges.
    pub research: Choice,
}

/// Walls that are there already.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Walls {
    pub on: bool,
    /// The level they end at. `None` is as far as the game lets them.
    #[schema(minimum = 2, maximum = 30)]
    pub level: Option<u32>,
    /// What they're paid with.
    pub gold: bool,
    pub elixir: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub on: bool,
    /// Go first, in this order. Then come new buildings, and the rest as the game
    /// lists it, which starts with what it suggests.
    pub first: Vec<String>,
    /// Are never upgraded.
    pub never: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            farming: Farming::default(),
            collect: Collect::default(),
            upgrades: Upgrades::default(),
            equipment: Choice::default(),
            pets: Choice::default(),
            keep: Keep::default(),
            helpers: false,
            super_troops: SuperTroops::default(),
            obstacles: Obstacles::default(),
            builder: Builder::default(),
            playing: Vec::new(),
            breaks: None,
            limits: vec![Limit {
                on: true,
                full: true,
                action: Action::DontAttack,
                ..Limit::default()
            }],
            recovery: Recovery::default(),
        }
    }
}

impl Default for Farming {
    fn default() -> Self {
        Self {
            on: true,
            rules: vec![Rule::default()],
            only_what_fits: true,
            army: None,
            request: false,
            request_text: String::new(),
            donate: Donate::default(),
            clan_games: false,
            first: Vec::new(),
            spells: true,
            find_units: true,
            ability_health: Some(50),
            rest: Range { from: 2, to: 8 },
        }
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            name: "Enough loot".into(),
            on: true,
            gold: None,
            elixir: None,
            gold_and_elixir: Some(6000),
            dark_elixir: None,
            full_collectors: None,
            half_full_collectors: None,
            town_hall: None,
            town_hall_from: None,
            script: None,
            goal: Goal::Loot,
            sides: 2,
            end: End::default(),
        }
    }
}

impl Default for End {
    fn default() -> Self {
        Self {
            no_loot: Some(30),
            no_damage: None,
            damage: None,
            star: false,
            loot_left: None,
            seconds: None,
            not_before: None,
        }
    }
}

impl Rule {
    /// Whether the loot is enough, which can be told right away. What's full doesn't count, and
    /// its minimum doesn't matter, but there has to be one that does.
    pub fn fits(&self, loot: &Loot, full: Full) -> bool {
        let room = |has: u32, full: bool| (!full).then_some(has);
        let gold = room(loot.gold, full.gold);
        let elixir = room(loot.elixir, full.elixir);
        let dark_elixir = room(loot.dark_elixir.unwrap_or(0), full.dark_elixir);
        let both = match (gold, elixir) {
            (None, None) => None,
            (gold, elixir) => Some(gold.unwrap_or(0).saturating_add(elixir.unwrap_or(0))),
        };
        let wanted = [
            (self.gold, gold),
            (self.elixir, elixir),
            (self.gold_and_elixir, both),
            (self.dark_elixir, dark_elixir),
        ];
        let wanted = wanted
            .into_iter()
            .filter_map(|(least, has)| Some((least?, has)));
        let (mut any, mut left, mut enough) = (false, false, true);
        for (least, has) in wanted {
            any = true;
            if let Some(has) = has {
                left = true;
                enough &= has >= least;
            }
        }
        self.on && enough && (left || !any)
    }
}

/// Which loot there's no room for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Full {
    pub gold: bool,
    pub elixir: bool,
    pub dark_elixir: bool,
}

impl Full {
    /// From how full each storage is, from 0 to 1. If all are, it's as if none was: something
    /// has to count.
    pub fn of(fills: &[f64]) -> Self {
        let full = |storage: usize| fills.get(storage).is_some_and(|fill| *fill >= 1.0);
        if fills.iter().all(|fill| *fill >= 1.0) {
            return Self::default();
        }
        Self {
            gold: full(0),
            elixir: full(1),
            dark_elixir: full(2),
        }
    }
}

/// What rules look at besides the loot.
pub struct Scouted {
    /// How full each elixir collector is, in percent.
    pub collectors: Vec<u32>,
    /// `None` if it can't be read.
    pub town_hall: Option<u32>,
}

impl Rule {
    /// Whether the base itself fits, which takes longer to read.
    pub fn fits_base(&self, base: &Scouted) -> bool {
        let fills = &base.collectors;
        // The game only shows a few steps, 65 is more than half.
        let enough = |least: Option<u32>, fill: u32| {
            let count = fills.iter().filter(|f| **f >= fill).count();
            least.is_none_or(|least| count >= least as usize)
        };
        let hall = |fits: Option<u32>, does: fn(u32, u32) -> bool| {
            fits.is_none_or(|limit| base.town_hall.is_some_and(|hall| does(hall, limit)))
        };
        hall(self.town_hall, |hall, most| hall <= most)
            && hall(self.town_hall_from, |hall, least| hall >= least)
            && enough(self.full_collectors, 100)
            && enough(self.half_full_collectors, 65)
    }
}

impl Config {
    /// What's wrong, if it can't be used.
    pub fn problem(&self) -> Option<&'static str> {
        let Self {
            farming,
            builder,
            recovery,
            ..
        } = self;
        let ordered = |range: Range| 0 < range.from && range.from <= range.to;
        let minutes = |limit: &Limit| match limit.action {
            Action::Break { minutes } => (5..=1440).contains(&minutes),
            Action::DontAttack | Action::Stop => true,
        };
        let checks = [
            (farming.army != Some(0), "Saved armies count from 1"),
            (
                farming.request_text.len() <= REQUEST
                    && farming.request_text.chars().all(|c| matches!(c, ' '..='~')),
                "A request's text has 100 letters or signs at most, without umlauts or emojis",
            ),
            (
                self.collect
                    .treasury
                    .is_none_or(|below| (1..=100).contains(&below)),
                "The treasury is emptied below 1 to 100 percent",
            ),
            (
                farming
                    .rules
                    .iter()
                    .all(|rule| (1..=4).contains(&rule.sides)),
                "Troops come from 1 to 4 sides",
            ),
            (
                (1..=48).contains(&builder.every) && builder.battles <= 20,
                "The Builder Base is visited every 1 to 48 hours, for 20 battles at most",
            ),
            (
                recovery.elsewhere <= 720 && recovery.restart.is_none_or(|h| (1..=48).contains(&h)),
                "It waits 12 hours at most, and restarts the game every 1 to 48 hours",
            ),
            (
                self.playing.iter().all(|h| h.from < 1440 && h.to < 1440),
                "A day has 24 hours",
            ),
            (
                self.playing.iter().all(|h| !h.days.is_empty()),
                "Playing times need a day",
            ),
            (
                self.breaks
                    .is_none_or(|b| ordered(b.play) && ordered(b.rest)),
                "A break takes at least a minute, and there's a minute between two",
            ),
            (
                [self.upgrades.walls, builder.upgrades.walls]
                    .iter()
                    .all(|walls| walls.gold || walls.elixir),
                "Walls cost gold or elixir",
            ),
            (
                self.limits.iter().all(minutes),
                "A limit's break takes 5 minutes to a day",
            ),
        ];
        let wrong = checks.into_iter().find(|(fine, _)| !fine);
        wrong.map(|(_, problem)| problem)
    }

    /// How many seconds until it plays, at a second of the week, which begins on Monday.
    /// 0 is now.
    pub fn starts_in(&self, second: u32) -> u32 {
        const DAY: u32 = 24 * 60 * 60;
        const WEEK: u32 = 7 * DAY;
        let starts = self.playing.iter().flat_map(|hours| {
            let (from, to) = (hours.from * 60, hours.to * 60);
            // Until the same time is a whole day.
            let length = match (to + DAY - from) % DAY {
                0 => DAY,
                length => length,
            };
            hours.days.iter().map(move |day| {
                let since = (second + WEEK - (*day as u32 * DAY + from)) % WEEK;
                if since < length { 0 } else { WEEK - since }
            })
        });
        starts.min().unwrap_or(0)
    }
}

impl Default for Collect {
    fn default() -> Self {
        Self {
            on: true,
            gifts: true,
            rewards: true,
            sell_extras: false,
            treasury: None,
        }
    }
}

impl Default for Recovery {
    fn default() -> Self {
        Self {
            elsewhere: 15,
            restart: None,
        }
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self {
            on: false,
            every: 8,
            collect: true,
            boost: true,
            star_bonus: true,
            battles: 3,
            script: None,
            upgrades: Upgrades::default(),
        }
    }
}

impl Default for Walls {
    fn default() -> Self {
        Self {
            on: false,
            level: None,
            gold: true,
            elixir: true,
        }
    }
}

impl Default for Upgrades {
    fn default() -> Self {
        Self {
            buildings: Choice::default(),
            walls: Walls::default(),
            new_buildings: true,
            town_hall: false,
            research: Choice::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_requests_text_can_be_typed() {
        let problem = |text: &str| {
            let mut config = Config::default();
            config.farming.request_text = text.into();
            config.problem()
        };
        assert_eq!(problem(""), None);
        assert_eq!(problem("Any troops, please! It's 50% & more"), None);
        assert!(problem("Bitte Bogenschützen").is_some());
        assert!(problem(&"a".repeat(101)).is_some());
    }

    #[test]
    fn only_what_may_be_given_is() {
        let gives = |give| {
            let units = vec!["Wizard".into()];
            let donate = Donate { give, units };
            [Some("Wizard"), Some("Witch"), None].map(|unit| donate.gives(unit))
        };
        assert_eq!(gives(Give::Nothing), [false, false, false]);
        assert_eq!(gives(Give::Everything), [true, true, true]);
        assert_eq!(gives(Give::Only), [true, false, false]);
        assert_eq!(gives(Give::Except), [false, true, false]);
    }

    #[test]
    fn a_file_only_needs_whats_different() {
        let some = r#"{"upgrades": {"research": {"on": true}}, "farming": {"first": ["Golem"]}}"#;
        let config: Config = serde_json::from_str(some).unwrap();
        assert!(config.upgrades.research.on && config.collect.on);
        assert!(!config.upgrades.buildings.on && !config.upgrades.town_hall);
        assert_eq!(config.farming.rules, [Rule::default()]);
        assert_eq!(config.farming.first.len(), 1);
        // A typo shouldn't be ignored.
        assert!(serde_json::from_str::<Config>(r#"{"upgrade": {}}"#).is_err());
    }

    #[test]
    fn a_rule_needs_all_it_asks_for() {
        let loot = |gold, elixir, dark_elixir| Loot {
            gold,
            elixir,
            dark_elixir,
        };
        let rule = Rule {
            gold: Some(100),
            dark_elixir: Some(5),
            gold_and_elixir: None,
            ..Rule::default()
        };
        let none = Full::default();
        assert!(rule.fits(&loot(100, 0, Some(5)), none));
        assert!(!rule.fits(&loot(99, 900, Some(5)), none));
        assert!(!rule.fits(&loot(100, 0, None), none));
        let off = Rule { on: false, ..rule };
        assert!(!off.fits(&loot(100, 0, Some(5)), none));
    }

    #[test]
    fn whats_full_doesnt_count() {
        let loot = Loot {
            gold: 900,
            elixir: 50,
            dark_elixir: Some(5),
        };
        let gold = Full {
            gold: true,
            ..Full::default()
        };
        let rule = |gold, elixir, gold_and_elixir| Rule {
            gold,
            elixir,
            gold_and_elixir,
            ..Rule::default()
        };
        let fits = |rule: Rule| (rule.fits(&loot, Full::default()), rule.fits(&loot, gold));
        assert_eq!(fits(rule(None, None, Some(100))), (true, false));
        assert_eq!(fits(rule(None, None, Some(40))), (true, true));
        // Only elixir matters then.
        assert_eq!(fits(rule(Some(1000), Some(40), None)), (false, true));
        // Nothing is left that would make it worth it.
        assert_eq!(fits(rule(Some(100), None, None)), (true, false));
        assert_eq!(fits(rule(None, None, None)), (true, true));

        assert_eq!(Full::of(&[1.0, 0.4]), gold);
        assert_eq!(Full::of(&[1.0, 1.0]), Full::default());
    }

    #[test]
    fn collectors_tell_dead_bases() {
        let rule = Rule {
            full_collectors: Some(1),
            half_full_collectors: Some(3),
            ..Rule::default()
        };
        let base = |collectors: &[u32], town_hall| Scouted {
            collectors: collectors.to_vec(),
            town_hall,
        };
        assert!(rule.fits_base(&base(&[100, 65, 65, 0], None)));
        assert!(!rule.fits_base(&base(&[65, 65, 65], None)));
        assert!(!rule.fits_base(&base(&[100, 100, 30], None)));
        assert!(Rule::default().fits_base(&base(&[], None)));
        let low = Rule {
            town_hall: Some(9),
            ..Rule::default()
        };
        assert!(low.fits_base(&base(&[], Some(9))));
        assert!(!low.fits_base(&base(&[], Some(10))));
        assert!(!low.fits_base(&base(&[], None)));
        let between = Rule {
            town_hall_from: Some(8),
            ..low
        };
        assert!(between.fits_base(&base(&[], Some(8))));
        assert!(!between.fits_base(&base(&[], Some(7))));
        assert!(!between.fits_base(&base(&[], None)));
    }

    #[test]
    fn hours_can_go_past_midnight() {
        let mut config = Config::default();
        assert_eq!(config.starts_in(0), 0);
        let hours = |from, to, days: &[Weekday]| Hours {
            from,
            to,
            days: days.to_vec(),
        };
        let every = every_day();
        config.playing = vec![hours(480, 720, &every), hours(1320, 60, &every)];
        let minutes = [0, 59, 60, 479, 480, 719, 720, 1319, 1320, 1439];
        let starts = minutes.map(|minute| config.starts_in(minute * 60) / 60);
        assert_eq!(starts, [0, 0, 420, 1, 0, 0, 600, 1, 0, 0]);

        // Sunday evening goes on into Monday, and Monday's is a whole day.
        config.playing = vec![hours(1320, 60, &[Weekday::Sunday])];
        assert_eq!(config.starts_in(59 * 60), 0);
        assert_eq!(config.starts_in(60 * 60), (6 * 1440 + 1260) * 60);
        config.playing = vec![hours(60, 60, &[Weekday::Monday])];
        assert_eq!(config.starts_in(0), 3600);
        assert_eq!(config.starts_in(1440 * 60), 0);
    }
}
