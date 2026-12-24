//! Starts upgrades, new buildings and research from the lists on the right of the screen.
//!
//! What's wanted first can be at the very end of a list, so all of it is read once and
//! remembered for a while. After that the bot goes straight to what it wants, and doesn't
//! open a list with nothing to pay for.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::battle::Stored;
use coc_vision::upgrades::{List, Offer};
use coc_vision::{Resource, Word, shop, upgrades};
use humantouch::Point;

use crate::config::{Choice, Upgrades};
use crate::record;
use crate::report::Doing;
use crate::screen::Screen;
use crate::view::View;

/// How many upgrades to start in one go. More than there are builders, because new
/// walls come one by one and need none for long.
const STARTS: usize = 12;
/// How long something the game refused isn't tried again.
const REFUSED: Duration = Duration::from_secs(60 * 60);
/// How long a list is remembered. Upgrades that finish change it.
const REMEMBERED: Duration = Duration::from_secs(30 * 60);
/// How long a window may take to open.
const OPENS: Duration = Duration::from_secs(5);
/// Where to drag the list, in units from the right and from the top. A row and a half
/// less than what's in view, so none is missed.
const DRAG: (f64, f64, f64) = (150.0, 525.0, 100.0);
/// The longest list has about this many pages.
const PAGES: i32 = 12;

/// What's known from the last time.
#[derive(Default)]
pub struct Memory {
    /// Upgrades the game refused: name, price and when.
    refused: Vec<(String, u32, Instant)>,
    /// The lists that were read to their end, and when.
    lists: Vec<(List, Instant, Vec<Row>)>,
    /// When all wanted super troops were seen to.
    pub(crate) supers: Option<Instant>,
}

/// A row of a list, and how many pages down it was.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    page: i32,
    offer: Offer,
}

impl Memory {
    fn list(&mut self, list: List) -> Option<&mut Vec<Row>> {
        self.lists
            .retain(|(_, when, _)| when.elapsed() < REMEMBERED);
        let known = self.lists.iter_mut().find(|(which, _, _)| *which == list);
        known.map(|(_, _, rows)| rows)
    }

    /// The best of some rows that can be paid, and how early it comes.
    fn best(&self, rows: &[Row], wish: &Wish<'_>) -> Option<(usize, Row)> {
        let refused = |offer: &Offer| {
            let mut all = self.refused.iter();
            all.any(|(name, price, when)| {
                (name, price) == (&offer.name, &offer.price) && when.elapsed() < REFUSED
            })
        };
        let open = rows.iter().filter(|row| !refused(&row.offer));
        let ranked = open.filter_map(|row| Some((wish.rank(&row.offer)?, row)));
        let (rank, row) = ranked.min_by_key(|(rank, _)| *rank)?;
        Some((rank, row.clone()))
    }
}

/// What the user wants, and what there is to pay it.
struct Wish<'a> {
    settings: &'a Upgrades,
    choice: &'a Choice,
    stored: Option<Stored>,
}

