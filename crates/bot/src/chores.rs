//! What's done at home between attacks: collecting and upgrading.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::upgrades::{List, Offer};
use coc_vision::{Resource, Word, battle, cart, gray, obstacles, shop, upgrades};
use humantouch::Point;

use crate::config::{Choice, Upgrades};
use crate::record;
use crate::report::{Doing, Event};
use crate::screen::Screen;
use crate::view::View;

/// How many things to tap in one go when looking for obstacles.
const THINGS: usize = 6;
/// How many upgrades to start in one go. More than there are builders, because new
/// walls come one by one and need none for long.
const STARTS: usize = 12;
/// How many free gifts to take in one go. There's rarely more than one.
const GIFTS: usize = 4;
/// How long something the game refused isn't tried again.
const REFUSED: Duration = Duration::from_secs(60 * 60);
/// How long a window may take to open.
const OPENS: Duration = Duration::from_secs(5);
/// Where to drag the list, in units from the right and from the top.
const DRAG: (f64, f64, f64) = (150.0, 500.0, 180.0);
/// The longest list has about this many pages.
const PAGES: usize = 12;

impl Screen {
    /// Reads what's in the storages and tells it.
    pub async fn stored(&mut self) -> Result<(), Error> {
        // The numbers count up after an attack, so two have to agree.
        let mut last = None;
        for _ in 0..6 {
            let frame = self.device.frame().await?;
            let now = self.known.lettering.stored(&frame, &gray(&frame));
            if let Some(stored) = now
                && now == last
            {
                self.report(Event::Stored(stored));
                break;
            }
            last = now;
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        Ok(())
    }

    /// Whether nothing more fits into the storages.
    pub async fn is_full(&mut self) -> Result<bool, Error> {
        self.home().await?;
        Ok(battle::full(&self.device.frame().await?))
    }

    /// Taps every bubble over a mine, collector or drill that isn't red, and
    /// empties the loot cart. How many bubbles.
    pub async fn collect(&mut self) -> Result<usize, Error> {
        self.doing(Doing::Collecting);
        self.home().await?;
        self.zoom_out().await?;
        let frame = self.device.frame().await?;
        let mut found = self.known.bubbles.find(&frame);
        found.retain(|bubble| !bubble.full);
        for bubble in &found {
            let (x, y) = bubble.at;
            self.tap(x as f64, y as f64, 0.03, 0.03).await?;
            self.pause(0.2, 0.7).await;
        }
        if !found.is_empty() {
            self.log(format!("Collected from {}", found.len()));
        }
        if let Some((x, y)) = cart::cart(&frame, &self.known.signs) {
            self.collect_cart(x, y).await?;
        }
        Ok(found.len())
    }

    /// Collects what the loot cart brought back after someone attacked the village.
    async fn collect_cart(&mut self, x: f64, y: f64) -> Result<(), Error> {
        self.tap(x, y, 0.02, 0.02).await?;
        self.pause(0.6, 1.0).await;
        let found = cart::collect(&self.device.frame().await?, &self.known.lettering);
        if let Some((x, y)) = found {
            self.tap(x, y, 0.06, 0.06).await?;
            self.log("Collected from the loot cart");
            self.pause(0.8, 1.5).await;
        }
        Ok(())
    }

    /// Takes what's free in the shop, while its button says that something is. How
    /// many.
    pub async fn take_gifts(&mut self) -> Result<usize, Error> {
        let mut taken = 0;
        while taken < GIFTS {
            self.home().await?;
            let frame = self.device.frame().await?;
            let Some((x, y)) = shop::gift(&frame, &self.known.lettering) else {
                break;
            };
            self.doing(Doing::Collecting);
            self.tap(x, y, 0.05, 0.05).await?;
            let start = Instant::now();
            let found = loop {
                self.pause(0.5, 0.9).await;
                let frame = self.device.frame().await?;
                let found = shop::free(&frame, &self.known.lettering);
                if found.is_some() || start.elapsed() > OPENS {
                    break found;
                }
            };
            let Some((x, y)) = found else {
                self.log("Can't find the free gift in the shop");
                break;
            };
            self.tap(x, y, 0.08, 0.08).await?;
            self.log("Took a free gift");
            taken += 1;
            // The shop closes by itself then.
            self.pause(3.0, 4.0).await;
        }
        self.home().await?;
        Ok(taken)
    }

    /// Removes a few ordinary obstacles, while a builder is free. How many.
    pub async fn clear_obstacles(&mut self) -> Result<usize, Error> {
        self.doing(Doing::Clearing);
        self.home().await?;
        self.zoom_out().await?;
        let mut things = obstacles::things(&self.device.frame().await?);
        let (mut tapped, mut removed) = (0, 0);
        while tapped < THINGS && !things.is_empty() {
            // Any of them, so it isn't always the same that can't be removed.
            let at = self.random(things.len());
            let (x, y) = things.swap_remove(at);
            let free = self.free_builders().await?;
            if free == Some(0) {
                break;
            }
            tapped += 1;
            self.tap(x, y, 0.012, 0.012).await?;
            self.pause(0.6, 1.0).await;
            let frame = self.device.frame().await?;
            let known = &self.known;
            let found = obstacles::removal(&frame, &known.lettering, &known.obstacles);
            if let Some((name, (x, y))) = found {
                self.log(format!("Removing a {name}"));
                self.tap(x, y, 0.06, 0.06).await?;
                self.pause(1.0, 2.0).await;
                removed += 1;
            } else if self.look().await?.view != View::Home {
                self.home().await?;
            }
        }
        Ok(removed)
    }

    /// `None` if it can't be read, because a villager stands in front.
    async fn free_builders(&mut self) -> Result<Option<u32>, Error> {
        let frame = self.device.frame().await?;
        Ok(obstacles::builders(&frame, &self.known.lettering))
    }

    /// Starts upgrades until nobody is free or nothing fits. What was started.
    pub async fn upgrade(&mut self, settings: &Upgrades, list: List) -> Result<Vec<Offer>, Error> {
        self.doing(Doing::Upgrading);
        let mut started = Vec::new();
        self.village(list).await?;
        for _ in 0..STARTS {
            let look = self.look().await?;
            if ![View::Home, View::BuilderHome].contains(&look.view) {
                break;
            }
            self.go(&look, Word::Build).await?;
            let Some(offer) = self.choose(settings, list).await? else {
                break;
            };
            let what = if offer.new { "Building" } else { "Upgrading" };
            self.log(format!(
                "{what} {} for {} {:?}",
                offer.name, offer.price, offer.resource
            ));
            self.tap(offer.at.0, offer.at.1, 0.1, 0.03).await?;
            let done = if offer.new {
                self.place().await?
            } else {
                self.confirm(&offer, list).await?
            };
            self.village(list).await?;
            if !done {
                self.log("That didn't work, trying again in an hour");
                self.refused.push((offer.name, offer.price, Instant::now()));
                continue;
            }
            started.push(offer);
        }
        // The Town Hall may only have been waiting for them.
        if started.iter().any(|offer| offer.new) {
            self.refused.clear();
        }
        self.village(list).await?;
        Ok(started)
    }

    /// Back to the village a list belongs to.
    async fn village(&mut self, list: List) -> Result<(), Error> {
        if list.is_builder() {
            self.builder_home().await
        } else {
            self.home().await
        }
    }

    /// Confirms an upgrade, once the window asks for just this one.
    async fn confirm(&mut self, offer: &Offer, list: List) -> Result<bool, Error> {
        let start = Instant::now();
        // Walls are only selected, and then have a button.
        let mut pressed = offer.name != "Wall";
        while start.elapsed() < OPENS {
            let frame = self.device.frame().await?;
            if !pressed && let Some((x, y)) = upgrades::button(&frame, &self.known.lettering, offer)
            {
                self.pause(0.3, 0.8).await;
                self.tap(x, y, 0.05, 0.05).await?;
                pressed = true;
                continue;
            }
            let confirm = if list.is_builder() {
                upgrades::confirm_builder
            } else {
                upgrades::confirm
            };
            if let Some((x, y)) = confirm(&frame, &self.known.lettering, offer) {
                self.pause(0.4, 1.2).await;
                self.tap(x, y, 0.12, 0.05).await?;
                self.pause(1.0, 1.8).await;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Places a new building where the game suggests.
    async fn place(&mut self) -> Result<bool, Error> {
        // The view moves there first, so the buttons have to stand still.
        let (start, mut last) = (Instant::now(), None);
        while start.elapsed() < OPENS {
            let found = upgrades::place(&self.device.frame().await?);
            if let Some(((x, y), _)) = found
                && found == last
            {
                self.pause(0.3, 0.9).await;
                self.tap(x, y, 0.02, 0.02).await?;
                self.pause(1.0, 1.5).await;
                // If there can be more of it, the next one follows. It's taken
                // from the list again, to see what it costs.
                if let Some((_, (x, y))) = upgrades::place(&self.device.frame().await?) {
                    self.tap(x, y, 0.02, 0.02).await?;
                    self.pause(0.4, 0.8).await;
                }
                return Ok(true);
            }
            last = found;
        }
        record::keep("unplaced", &self.device.frame().await?);
        Ok(false)
    }

    /// Finds what to upgrade next in the open list, and leaves it in view.
    async fn choose(&mut self, settings: &Upgrades, list: List) -> Result<Option<Offer>, Error> {
        let start = Instant::now();
        let free = loop {
            let frame = self.device.frame().await?;
            if let Some(free) = upgrades::free(&frame, &self.known.lettering, list) {
                if free > 0 && list.is_army() {
                    let (x, y) = list.tab(&frame);
                    self.tap(x, y, 0.05, 0.05).await?;
                    self.pause(0.5, 1.0).await;
                }
                break free;
            }
            if start.elapsed() > OPENS {
                return Ok(None);
            }
        };
        if free == 0 {
            return Ok(None);
        }
        let choice = if list.is_army() {
            &settings.research
        } else {
            &settings.buildings
        };
        self.refused.retain(|(_, _, when)| when.elapsed() < REFUSED);
        // What's wanted first can be further down, so all pages are read.
        let mut best: Option<(usize, usize, Offer)> = None;
        let mut last = Vec::new();
        let mut page = 0;
        while page < PAGES {
            let offers = self.offers(list).await?;
            if offers == last {
                break;
            }
            for offer in &offers {
                let refused = |(name, price, _): &(String, u32, Instant)| {
                    (name, price) == (&offer.name, &offer.price)
                };
                if self.refused.iter().any(refused) {
                    continue;
                }
                if let Some(rank) = rank(settings, choice, offer)
                    && best.as_ref().is_none_or(|(least, _, _)| rank < *least)
                {
                    best = Some((rank, page, offer.clone()));
                }
            }
            // Nothing comes before what's at the front.
            let front = best.as_ref().is_some_and(|(rank, _, _)| *rank == 0);
            if front {
                break;
            }
            last = offers;
            self.turn(true).await?;
            page += 1;
        }
        let Some((_, _, wanted)) = best else {
            return Ok(None);
        };
        // It may have moved since, so it's looked for again on the way back.
        for _ in 0..=PAGES {
            let offers = self.offers(list).await?;
            let same = |offer: &Offer| {
                (&offer.name, offer.price, offer.new) == (&wanted.name, wanted.price, wanted.new)
            };
            if let Some(offer) = offers.into_iter().find(same) {
                return Ok(Some(offer));
            }
            self.turn(false).await?;
        }
        Ok(None)
    }

    /// The rows in view, once the list stands still.
    async fn offers(&mut self, list: List) -> Result<Vec<Offer>, Error> {
        let start = Instant::now();
        let mut last = None;
        loop {
            let frame = self.device.frame().await?;
            let known = &self.known;
            let names = match list {
                List::Buildings => &known.buildings,
                List::Army => &known.army,
                List::BuilderBuildings => &known.builder_buildings,
                List::BuilderArmy => &known.builder_army,
            };
            let offers = upgrades::read(&frame, &known.lettering, names);
            let steady = last.as_ref() == Some(&offers) && !offers.is_empty();
            if steady || start.elapsed() > OPENS {
                return Ok(offers);
            }
            last = Some(offers);
        }
    }

    /// Drags the list by most of a page.
    async fn turn(&mut self, down: bool) -> Result<(), Error> {
        let unit = self.unit();
        let (right, low, high) = DRAG;
        let x = self.width() - right * unit;
        let (low, high) = (Point::new(x, low * unit), Point::new(x, high * unit));
        let (from, to) = if down { (low, high) } else { (high, low) };
        self.pull(from, to).await?;
        self.pause(0.3, 0.6).await;
        Ok(())
    }
}

/// How early an upgrade comes, or `None` if it shouldn't. Gems are never spent.
fn rank(settings: &Upgrades, choice: &Choice, offer: &Offer) -> Option<usize> {
    let name = offer.name.as_str();
    let allowed = match (name, offer.new) {
        // They're put wherever there's room, so only if the Town Hall needs them.
        ("Wall", true) => settings.town_hall && settings.new_buildings,
        ("Wall", false) => settings.walls,
        ("Town Hall" | "Builder Hall", _) => settings.town_hall,
        (_, true) => settings.new_buildings,
        (_, false) => true,
    };
    let wanted = allowed && !choice.never.contains(&offer.name);
    let possible = offer.affordable && offer.resource != Resource::Gems;
    let first = choice.first.iter().position(|first| first == name);
    // New ones are worth most, and the Town Hall needs them all. Walls take what's
    // left.
    let rest = match (name, offer.new) {
        (_, true) => 0,
        ("Wall", false) => 2,
        (_, false) => 1,
    } + choice.first.len();
    (wanted && possible).then(|| first.unwrap_or(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(name: &str) -> Offer {
        Offer {
            name: name.into(),
            price: 300,
            resource: Resource::Gold,
            new: false,
            affordable: true,
            at: (0.0, 0.0),
        }
    }

    fn rank_of(offer: &Offer) -> Option<usize> {
        let choice = Choice {
            on: true,
            first: vec!["Laboratory".into(), "Cannon".into()],
            never: vec!["Mortar".into()],
        };
        let settings = Upgrades {
            walls: true,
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
}
