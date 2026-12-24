//! What the user wants to upgrade, and in which order.

use coc_vision::Resource;
use coc_vision::screens::battle::Stored;
use coc_vision::screens::upgrades::{List, Offer};

use crate::config::{Choice, Keep, Upgrades, Walls};

/// What the game calls them.
pub const WALL: &str = "Wall";

/// What the user wants from a list.
#[derive(Clone, Copy)]
pub struct Wanted<'a> {
    pub list: List,
    pub choice: &'a Choice,
    pub settings: &'a Upgrades,
    pub keep: Keep,
}

/// The same with what there is to pay it.
pub struct Wish<'a> {
    pub wanted: Wanted<'a>,
    /// `None` in the Builder Base, where it isn't read.
    pub stored: Option<Stored>,
}

impl Wish<'_> {
    /// How early an upgrade comes, or `None` if it shouldn't. Gems are never spent.
    pub fn rank(&self, offer: &Offer) -> Option<usize> {
        let Wanted {
            choice, settings, ..
        } = self.wanted;
        let name = offer.name.as_str();
        let first = choice.first.iter().position(|first| first == name);
        let allowed = match (name, offer.new) {
            // They're put wherever there's room, so only if the Town Hall needs them.
            (WALL, true) => settings.town_hall && settings.new_buildings,
            (WALL, false) => settings.walls.on,
            ("Town Hall" | "Builder Hall", _) => settings.town_hall,
            (_, true) => settings.new_buildings,
            (_, false) => !offer.spare || first.is_some(),
        };
        let wanted = allowed && !choice.never.contains(&offer.name);
        let possible = self.affordable(offer) && offer.resource != Resource::Gems;
        // New ones are worth most, and the Town Hall needs them all. Walls take what's
        // left.
        let rest = match (name, offer.new) {
            (_, true) => 0,
            (WALL, false) => 2,
            (_, false) => 1,
        } + choice.first.len();
        (wanted && possible).then(|| first.unwrap_or(rest))
    }

    /// How early anything further down can come. New buildings are at the top of a list,
    /// after a few the game suggests. Of equipment the cheapest goes first, which can be
    /// anywhere.
    pub fn possible(&self, last: Option<&Offer>) -> usize {
        if self.wanted.list == List::Equipment {
            return 0;
        }
        let ordinary = last.is_some_and(|offer| !offer.new);
        usize::from(self.wanted.choice.first.is_empty() && ordinary)
    }

    /// Whether there's enough to pay it, also if that changed since it was seen.
    pub fn affordable(&self, offer: &Offer) -> bool {
        if offer.name == WALL && !offer.new {
            return !self.wall_resources(offer).is_empty();
        }
        match self.left(offer.resource) {
            Some(left) => offer.price <= left,
            None => offer.affordable,
        }
    }

    /// What a wall can be paid with, first what there's more of.
    pub fn wall_resources(&self, offer: &Offer) -> Vec<Resource> {
        let Walls { gold, elixir, .. } = self.wanted.settings.walls;
        let allowed = |resource| match resource {
            Resource::Gold | Resource::BuilderGold => gold,
            Resource::Elixir | Resource::BuilderElixir => elixir,
            _ => false,
        };
        if self.stored.is_none() {
            let one = Some(offer.resource).filter(|one| offer.affordable && allowed(*one));
            return one.into_iter().collect();
        }
        // The list only shows one of them.
        let mut both = vec![Resource::Gold, Resource::Elixir];
        both.retain(|one| allowed(*one) && self.left(*one).is_some_and(|left| offer.price <= left));
        both.sort_by_key(|one| std::cmp::Reverse(self.left(*one)));
        both
    }

    /// How much of something can be spent. `None` if it isn't known.
    pub fn left(&self, resource: Resource) -> Option<u32> {
        let (stored, keep) = (self.stored?, self.wanted.keep);
        let (has, keep) = match resource {
            Resource::Gold => (stored.gold, keep.gold),
            Resource::Elixir => (stored.elixir, keep.elixir),
            Resource::DarkElixir => (stored.dark_elixir.unwrap_or(0), keep.dark_elixir),
            _ => return None,
        };
        Some(has.saturating_sub(keep))
    }

    /// Notes that something was paid.
    pub fn spend(&mut self, resource: Resource, price: u32) {
        let Some(stored) = &mut self.stored else {
            return;
        };
        let has = match resource {
            Resource::Gold => &mut stored.gold,
            Resource::Elixir => &mut stored.elixir,
            Resource::DarkElixir => match &mut stored.dark_elixir {
                Some(has) => has,
                None => return,
            },
            _ => return,
        };
        *has = has.saturating_sub(price);
    }
}

/// For the tests here and next to it.
#[cfg(test)]
pub mod samples {
    use super::*;

    pub fn offer(name: &str) -> Offer {
        Offer {
            name: name.into(),
            price: 300,
            resource: Resource::Gold,
            new: false,
            spare: false,
            affordable: true,
            at: (0.0, 0.0),
        }
    }