impl Screen {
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
            if list == List::Buildings && self.free_builders().await? == Some(0) {
                break;
            }
            let choice = if list.is_army() {
                &settings.research
            } else {
                &settings.buildings
            };
            // The Builder Base's storages aren't read.
            let stored = if list.is_builder() {
                None
            } else {
                self.stored().await?
            };
            let wish = Wish {
                settings,
                choice,
                stored,
            };
            if let Some(rows) = self.upgrades.list(list).cloned()
                && self.upgrades.best(&rows, &wish).is_none()
            {
                break;
            }
            self.go(&look, Word::Build).await?;
            let Some(offer) = self.choose(&wish, list).await? else {
                break;
            };
            let what = if offer.new { "Building" } else { "Upgrading" };
            self.log(format!(
                "{what} {} for {} {:?}",
                offer.name, offer.price, offer.resource
            ));
            self.tap(offer.at.0, offer.at.1, 0.1, 0.03).await?;
            let done = if offer.new {
                self.place(&offer).await?
            } else {
                self.confirm(&offer, list).await?
            };
            self.village(list).await?;
            if !done {
                self.log("That didn't work, trying again in an hour");
                let refused = (offer.name, offer.price, Instant::now());
                self.upgrades.refused.push(refused);
                continue;
            }
            started.push(offer);
        }
        // The Town Hall may only have been waiting for them.
        if started.iter().any(|offer| offer.new) {
            self.upgrades.refused.clear();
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
    async fn place(&mut self, offer: &Offer) -> Result<bool, Error> {
        // The view moves there first, so the buttons have to stand still.
        let (mut start, mut last) = (Instant::now(), None);
        let mut chosen = false;
        while start.elapsed() < OPENS {
            let frame = self.device.frame().await?;
            let found = upgrades::place(&frame);
            if !chosen
                && found.is_none()
                && let Some((x, y)) = shop::building(&frame, &self.known.lettering, offer)
            {
                self.pause(0.4, 1.0).await;
                self.tap(x, y, 0.1, 0.1).await?;
                (chosen, start) = (true, Instant::now());
                continue;
            }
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
    async fn choose(&mut self, wish: &Wish<'_>, list: List) -> Result<Option<Offer>, Error> {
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
        let mut page = 0;
        if self.upgrades.list(list).is_none() {
            let mut rows: Vec<Row> = Vec::new();
            let mut last = Vec::new();
            loop {
                let offers = self.offers(list).await?;
                for offer in &offers {
                    if !rows.iter().any(|row| same(&row.offer, offer)) {
                        let offer = offer.clone();
                        rows.push(Row { page, offer });
                    }
                }
                let best = self.upgrades.best(&rows, wish);
                if let Some((rank, row)) = best
                    && rank <= wish.possible(offers.last())
                {
                    return self.find(&row, list, &mut page).await;
                }
                if page == PAGES || self.is_end(&last, &offers) {
                    break;
                }
                last = offers;
                self.turn(true).await?;
                page += 1;
            }
            self.upgrades.lists.push((list, Instant::now(), rows));
        }
        while let Some(rows) = self.upgrades.list(list).cloned() {
            let Some((_, row)) = self.upgrades.best(&rows, wish) else {
                break;
            };
            let found = self.find(&row, list, &mut page).await?;
            if found.is_some() {
                return Ok(found);
            }
            if let Some(rows) = self.upgrades.list(list) {
                rows.retain(|other| *other != row);
            }
        }
        Ok(None)
    }

    /// Turns the list to where a row should be. `None` if it's gone or too expensive.
    async fn find(
        &mut self,
        row: &Row,
        list: List,
        page: &mut i32,
    ) -> Result<Option<Offer>, Error> {
        let down = row.page > *page;
        let mut last = Vec::new();
        loop {
            let offers = self.offers(list).await?;
            if let Some(offer) = offers.iter().find(|offer| same(offer, &row.offer)) {
                return Ok(offer.affordable.then(|| offer.clone()));
            }
            // Rows above it can have come or gone, so a page more than needed.
            let past = if down {
                *page > row.page
            } else {
                *page < row.page
            };
            if past || self.is_end(&last, &offers) {
                return Ok(None);
            }
            last = offers;
            self.turn(down).await?;
            *page += if down { 1 } else { -1 };
        }
    }

    /// Whether the list hardly moved from one page to the next.
    fn is_end(&self, last: &[Offer], now: &[Offer]) -> bool {
        let (_, low, high) = DRAG;
        moved(last, now).is_some_and(|by| by < (low - high) / 2.0 * self.unit())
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

/// Whether it's the same row of the list.
fn same(a: &Offer, b: &Offer) -> bool {
    (&a.name, a.price, a.new) == (&b.name, b.price, b.new)
}

/// How far the list moved, in pixels, if a row is in view both times.
fn moved(last: &[Offer], now: &[Offer]) -> Option<f64> {
    last.iter().find_map(|a| {
        let b = now.iter().find(|b| same(a, b))?;
        Some((a.at.1 - b.at.1).abs())
    })
}

impl Wish<'_> {
    /// How early an upgrade comes, or `None` if it shouldn't. Gems are never spent.
    fn rank(&self, offer: &Offer) -> Option<usize> {
        let name = offer.name.as_str();
        let allowed = match (name, offer.new) {
            // They're put wherever there's room, so only if the Town Hall needs them.
            ("Wall", true) => self.settings.town_hall && self.settings.new_buildings,
            ("Wall", false) => self.settings.walls,
            ("Town Hall" | "Builder Hall", _) => self.settings.town_hall,
            (_, true) => self.settings.new_buildings,
            (_, false) => true,
        };
        let wanted = allowed && !self.choice.never.contains(&offer.name);
        let possible = self.affordable(offer) && offer.resource != Resource::Gems;
        let first = self.choice.first.iter().position(|first| first == name);
        // New ones are worth most, and the Town Hall needs them all. Walls take what's
        // left.
        let rest = match (name, offer.new) {
            (_, true) => 0,
            ("Wall", false) => 2,
            (_, false) => 1,
        } + self.choice.first.len();
        (wanted && possible).then(|| first.unwrap_or(rest))
    }

    /// How early anything further down can come. New buildings are at the top of a list,
    /// after a few the game suggests.
    fn possible(&self, last: Option<&Offer>) -> usize {
        let ordinary = last.is_some_and(|offer| !offer.new);
        usize::from(self.choice.first.is_empty() && ordinary)
    }

    /// Whether there's enough to pay it, also if that changed since it was seen.
    fn affordable(&self, offer: &Offer) -> bool {
        let Some(stored) = self.stored else {
            return offer.affordable;
        };
        let keep = &self.settings.keep;
        let (has, keep) = match offer.resource {
            Resource::Gold => (stored.gold, keep.gold),
            Resource::Elixir => (stored.elixir, keep.elixir),
            Resource::DarkElixir => (stored.dark_elixir.unwrap_or(0), keep.dark_elixir),
            _ => return offer.affordable,
        };
        offer.price.saturating_add(keep) <= has
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Keep;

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

    fn rank(settings: &Upgrades, choice: &Choice, offer: &Offer) -> Option<usize> {
        let stored = None;
        Wish {
            settings,
            choice,
            stored,
        }
        .rank(offer)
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

    #[test]
    fn remembers_what_can_be_paid_later() {
        let row = |name, price, page| {
            let offer = Offer {
                price,
                affordable: false,
                ..offer(name)
            };
            Row { page, offer }
        };
        let rows = [row("Cannon", 500, 0), row("Town Hall", 9000, 3)];
        let settings = Upgrades {
            town_hall: true,
            ..Upgrades::default()
        };
        let choice = Choice {
            first: vec!["Town Hall".into()],
            ..Choice::default()
        };
        let mut memory = Memory::default();
        let best = |memory: &Memory, gold| {
            let stored = Some(Stored {
                gold,
                elixir: 0,
                dark_elixir: None,
            });
            let wish = Wish {
                settings: &settings,
                choice: &choice,
                stored,
            };
            memory.best(&rows, &wish).map(|(_, row)| row.offer.name)
        };
        assert_eq!(best(&memory, 100), None);
        assert_eq!(best(&memory, 500).as_deref(), Some("Cannon"));
        assert_eq!(best(&memory, 9000).as_deref(), Some("Town Hall"));
        let refused = ("Town Hall".into(), 9000, Instant::now());
        memory.refused.push(refused);
        assert_eq!(best(&memory, 9000).as_deref(), Some("Cannon"));
    }

    #[test]
    fn leaves_what_should_be_kept() {
        let settings = Upgrades {
            keep: Keep {
                gold: 100,
                ..Keep::default()
            },
            ..Upgrades::default()
        };
        let choice = Choice::default();
        let can = |gold, offer: Offer| {
            let stored = Some(Stored {
                gold,
                elixir: 300,
                dark_elixir: None,
            });
            let wish = Wish {
                settings: &settings,
                choice: &choice,
                stored,
            };
            wish.affordable(&offer)
        };
        assert!(can(400, offer("Cannon")) && !can(399, offer("Cannon")));
        let elixir = Offer {
            resource: Resource::Elixir,
            ..offer("Barracks")
        };
        assert!(can(0, elixir));
    }

    #[test]
    fn reads_on_only_if_something_better_can_follow() {
        let settings = Upgrades::default();
        let possible = |first: &[&str], new| {
            let choice = Choice {
                first: first.iter().map(|name| name.to_string()).collect(),
                ..Choice::default()
            };
            let wish = Wish {
                settings: &settings,
                choice: &choice,
                stored: None,
            };
            let last = Offer {
                new,
                ..offer("Cannon")
            };
            wish.possible(Some(&last))
        };
        assert_eq!(possible(&[], true), 0);
        assert_eq!(possible(&[], false), 1);
        assert_eq!(possible(&["Town Hall"], false), 0);
    }

    #[test]
    fn the_end_is_where_the_list_stops_moving() {
        let at = |name, y| Offer {
            at: (0.0, y),
            ..offer(name)
        };
        let last = [at("Cannon", 100.0), at("Mortar", 500.0)];
        assert_eq!(moved(&last, &[at("Mortar", 60.0)]), Some(440.0));
        assert_eq!(moved(&last, &[at("Bomb", 60.0)]), None);
    }
}
