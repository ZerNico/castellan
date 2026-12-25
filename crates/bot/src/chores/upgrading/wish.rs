//! What the user wants to upgrade, and in which order.

use coc_vision::Resource;
use coc_vision::screens::battle::Stored;
use coc_vision::screens::upgrades::{CRAFTING, List, Offer};

use crate::chores::Still;
use crate::config::{Choice, Full, Keep, Upgrades, Walls};

/// What the game calls them.
pub const WALL: &str = "Wall";

/// What the user wants from a list.
#[derive(Clone, Copy)]
pub struct Wanted<'a> {
    pub list: List,
    pub choice: &'a Choice,
    pub settings: &'a Upgrades,
    pub keep: Keep,
    /// Whether it's only about walls, after everything else took what it needs.
    pub only_walls: bool,
    pub still: Still<'a>,
}

/// The same with what there is to pay it.
pub struct Wish<'a> {
    pub wanted: Wanted<'a>,
    /// `None` if it can't be read in the Builder Base. Then a price's color tells.
    pub stored: Option<Stored>,
    pub full: Full,
    /// How many builders or laboratories are free, once that's known.
    pub free: Option<u32>,
    /// What the user put first but is too expensive yet. See `save`.
    pub saving: Vec<Saving>,
    /// Every hero's name, and how many of them are upgraded now, as far as that's known.
    pub heroes: Vec<String>,
    pub resting: u32,
    /// What other lists save for.
    pub others: Vec<Saving>,
}

/// Something that comes before others, which leave the resource it costs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saving {
    pub name: String,
    pub price: u32,
    pub resource: Resource,
    rank: usize,
}

const HALLS: [&str; 2] = ["Town Hall", "Builder Hall"];
/// New ones cost gems.
const FOR_GEMS: &str = "Builder's Hut";

impl<'a> Wish<'a> {
    pub fn new(wanted: Wanted<'a>) -> Self {
        Self {
            wanted,
            stored: None,
            full: Full::default(),
            free: None,
            saving: Vec::new(),
            heroes: Vec::new(),
            resting: 0,
            others: Vec::new(),
        }
    }