    pub fn wish<'a>(
        settings: &'a Upgrades,
        choice: &'a Choice,
        stored: Option<(u32, u32)>,
    ) -> Wish<'a> {
        let wanted = Wanted {
            list: List::Buildings,
            choice,
            settings,
            keep: Keep {
                gold: 100,
                ..Keep::default()
            },
        };
        let stored = stored.map(|(gold, elixir)| Stored {
            gold,
            elixir,
            dark_elixir: None,
        });
        Wish { wanted, stored }
    }
}

#[cfg(test)]
mod tests {
    use super::samples::{offer, wish};
    use super::*;

    fn rank(settings: &Upgrades, choice: &Choice, offer: &Offer) -> Option<usize> {
        wish(settings, choice, None).rank(offer)
    }

    fn rank_of(offer: &Offer) -> Option<usize> {
        let choice = Choice {
            on: true,
            first: vec!["Laboratory".into(), "Cannon".into()],
            never: vec!["Mortar".into()],
        };
        let settings = Upgrades {
            walls: Walls {
                on: true,
                ..Walls::default()
            },
            ..Upgrades::default()
        };
        rank(&settings, &choice, offer)
    }

    #[test]
    fn some_go_first_and_some_never() {
        assert_eq!(rank_of(&offer("Laboratory")), Some(0));
        assert_eq!(rank_of(&offer("Cannon")), Some(1));
        assert_eq!(rank_of(&offer("Archer Tower")), Some(3));
        assert_eq!(rank_of(&offer("Mortar")), None);
        assert_eq!(rank_of(&offer("Town Hall")), None);
    }

    #[test]
    fn new_buildings_are_placed_but_walls_arent() {
        let new = |name| Offer {
            new: true,
            ..offer(name)
        };
        assert_eq!(rank_of(&new("Cannon")), Some(1));
        assert_eq!(rank_of(&new("Wall")), None);
        // The Town Hall can't be upgraded without all of them.
        let settings = Upgrades {
            town_hall: true,
            ..Upgrades::default()
        };
        let choice = Choice::default();
        assert_eq!(rank(&settings, &choice, &new("Wall")), Some(0));
        assert_eq!(rank_of(&new("Mortar 2")), Some(2));
        assert_eq!(rank_of(&offer("Wall")), Some(4));
    }

    #[test]
    fn gems_are_never_spent() {
        let mut hut = offer("Builder's Hut");
        assert!(rank_of(&hut).is_some());
        hut.resource = Resource::Gems;
        assert_eq!(rank_of(&hut), None);
        hut.resource = Resource::Gold;
        hut.affordable = false;
        assert_eq!(rank_of(&hut), None);
    }

    #[test]
    fn leaves_what_should_be_kept() {
        let (settings, choice) = (Upgrades::default(), Choice::default());
        let can =
            |gold, offer: Offer| wish(&settings, &choice, Some((gold, 300))).affordable(&offer);
        assert!(can(400, offer("Cannon")) && !can(399, offer("Cannon")));
        let elixir = Offer {
            resource: Resource::Elixir,
            ..offer("Barracks")
        };
        assert!(can(0, elixir));
    }

    #[test]
    fn walls_take_what_theres_more_of() {
        let choice = Choice::default();
        let with = |walls: Walls, gold, elixir| {
            let settings = Upgrades {
                walls,
                ..Upgrades::default()
            };
            wish(&settings, &choice, Some((gold, elixir))).wall_resources(&offer(WALL))
        };
        let both = Walls::default();
        assert_eq!(with(both, 900, 500), [Resource::Gold, Resource::Elixir]);
        assert_eq!(with(both, 500, 900), [Resource::Elixir, Resource::Gold]);
        assert_eq!(with(both, 399, 300), [Resource::Elixir]);
        let gold = Walls {
            elixir: false,
            ..both
        };
        assert_eq!(with(gold, 399, 300), []);
    }

    #[test]
    fn reads_on_only_if_something_better_can_follow() {
        let settings = Upgrades::default();
        let possible = |first: &[&str], new| {
            let choice = Choice {
                first: first.iter().map(|name| name.to_string()).collect(),
                ..Choice::default()
            };
            let wish = wish(&settings, &choice, None);
            let last = Offer {
                new,
                ..offer("Cannon")
            };
            wish.possible(Some(&last))
        };
        assert_eq!(possible(&[], true), 0);
        assert_eq!(possible(&[], false), 1);
        assert_eq!(possible(&["Town Hall"], false), 0);
        // The cheapest equipment can be the last.
        let choice = Choice::default();
        let mut ore = wish(&settings, &choice, None);
        ore.wanted.list = List::Equipment;
        assert_eq!(ore.possible(Some(&offer("Rage Vial"))), 0);
    }

    #[test]
    fn whats_paid_is_gone() {
        let (settings, choice) = (Upgrades::default(), Choice::default());
        let mut wish = wish(&settings, &choice, Some((900, 300)));
        wish.spend(Resource::Gold, 500);
        assert_eq!(wish.left(Resource::Gold), Some(300));
        assert_eq!(wish.left(Resource::Elixir), Some(300));
    }
}
