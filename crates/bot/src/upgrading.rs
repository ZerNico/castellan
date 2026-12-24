//! Starts upgrades, new buildings, research and equipment from the lists on the right of the
//! screen.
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

use crate::config::{Choice, Keep, Upgrades, Walls};
use crate::record;
use crate::report::Doing;
use crate::screen::Screen;
use crate::view::View;

/// What the game calls them.
const WALL: &str = "Wall";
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
        // Ore is spread over all equipment, the cheapest is the furthest behind.
        let (rank, row) = ranked.min_by_key(|(rank, row)| match row.offer.resource {
            Resource::Ore => (*rank, row.offer.price),
            _ => (*rank, 0),
        })?;
        Some((rank, row.clone()))
    }
}

/// What the user wants from a list.
#[derive(Clone, Copy)]
pub struct Wanted<'a> {
    pub list: List,
    pub choice: &'a Choice,
    pub settings: &'a Upgrades,
    pub keep: Keep,
}

/// The same with what there is to pay it.
struct Wish<'a> {
    wanted: Wanted<'a>,
    stored: Option<Stored>,
}

impl Screen {
    /// Starts upgrades until nobody is free or nothing fits, if they're wanted at all. What was
    /// started.
    pub async fn upgrade(&mut self, wanted: Wanted<'_>) -> Result<Vec<Offer>, Error> {
        let (list, mut started) = (wanted.list, Vec::new());
        if !wanted.choice.on {
            return Ok(started);
        }
        self.doing(Doing::Upgrading);
        self.village(list).await?;
        for _ in 0..STARTS {
            let look = self.look().await?;
            if ![View::Home, View::BuilderHome].contains(&look.view) {
                break;
            }
            if list == List::Buildings && self.free_builders().await? == Some(0) {
                break;
            }
            // The Builder Base's storages aren't read.
            let stored = if list.is_builder() {
                None
            } else {
                self.stored().await?
            };
            let wish = Wish { wanted, stored };
            if let Some(rows) = self.upgrades.list(list).cloned()
                && self.upgrades.best(&rows, &wish).is_none()
            {
                break;
            }
            self.go(&look, Word::Build).await?;
            let Some(offer) = self.choose(&wish).await? else {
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
            } else if offer.name == WALL {
                self.upgrade_wall(&offer, &wish).await?
            } else {
                self.confirm(&offer, list).await?
            };
            self.village(list).await?;
            if !done {
                self.log("Not possible now, trying again in an hour");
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
        while start.elapsed() < OPENS {
            let frame = self.device.frame().await?;
            let confirm = match list {
                List::Equipment => upgrades::confirm_equipment,
                _ if list.is_builder() => upgrades::confirm_builder,
                _ => upgrades::confirm,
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

    /// Upgrades the wall that was tapped in the list. It's only selected then, and has a
    /// button for gold, for elixir or for both.
    async fn upgrade_wall(&mut self, offer: &Offer, wish: &Wish<'_>) -> Result<bool, Error> {
        let Wanted { list, settings, .. } = wish.wanted;
        let start = Instant::now();
        let mut level = None;
        while start.elapsed() < OPENS {
            let frame = self.device.frame().await?;
            level = level.or(upgrades::wall_level(&frame, &self.known.lettering));
            if let Some(most) = settings.walls.level
                && !list.is_builder()
            {
                let Some(level) = level else { continue };
                if level >= most {
                    self.log(format!("Walls have level {level} already"));
                    return Ok(false);
                }
            }
            for resource in wish.wall_resources(offer) {
                let offer = Offer {
                    resource,
                    ..offer.clone()
                };
                let button = upgrades::button(&frame, &self.known.lettering, &offer);
                if let Some((x, y)) = button {
                    self.pause(0.3, 0.8).await;
                    self.tap(x, y, 0.05, 0.05).await?;
                    return self.confirm(&offer, list).await;
                }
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
    async fn choose(&mut self, wish: &Wish<'_>) -> Result<Option<Offer>, Error> {
        let list = wish.wanted.list;
        let start = Instant::now();
        let free = loop {
            let frame = self.device.frame().await?;
            // Nobody has to be free for equipment, so that only says whether it's open.
            let free = match list {
                List::Equipment => {
                    upgrades::free(&frame, &self.known.lettering, List::Buildings).map(|_| 1)
                }
                _ => upgrades::free(&frame, &self.known.lettering, list),
            };
            if let Some(free) = free {
                if free > 0 && (list.is_army() || list == List::Equipment) {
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
                List::Equipment => &known.equipment,
            };
            let read = match list {
                List::Equipment => upgrades::read_equipment,
                _ => upgrades::read,
            };
            let offers = read(&frame, &known.lettering, names);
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
    /// after a few the game suggests.
    fn possible(&self, last: Option<&Offer>) -> usize {
        let ordinary = last.is_some_and(|offer| !offer.new);
        usize::from(self.wanted.choice.first.is_empty() && ordinary)
    }

    /// Whether there's enough to pay it, also if that changed since it was seen.
    fn affordable(&self, offer: &Offer) -> bool {
        if offer.name == WALL && !offer.new {
            return !self.wall_resources(offer).is_empty();
        }
        match self.left(offer.resource) {
            Some(left) => offer.price <= left,
            None => offer.affordable,
        }
    }

    /// What a wall can be paid with, first what there's more of.
    fn wall_resources(&self, offer: &Offer) -> Vec<Resource> {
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
    fn left(&self, resource: Resource) -> Option<u32> {
        let (stored, keep) = (self.stored?, self.wanted.keep);
        let (has, keep) = match resource {
            Resource::Gold => (stored.gold, keep.gold),
            Resource::Elixir => (stored.elixir, keep.elixir),
            Resource::DarkElixir => (stored.dark_elixir.unwrap_or(0), keep.dark_elixir),
            _ => return None,
        };
        Some(has.saturating_sub(keep))
    }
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
            spare: false,
            affordable: true,
            at: (0.0, 0.0),
        }
    }

    fn wish<'a>(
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
            let wish = wish(&settings, &choice, Some((gold, 0)));
            memory.best(&rows, &wish).map(|(_, row)| row.offer.name)
        };
        assert_eq!(best(&memory, 599), None);
        assert_eq!(best(&memory, 600).as_deref(), Some("Cannon"));
        assert_eq!(best(&memory, 9100).as_deref(), Some("Town Hall"));
        let refused = ("Town Hall".into(), 9000, Instant::now());
        memory.refused.push(refused);
        assert_eq!(best(&memory, 9100).as_deref(), Some("Cannon"));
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
    fn ore_goes_to_whats_worn_and_furthest_behind() {
        let ore = |name, price, spare| {
            let offer = Offer {
                price,
                spare,
                resource: Resource::Ore,
                ..offer(name)
            };
            Row { page: 0, offer }
        };
        let rows = [
            ore("Rage Vial", 2000, false),
            ore("Life Gem", 120, false),
            ore("Vampstache", 120, true),
        ];
        let settings = Upgrades::default();
        let best = |first: &[&str]| {
            let choice = Choice {
                first: first.iter().map(|name| name.to_string()).collect(),
                ..Choice::default()
            };
            let best = Memory::default().best(&rows, &wish(&settings, &choice, None));
            best.unwrap().1.offer.name
        };
        assert_eq!(best(&[]), "Life Gem");
        assert_eq!(best(&["Vampstache"]), "Vampstache");
        assert_eq!(best(&["Rage Vial"]), "Rage Vial");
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
