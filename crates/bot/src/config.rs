//! What the user can choose. Everything has a default, and a file only needs
//! what's different.

pub mod limits;
mod rules;
mod schedule;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::config::limits::{Action, Limit};
use coc_vision::screens::builder_army::PLACES;

pub use rules::*;
pub use schedule::*;

/// The hero whose ability helps the others.
pub const WARDEN: &str = "Grand Warden";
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
    pub capital: Capital,
    pub builder: Builder,
    /// When it plays. Always if there are none.
    pub playing: Vec<Hours>,
    /// Whether the game is opened for a moment while nobody plays, once an upgrade is done. Then
    /// it only looks after the village.
    pub visits: bool,
    pub limits: Vec<Limit>,
    pub recovery: Recovery,
}

/// What Capital Gold can be made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Craft {
    Gold,
    Elixir,
    DarkElixir,
}

/// The Clan Capital.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Capital {
    /// Collects the Capital Gold that the Forge makes.
    pub collect: bool,
    /// Gives all of it to the clan, first for what's begun already.
    pub contribute: bool,
    /// What builders make more of it from. It takes a free one, and leaves what upgrades leave.
    #[schema(required)]
    pub craft: Option<Craft>,
    /// Plays the attacks of every raid weekend, and starts the clan's raid if nobody did.
    pub raid: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Farming {
    pub on: bool,
    /// A base is attacked by the first one it fits.
    pub rules: Vec<Rule>,
    /// Whether rules only count loot that there's still room for.
    pub only_what_fits: bool,
    /// After so many bases in a row that no rule fits, the next one is attacked whatever it has.
    /// Only its Town Hall still counts. `None` never does.
    #[schema(minimum = 1, maximum = 500)]
    pub any_after: Option<u32>,
    pub army: Army,
    /// Whether the clan is asked for troops while the castle has room.
    pub request: bool,
    /// What it says then, in plain letters. If it's empty the text stays as it is in the game.
    #[schema(max_length = 100)]
    pub request_text: String,
    pub donate: Donate,
    /// Whether it takes on challenges of the Clan Games that attacks fulfill anyway.
    pub clan_games: bool,
    /// Whether it signs up for ranked battles every week, and plays them with the army that's set
    /// for them in the game.
    pub ranked: bool,
    /// The id of the script that plays them. `None` is the first rule that's on.
    #[schema(required)]
    pub ranked_script: Option<String>,
    /// Units that are placed before all others, in this order.
    pub first: Vec<String>,
    /// Whether spells that help while farming are cast.
    pub spells: bool,
    /// Whether a model finds every unit, so spells land where most of the army is. It needs
    /// more of the processor. Otherwise it's only what moves.
    pub find_units: bool,
    pub abilities: Abilities,
    /// Seconds to rest at home after an attack, at least and at most.
    pub rest: Range,
}

/// When heroes use their abilities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Abilities {
    pub on: bool,
    /// By the heroes' names. All others do what's usual.
    pub heroes: BTreeMap<String, Ability>,
}

/// When a hero uses the ability: at the first of these. Without any it's never used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Ability {
    /// Below this health in percent.
    #[schema(required, minimum = 1, maximum = 100)]
    pub below: Option<u32>,
    /// After so many seconds of fighting.
    #[schema(required, minimum = 1, maximum = 180)]
    pub after: Option<u32>,
    /// Once the others around are in danger. Only the Grand Warden's helps them.
    pub protect: bool,
}

impl Default for Abilities {
    fn default() -> Self {
        let heroes = BTreeMap::new();
        Self { on: true, heroes }
    }
}

impl Abilities {
    /// `None` if a hero never uses it.
    pub fn of(&self, hero: &str) -> Option<Ability> {
        let usual = Ability {
            below: Some(50),
            after: None,
            protect: hero == WARDEN,
        };
        let ability = self.heroes.get(hero).copied().unwrap_or(usual);
        (self.on && ability != Ability::default()).then_some(ability)
    }

    fn is_fine(&self) -> bool {
        self.heroes.values().all(|one| {
            one.below.is_none_or(|below| (1..=100).contains(&below))
                && one.after.is_none_or(|after| (1..=180).contains(&after))
        })
    }
}