    /// Saves for those of a list that the user put first. Not with a full storage: more
    /// doesn't fit, so it would wait forever.
    pub fn save<'b>(&mut self, offers: impl Iterator<Item = &'b Offer>) {
        self.saving.clear();
        let one = |offer: &Offer| {
            let rank = self.wanted_rank(offer)?;
            let waits = rank < self.wanted.choice.first.len()
                && !self.affordable(offer)
                && !self.is_full(offer.resource);
            waits.then(|| Saving {
                name: offer.name.clone(),
                price: offer.price,
                resource: offer.resource,
                rank,
            })
        };
        self.saving = offers.filter_map(one).collect();
        self.saving.sort_by_key(|one| one.rank);
    }

    fn is_full(&self, resource: Resource) -> bool {
        match resource {
            Resource::Gold | Resource::BuilderGold => self.full.gold,
            Resource::Elixir | Resource::BuilderElixir => self.full.elixir,
            Resource::DarkElixir => self.full.dark_elixir,
            _ => false,
        }
    }

    /// Whether nothing that comes before an upgrade needs what it would cost.
    fn is_spare(&self, offer: &Offer, resource: Resource) -> bool {
        let rank = self.wanted_rank(offer);
        // The Town Hall needs new buildings before it can be upgraded at all.
        let needs = |one: &Saving| offer.new && HALLS.contains(&one.name.as_str());
        let before = |one: &Saving| {
            one.resource == resource && rank.is_none_or(|r| one.rank < r) && !needs(one)
        };
        // What the user put first in one list doesn't wait for what's first in another.
        let is_first = rank.is_some_and(|rank| rank < self.wanted.choice.first.len());
        let other = |one: &Saving| one.resource == resource && !needs(one);
        !self.saving.iter().any(before) && (is_first || !self.others.iter().any(other))
    }

    /// How early an upgrade comes, or `None` if it shouldn't or can't be paid.
    pub fn rank(&self, offer: &Offer) -> Option<usize> {
        self.wanted_rank(offer).filter(|_| self.affordable(offer))
    }

    /// The same whatever it costs. Gems are never spent.
    fn wanted_rank(&self, offer: &Offer) -> Option<usize> {
        let Wanted {
            list,
            choice,
            settings,
            ..
        } = self.wanted;
        let name = offer.name.as_str();
        let first = choice.first.iter().position(|first| first == name);
        let is_wall = name == WALL && !offer.new;
        let allowed = match (name, offer.new) {
            // They're put wherever there's room, so only if the Town Hall needs them.
            (WALL, true) => settings.town_hall && settings.new_buildings,
            (WALL, false) => settings.walls.on,
            ("Town Hall" | "Builder Hall", _) => settings.town_hall,
            // What's crafted is gone after some weeks.
            (CRAFTING, _) => first.is_some(),
            (_, true) => settings.new_buildings,
            (_, false) => !offer.spare || first.is_some(),
        };
        // Without the rest it's only walls.
        let allowed = allowed && (choice.on || is_wall) && (is_wall || !self.wanted.only_walls);
        let wanted = allowed
            && (is_wall || !choice.never.contains(&offer.name))
            && offer.resource != Resource::Gems
            // They only cost gems, whatever the picture beside the price looks like.
            && !(offer.new && name == FOR_GEMS);
        // New ones are worth most, and the Town Hall needs them all. Walls take what's
        // left.
        let rest = match (name, offer.new) {
            (_, true) => 0,
            (WALL, false) => 2,
            (_, false) => 1,
        } + choice.first.len();
        // Enough of them have to stay for attacks.
        let most = settings.heroes.unwrap_or(u32::MAX);
        if self.resting >= most && self.heroes.contains(&offer.name) {
            return None;
        }
        // The last builders are for what's more important.
        let scarce = self.free.is_some_and(|free| free <= settings.reserved);
        let builders = matches!(list, List::Buildings | List::BuilderBuildings);
        if builders && scarce && first.is_none() && !offer.new && !is_wall {
            return None;
        }
        wanted.then(|| first.unwrap_or(rest))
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

    /// Whether there's enough to pay it, also if that changed since it was seen, and nothing
    /// more important needs it.
    pub fn affordable(&self, offer: &Offer) -> bool {
        if offer.name == WALL && !offer.new {
            return !self.wall_resources(offer).is_empty();
        }
        let enough = match self.left(offer.resource) {
            Some(left) => offer.price <= left,
            None => offer.affordable,
        };
        enough && self.is_spare(offer, offer.resource)
    }

    /// What a wall can be paid with, first what there's more of.
    pub fn wall_resources(&self, offer: &Offer) -> Vec<Resource> {
        let Walls { gold, elixir, .. } = self.wanted.settings.walls;
        let allowed = |resource| {
            let chosen = match resource {
                Resource::Gold | Resource::BuilderGold => gold,
                Resource::Elixir | Resource::BuilderElixir => elixir,
                _ => false,
            };
            chosen && self.is_spare(offer, resource)
        };
        if self.stored.is_none() || self.wanted.list.is_builder() {
            let enough = |one: &Resource| self.left(*one).is_none_or(|left| offer.price <= left);
            let one = Some(offer.resource).filter(|one| offer.affordable && allowed(*one));
            let one = one.filter(enough);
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
            Resource::Gold | Resource::BuilderGold => (stored.gold, keep.gold),
            Resource::Elixir | Resource::BuilderElixir => (stored.elixir, keep.elixir),
            Resource::DarkElixir => (stored.dark_elixir.unwrap_or(0), keep.dark_elixir),
            _ => return None,
        };
        Some(has.saturating_sub(keep))
    }

    /// Notes that something was paid.
    pub fn spend(&mut self, resource: Resource, price: u32) {
        match resource {
            Resource::Gold | Resource::BuilderGold => self.full.gold = false,
            Resource::Elixir | Resource::BuilderElixir => self.full.elixir = false,
            Resource::DarkElixir => self.full.dark_elixir = false,
            _ => {}
        }
        let Some(stored) = &mut self.stored else {
            return;
        };
        let has = match resource {
            Resource::Gold | Resource::BuilderGold => &mut stored.gold,
            Resource::Elixir | Resource::BuilderElixir => &mut stored.elixir,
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

    /// Some that's switched on.
    pub fn on() -> Choice {
        Choice {
            on: true,
            ..Choice::default()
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
            only_walls: false,
            still: &|| true,
        };
        let stored = stored.map(|(gold, elixir)| Stored {
            gold,
            elixir,
            dark_elixir: None,
        });
        Wish {
            stored,
            ..Wish::new(wanted)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::samples::{offer, on, wish};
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
        let choice = on();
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
        let (settings, choice) = (Upgrades::default(), on());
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
        let choice = on();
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
                ..on()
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
        let choice = on();
        let mut ore = wish(&settings, &choice, None);
        ore.wanted.list = List::Equipment;
        assert_eq!(ore.possible(Some(&offer("Rage Vial"))), 0);
    }

    #[test]
    fn saves_for_whats_first() {
        let settings = Upgrades {
            town_hall: true,
            walls: Walls {
                on: true,
                ..Walls::default()
            },
            ..Upgrades::default()
        };
        let choice = Choice {
            first: vec!["Laboratory".into(), "Town Hall".into()],
            ..on()
        };
        let hall = Offer {
            price: 9000,
            ..offer("Town Hall")
        };
        let mut wish = wish(&settings, &choice, Some((5000, 5000)));
        wish.save([&hall, &offer("Cannon")].into_iter());
        assert_eq!(wish.saving.len(), 1);
        assert_eq!(wish.rank(&offer("Cannon")), None);
        // Something before it, something for elixir, and walls that take elixir.
        assert_eq!(wish.rank(&offer("Laboratory")), Some(0));
        let elixir = Offer {
            resource: Resource::Elixir,
            ..offer("Barracks")
        };
        assert!(wish.rank(&elixir).is_some());
        assert_eq!(wish.wall_resources(&offer(WALL)), [Resource::Elixir]);
        // It doesn't fit into a full storage, until something was paid from it.
        wish.full.gold = true;
        wish.save([&hall].into_iter());
        assert!(wish.rank(&offer("Cannon")).is_some());
        wish.spend(Resource::Gold, 300);
        wish.save([&hall].into_iter());
        assert_eq!(wish.rank(&offer("Cannon")), None);
        // What the user doesn't want isn't waited for, and neither is what's not first.
        let choice = on();
        let mut wish = super::samples::wish(&settings, &choice, Some((5000, 0)));
        wish.save([&hall].into_iter());
        assert!(wish.saving.is_empty());
    }

    #[test]
    fn whats_paid_is_gone() {
        let (settings, choice) = (Upgrades::default(), on());
        let mut wish = wish(&settings, &choice, Some((900, 300)));
        wish.spend(Resource::Gold, 500);
        assert_eq!(wish.left(Resource::Gold), Some(300));
        assert_eq!(wish.left(Resource::Elixir), Some(300));
    }

    #[test]
    fn some_heroes_stay_for_attacks() {
        let settings = Upgrades {
            heroes: Some(1),
            ..Upgrades::default()
        };
        let choice = Choice {
            first: vec!["Archer Queen".into()],
            ..on()
        };
        let mut wish = wish(&settings, &choice, None);
        wish.heroes = vec!["Archer Queen".into()];
        assert_eq!(wish.rank(&offer("Archer Queen")), Some(0));
        wish.resting = 1;
        assert_eq!(wish.rank(&offer("Archer Queen")), None);
        assert!(wish.rank(&offer("Cannon")).is_some());
    }

    #[test]
    fn some_builders_stay_free_and_walls_can_go_alone() {
        let settings = Upgrades {
            reserved: 1,
            walls: Walls {
                on: true,
                ..Walls::default()
            },
            ..Upgrades::default()
        };
        let choice = Choice {
            first: vec!["Laboratory".into()],
            ..on()
        };
        let can = |choice: &Choice, free, name| {
            let mut wish = super::samples::wish(&settings, choice, Some((5000, 5000)));
            wish.free = Some(free);
            wish.rank(&offer(name)).is_some()
        };
        assert!(can(&choice, 2, "Cannon") && !can(&choice, 1, "Cannon"));
        assert!(can(&choice, 1, "Laboratory") && can(&choice, 1, "Wall"));
        let off = Choice {
            on: false,
            ..choice
        };
        assert!(can(&off, 2, "Wall"));
        assert!(!can(&off, 2, "Cannon") && !can(&off, 2, "Laboratory"));
    }

    #[test]
    fn the_builder_base_keeps_some_too() {
        let (settings, choice) = (Upgrades::default(), on());
        let mut wish = wish(&settings, &choice, Some((1000, 1000)));
        wish.wanted.list = List::BuilderBuildings;
        let costs = |price, resource| Offer {
            price,
            resource,
            ..offer("Cannon")
        };
        // 100 gold stay, see `samples`.
        assert!(wish.affordable(&costs(900, Resource::BuilderGold)));
        assert!(!wish.affordable(&costs(901, Resource::BuilderGold)));
        assert!(wish.affordable(&costs(1000, Resource::BuilderElixir)));
        wish.spend(Resource::BuilderGold, 500);
        assert!(!wish.affordable(&costs(401, Resource::BuilderGold)));
        // If it can't be read, the price's color tells.
        wish.stored = None;
        assert!(wish.affordable(&costs(901, Resource::BuilderGold)));
    }
}
