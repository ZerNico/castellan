//! Which bases are attacked, how, and when an attack ends.

use coc_vision::Loot;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Which bases to attack, and how. `None` doesn't matter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    pub on: bool,
    /// Whether one of the conditions for loot and collectors is enough. Otherwise it's all of them.
    /// The Town Hall always has to fit.
    pub any: bool,
    /// The least loot.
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

impl Default for Rule {
    fn default() -> Self {
        Self {
            name: "Enough loot".into(),
            on: true,
            any: false,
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
    /// The same for a base with any loot.
    pub fn for_any(&self) -> Self {
        Self {
            gold: None,
            elixir: None,
            gold_and_elixir: None,
            dark_elixir: None,
            full_collectors: None,
            half_full_collectors: None,
            ..self.clone()
        }
    }

    /// Whether a base with this loot can fit, which can be told right away. If that's not enough
    /// yet, its collectors can still be.
    pub fn may_fit(&self, loot: &Loot, full: Full) -> bool {
        let collectors = self.full_collectors.or(self.half_full_collectors);
        let later = self.any && collectors.is_some();
        self.on && (later || self.is_enough(loot, full) != Some(false))
    }

    /// Whether the loot is enough, or `None` if it doesn't matter. What's full doesn't count, and
    /// its minimum doesn't matter. If all that's asked for is full it counts anyway, because no
    /// base would ever fit.
    fn is_enough(&self, loot: &Loot, full: Full) -> Option<bool> {
        let room = |has: u32, full: bool| (!full).then_some(has);
        let gold = room(loot.gold, full.gold);
        let elixir = room(loot.elixir, full.elixir);
        let dark_elixir = room(loot.dark_elixir.unwrap_or(0), full.dark_elixir);
        let both = match (gold, elixir) {
            (None, None) => None,
            (gold, elixir) => Some(gold.unwrap_or(0).saturating_add(elixir.unwrap_or(0))),
        };
        let asked = [
            (self.gold, gold),
            (self.elixir, elixir),
            (self.gold_and_elixir, both),
            (self.dark_elixir, dark_elixir),
        ];
        let mut asked = asked
            .into_iter()
            .filter(|(least, _)| least.is_some())
            .peekable();
        asked.peek()?;
        let counts: Vec<bool> = asked
            .filter_map(|(least, has)| Some(has? >= least?))
            .collect();
        if counts.is_empty() {
            return self.is_enough(loot, Full::default());
        }
        self.combined(&counts)
    }

    /// All of them or any, or `None` if there are none.
    fn combined(&self, fit: &[bool]) -> Option<bool> {
        let all = if self.any {
            fit.contains(&true)
        } else {
            !fit.contains(&false)
        };
        (!fit.is_empty()).then_some(all)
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
    /// From how full each storage is, from 0 to 1.
    pub fn of(fills: &[f64]) -> Self {
        let full = |storage: usize| fills.get(storage).is_some_and(|fill| *fill >= 1.0);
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
    /// Whether a base really fits, once it's read, which takes longer.
    pub fn fits(&self, base: &Scouted, loot: &Loot, full: Full) -> bool {
        // The game only shows a few steps, 65 is more than half.
        let enough = |(least, fill): (Option<u32>, u32)| {
            let count = base.collectors.iter().filter(|f| **f >= fill).count();
            Some(count >= least? as usize)
        };
        let collectors = [(self.full_collectors, 100), (self.half_full_collectors, 65)];
        let collectors = collectors.into_iter().filter_map(enough);
        let hall = |limit: Option<u32>, does: fn(u32, u32) -> bool| {
            limit.is_none_or(|limit| base.town_hall.is_some_and(|hall| does(hall, limit)))
        };
        let fit: Vec<bool> = self
            .is_enough(loot, full)
            .into_iter()
            .chain(collectors)
            .collect();
        self.on
            && hall(self.town_hall, |hall, most| hall <= most)
            && hall(self.town_hall_from, |hall, least| hall >= least)
            && self.combined(&fit) != Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RICH: Loot = Loot {
        gold: 9_000_000,
        elixir: 9_000_000,
        dark_elixir: Some(90_000),
    };

    /// Whether a base itself fits, whatever its loot.
    fn fits(rule: &Rule, base: &Scouted) -> bool {
        rule.fits(base, &RICH, Full::default())
    }

    #[test]
    fn any_base_still_needs_its_town_hall() {
        let rule = Rule {
            gold: Some(500),
            full_collectors: Some(3),
            town_hall: Some(9),
            ..Rule::default()
        };
        let any = rule.for_any();
        let poor = Loot {
            gold: 0,
            elixir: 0,
            dark_elixir: None,
        };
        let base = |hall| Scouted {
            collectors: Vec::new(),
            town_hall: Some(hall),
        };
        assert!(any.may_fit(&poor, Full::default()));
        assert!(fits(&any, &base(9)) && !fits(&any, &base(10)));
        let off = Rule { on: false, ..rule };
        assert!(!off.for_any().may_fit(&poor, Full::default()));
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
        assert!(rule.may_fit(&loot(100, 0, Some(5)), none));
        assert!(!rule.may_fit(&loot(99, 900, Some(5)), none));
        assert!(!rule.may_fit(&loot(100, 0, None), none));
        let off = Rule { on: false, ..rule };
        assert!(!off.may_fit(&loot(100, 0, Some(5)), none));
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
        let fits = |rule: Rule| {
            (
                rule.may_fit(&loot, Full::default()),
                rule.may_fit(&loot, gold),
            )
        };
        assert_eq!(fits(rule(None, None, Some(100))), (true, false));
        assert_eq!(fits(rule(None, None, Some(40))), (true, true));
        // Only elixir matters then.
        assert_eq!(fits(rule(Some(1000), Some(40), None)), (false, true));
        // Otherwise it would search forever.
        assert_eq!(fits(rule(Some(100), None, None)), (true, true));
        assert_eq!(fits(rule(Some(1000), None, None)), (false, false));
        let both = Full {
            elixir: true,
            ..gold
        };
        assert!(Rule::default().may_fit(&Loot { gold: 9000, ..loot }, both));
        assert!(!Rule::default().may_fit(&loot, both));
        assert_eq!(fits(rule(None, None, None)), (true, true));

        assert_eq!(Full::of(&[1.0, 0.4]), gold);
        assert_eq!(Full::of(&[1.0, 1.0]), both);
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
        assert!(fits(&rule, &base(&[100, 65, 65, 0], None)));
        assert!(!fits(&rule, &base(&[65, 65, 65], None)));
        assert!(!fits(&rule, &base(&[100, 100, 30], None)));
        assert!(fits(&Rule::default(), &base(&[], None)));
        let low = Rule {
            town_hall: Some(9),
            ..Rule::default()
        };
        assert!(fits(&low, &base(&[], Some(9))));
        assert!(!fits(&low, &base(&[], Some(10))));
        assert!(!fits(&low, &base(&[], None)));
        let between = Rule {
            town_hall_from: Some(8),
            ..low
        };
        assert!(fits(&between, &base(&[], Some(8))));
        assert!(!fits(&between, &base(&[], Some(7))));
        assert!(!fits(&between, &base(&[], None)));
    }

    #[test]
    fn one_of_several_can_be_enough() {
        let rule = Rule {
            any: true,
            gold_and_elixir: None,
            gold: Some(500),
            dark_elixir: Some(50),
            town_hall: Some(13),
            ..Rule::default()
        };
        let none = Full::default();
        let loot = |gold, dark| Loot {
            gold,
            elixir: 0,
            dark_elixir: Some(dark),
        };
        let base = |collectors: &[u32], hall| Scouted {
            collectors: collectors.to_vec(),
            town_hall: Some(hall),
        };
        assert!(rule.may_fit(&loot(500, 0), none) && rule.may_fit(&loot(0, 50), none));
        assert!(!rule.may_fit(&loot(499, 49), none));
        // The Town Hall isn't one of them.
        assert!(rule.fits(&base(&[], 13), &loot(500, 0), none));
        assert!(!rule.fits(&base(&[], 14), &loot(500, 0), none));
        // Gold that doesn't fit into the storages isn't enough.
        let gold = Full { gold: true, ..none };
        assert!(!rule.may_fit(&loot(900, 0), gold) && rule.may_fit(&loot(0, 50), gold));
        // Collectors are only known once the base is read.
        let or_dead = Rule {
            full_collectors: Some(2),
            ..rule
        };
        assert!(or_dead.may_fit(&loot(0, 0), none));
        assert!(or_dead.fits(&base(&[100, 100], 9), &loot(0, 0), none));
        assert!(!or_dead.fits(&base(&[100, 65], 9), &loot(0, 0), none));
        assert!(or_dead.fits(&base(&[0], 9), &loot(500, 0), none));
    }
}