/// Which army attacks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Army {
    /// The one that's set in the game.
    #[default]
    Current,
    /// One that's saved there, counted from 1.
    Recipe {
        #[schema(minimum = 1)]
        place: u32,
    },
    /// One in the words of the game's links to share armies, like `h0-1u10x0-5x1s2x2`: heroes,
    /// the castle's units and spells, units and spells.
    Link {
        #[schema(max_length = 300)]
        code: String,
    },
}

impl Army {
    /// The address that shows it in the game.
    pub fn link(code: &str) -> String {
        format!("https://link.clashofclans.com/en?action=CopyArmy&army={code}")
    }

    /// Whether it can be put into an address, and a command.
    fn is_fine(&self) -> bool {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
        match self {
            Self::Current => true,
            Self::Recipe { place } => *place > 0,
            Self::Link { code } => (1..=300).contains(&code.len()) && code.chars().all(plain),
        }
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub from: u32,
    pub to: u32,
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
}

/// An army for the Builder Base, by names of the game's tables.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BuilderArmy {
    pub hero: String,
    /// In their order. The last one takes all places that are left.
    #[schema(min_items = 1, max_items = 8)]
    pub troops: Vec<String>,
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
    /// Who battles. `None` is the army that's set in the game.
    pub army: Option<BuilderArmy>,
    /// The id of the script that plays them. `None` is the bot itself.
    pub script: Option<String>,
    /// Its own upgrades. The Town Hall is the Builder Hall there.
    pub upgrades: Upgrades,
    /// What upgrades leave in its storages. There's no dark elixir.
    pub keep: Keep,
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
    /// How many builders stay free for what comes first and for new buildings. Walls don't count,
    /// they're done at once.
    #[schema(maximum = 6)]
    pub reserved: u32,
    /// How many heroes are upgraded at once at most, so the others can fight.
    #[schema(minimum = 1, maximum = 6)]
    pub heroes: Option<u32>,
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
            capital: Capital::default(),
            builder: Builder::default(),
            playing: Vec::new(),
            visits: false,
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
            any_after: None,
            army: Army::Current,
            request: false,
            request_text: String::new(),
            donate: Donate::default(),
            clan_games: false,
            ranked: false,
            ranked_script: None,
            first: Vec::new(),
            spells: true,
            find_units: true,
            abilities: Abilities::default(),
            rest: Range { from: 2, to: 8 },
        }
    }
}

impl Config {
    /// Whether there's something to attack for. Every base that's skipped costs gold, and without
    /// a rule it would skip them all.
    pub fn attacks(&self) -> bool {
        self.farming.on && self.farming.rules.iter().any(|rule| rule.on)
    }

    /// What's wrong, if it can't be used.
    pub fn problem(&self) -> Option<&'static str> {
        let Self {
            farming,
            builder,
            recovery,
            ..
        } = self;
        let minutes = |limit: &Limit| match limit.action {
            Action::Break { minutes } => (5..=1440).contains(&minutes),
            Action::DontAttack | Action::Tomorrow | Action::Stop => true,
        };
        let army = builder.army.as_ref();
        let checks = [
            (
                army.is_none_or(|army| (1..=PLACES).contains(&army.troops.len())),
                "An army of the Builder Base has 1 to 8 troops",
            ),
            (farming.army.is_fine(), "That isn't an army"),
            (
                farming.abilities.is_fine(),
                "Abilities are used below 1 to 100 percent, or after 1 to 180 seconds",
            ),
            (
                farming
                    .any_after
                    .is_none_or(|bases| (1..=500).contains(&bases)),
                "It takes any base after 1 to 500",
            ),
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
            (recovery.elsewhere <= 720, "It waits 12 hours at most"),
            (
                self.playing.iter().all(|h| h.from < 1440 && h.to < 1440),
                "A day has 24 hours",
            ),
            (
                self.playing.iter().all(|h| !h.days.is_empty()),
                "Playing times need a day",
            ),
            (
                [self.upgrades.walls, builder.upgrades.walls]
                    .iter()
                    .all(|walls| walls.gold || walls.elixir),
                "Walls cost gold or elixir",
            ),
            (
                self.upgrades.reserved.max(builder.upgrades.reserved) <= 6,
                "Up to 6 builders can be reserved",
            ),
            (
                self.upgrades
                    .heroes
                    .is_none_or(|most| (1..=6).contains(&most)),
                "1 to 6 heroes can be upgraded at once",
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
        Self { elsewhere: 15 }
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
            army: None,
            script: None,
            upgrades: Upgrades::default(),
            keep: Keep::default(),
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
            reserved: 0,
            heroes: None,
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
}
