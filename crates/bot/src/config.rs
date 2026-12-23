//! What the user can choose. Everything has a default, and a file only needs
//! what's different.

use coc_vision::Loot;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub farming: Farming,
    pub collect: Collect,
    pub upgrades: Upgrades,
    pub super_troops: SuperTroops,
    pub obstacles: Obstacles,
    pub builder: Builder,
    /// When it plays. Always if there are none.
    pub playing: Vec<Hours>,
    pub recovery: Recovery,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Farming {
    pub on: bool,
    /// A base is attacked by the first one it fits.
    pub rules: Vec<Rule>,
    /// Which of the armies saved in the game to attack with, counted from 1.
    /// `None` takes the one that's set.
    #[schema(minimum = 1)]
    pub army: Option<u32>,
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
    /// Whether to stop attacking while all storages are full.
    pub pause_when_full: bool,
    /// Seconds to rest at home after an attack, at least and at most.
    pub rest: Range,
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
    /// The highest Town Hall. One that can't be read doesn't fit.
    pub town_hall: Option<u32>,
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
    /// But not before this damage. 50 is a star.
    pub not_before: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub from: u32,
    pub to: u32,
}

/// A part of the day, in minutes after midnight. It can go past midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Hours {
    #[schema(maximum = 1439)]
    pub from: u32,
    #[schema(maximum = 1439)]
    pub to: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Collect {
    /// From mines, collectors, drills and the loot cart.
    pub on: bool,
    /// What the shop gives away for free.
    pub gifts: bool,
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
    /// How many battles in each visit. The star bonus takes two or three.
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
    /// Whether walls are upgraded, once nothing else can be.
    pub walls: bool,
    /// Whether buildings that aren't there yet are placed, too. The game picks
    /// the place. New walls only if the Town Hall may be upgraded, which needs them.
    pub new_buildings: bool,
    /// Whether the Town Hall may be upgraded, which makes stronger bases come up.
    pub town_hall: bool,
    /// Troops, spells and sieges.
    pub research: Choice,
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

impl Default for Farming {
    fn default() -> Self {
        Self {
            on: true,
            rules: vec![Rule::default()],
            army: None,
            first: Vec::new(),
            spells: true,
            find_units: true,
            ability_health: Some(50),
            pause_when_full: true,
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
            not_before: None,
        }
    }
}

impl Rule {
    /// Whether the loot is enough, which can be told right away.
    pub fn fits(&self, loot: &Loot) -> bool {
        let enough = |least: Option<u32>, has: u32| least.is_none_or(|least| has >= least);
        self.on
            && enough(self.gold, loot.gold)
            && enough(self.elixir, loot.elixir)
            && enough(self.gold_and_elixir, loot.gold.saturating_add(loot.elixir))
            && enough(self.dark_elixir, loot.dark_elixir.unwrap_or(0))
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
        let hall = self
            .town_hall
            .is_none_or(|most| base.town_hall.is_some_and(|h| h <= most));
        hall && enough(self.full_collectors, 100) && enough(self.half_full_collectors, 65)
    }
}

impl Config {
    /// Whether it plays at a minute of the day.
    pub fn plays_at(&self, minute: u32) -> bool {
        let within = |hours: &Hours| match hours.from <= hours.to {
            true => (hours.from..hours.to).contains(&minute),
            false => minute >= hours.from || minute < hours.to,
        };
        self.playing.is_empty() || self.playing.iter().any(within)
    }
}

impl Default for Collect {
    fn default() -> Self {
        Self {
            on: true,
            gifts: true,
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
            battles: 3,
            script: None,
            upgrades: Upgrades::default(),
        }
    }
}

impl Default for Upgrades {
    fn default() -> Self {
        Self {
            buildings: Choice::default(),
            walls: false,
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
        assert!(rule.fits(&loot(100, 0, Some(5))));
        assert!(!rule.fits(&loot(99, 900, Some(5))));
        assert!(!rule.fits(&loot(100, 0, None)));
        let off = Rule { on: false, ..rule };
        assert!(!off.fits(&loot(100, 0, Some(5))));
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
    }

    #[test]
    fn hours_can_go_past_midnight() {
        let mut config = Config::default();
        assert!(config.plays_at(0));
        config.playing = vec![Hours { from: 480, to: 720 }, Hours { from: 1320, to: 60 }];
        let plays = [0, 59, 60, 479, 480, 719, 720, 1319, 1320, 1439].map(|m| config.plays_at(m));
        assert_eq!(
            plays,
            [
                true, true, false, false, true, true, false, false, true, true
            ]
        );
    }
}
