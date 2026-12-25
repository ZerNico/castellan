//! What to do once something is reached, like full storages or enough attacks for a day.

use coc_vision::Stored;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Holds if everything that's set is reached. With nothing set it never does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Limit {
    pub on: bool,
    /// All storages are full.
    pub full: bool,
    /// The village has at least this.
    pub gold: Option<u32>,
    pub elixir: Option<u32>,
    pub dark_elixir: Option<u32>,
    /// All builders are busy.
    pub builders_busy: bool,
    /// All stars of the star bonus are won.
    pub star_bonus: bool,
    /// Attacks since midnight, not those in the Builder Base.
    pub attacks: Option<u32>,
    /// Gold and elixir from them.
    pub gained: Option<u32>,
    pub action: Action,
}

/// From the mildest to the strictest, which wins if several hold.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema,
)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Only looks after the village, and looks again every few minutes.
    #[default]
    DontAttack,
    /// Another account plays, or the game is closed.
    Break {
        #[schema(minimum = 5, maximum = 1440)]
        minutes: u32,
    },
    /// The same until midnight.
    Tomorrow,
    /// Until the bot is started again.
    Stop,
}

/// What was done since midnight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Today {
    pub attacks: u32,
    pub gained: u32,
}

/// What limits look at. `None` is what can't be read, which reaches nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Standing {
    pub full: bool,
    pub stored: Option<Stored>,
    pub free_builders: Option<u32>,
    /// Won stars of the star bonus.
    pub stars: Option<u32>,
    pub today: Today,
}

impl Limit {
    /// What's reached, in words, if all of it is.
    fn reached(&self, now: &Standing) -> Option<String> {
        let stored = |least: Option<u32>, has: fn(&Stored) -> Option<u32>, what: &str| {
            least.map(|least| {
                let has = now.stored.as_ref().and_then(has);
                (
                    has.is_some_and(|has| has >= least),
                    format!("{least} {what} in the storages"),
                )
            })
        };
        let today = |least: Option<u32>, has: u32, what: &str| {
            least.map(|least| (has >= least, format!("{least} {what} today")))
        };
        let parts = [
            self.full
                .then(|| (now.full, "all storages are full".into())),
            stored(self.gold, |s| Some(s.gold), "gold"),
            stored(self.elixir, |s| Some(s.elixir), "elixir"),
            stored(self.dark_elixir, |s| s.dark_elixir, "dark elixir"),
            self.builders_busy
                .then(|| (now.free_builders == Some(0), "all builders are busy".into())),
            self.star_bonus
                .then(|| (now.stars == Some(5), "the star bonus is done".into())),
            today(self.attacks, now.today.attacks, "attacks"),
            today(self.gained, now.today.gained, "gold and elixir"),
        ];
        let parts: Vec<(bool, String)> = parts.into_iter().flatten().collect();
        if !self.on || parts.is_empty() || !parts.iter().all(|(reached, _)| *reached) {
            return None;
        }
        let parts: Vec<String> = parts.into_iter().map(|(_, what)| what).collect();
        Some(parts.join(", "))
    }
}

/// The strictest limit that's reached, and why.
pub fn strictest<'a>(limits: &'a [Limit], now: &Standing) -> Option<(&'a Limit, String)> {
    let reached = limits
        .iter()
        .filter_map(|limit| Some((limit, limit.reached(now)?)));
    reached.max_by_key(|(limit, _)| limit.action)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing() -> Standing {
        Standing {
            full: false,
            stored: Some(Stored {
                gold: 900,
                elixir: 100,
                dark_elixir: None,
            }),
            free_builders: Some(0),
            stars: Some(5),
            today: Today {
                attacks: 20,
                gained: 5000,
            },
        }
    }

    fn limit(action: Action) -> Limit {
        Limit {
            on: true,
            action,
            ..Limit::default()
        }
    }

    #[test]
    fn everything_has_to_be_reached() {
        let one = Limit {
            gold: Some(900),
            builders_busy: true,
            star_bonus: true,
            ..limit(Action::Stop)
        };
        let why = one.reached(&standing()).unwrap();
        assert_eq!(
            why,
            "900 gold in the storages, all builders are busy, the star bonus is done"
        );
        let both = Limit {
            elixir: Some(101),
            ..one.clone()
        };
        assert_eq!(both.reached(&standing()), None);
        assert_eq!(Limit { on: false, ..one }.reached(&standing()), None);
        assert_eq!(limit(Action::Stop).reached(&standing()), None);
        // The village has none, or it can't be read.
        let dark = Limit {
            dark_elixir: Some(1),
            ..limit(Action::Stop)
        };
        assert_eq!(dark.reached(&standing()), None);
        let blind = Standing::default();
        let busy = Limit {
            builders_busy: true,
            ..limit(Action::Stop)
        };
        assert_eq!(busy.reached(&blind), None);
    }

    #[test]
    fn the_strictest_wins() {
        let after = |attacks, action| Limit {
            attacks: Some(attacks),
            ..limit(action)
        };
        let all = [
            after(10, Action::DontAttack),
            after(20, Action::Break { minutes: 30 }),
            after(21, Action::Stop),
        ];
        let reached = |limits: &[Limit]| {
            strictest(limits, &standing()).map(|(limit, why)| (limit.action, why))
        };
        let why = "20 attacks today".to_string();
        assert_eq!(reached(&all), Some((Action::Break { minutes: 30 }, why)));
        assert_eq!(reached(&all[2..]), None);
    }
}
