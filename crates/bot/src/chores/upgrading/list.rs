//! Finds what's wanted in the lists on the right of the screen.
//!
//! It can be at the very end of a list, so all of it is read once and remembered for a while.
//! After that the bot goes straight to what it wants, and doesn't open a list with nothing to
//! pay for.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::scene::{Place, right};
use coc_vision::screens::rewards::Rewards;
use coc_vision::screens::upgrades::{self, List, Offer};
use coc_vision::{Resource, Word};
use tracing::warn;

use super::OPENS;
use super::wish::{Saving, WALL, Wish};
use crate::known::Known;
use crate::record;
use crate::screen::{Look, Screen};

/// How long something the game refused isn't tried again.
const REFUSED: Duration = Duration::from_secs(60 * 60);
/// How long a list is remembered. Upgrades that finish change it.
const REMEMBERED: Duration = Duration::from_secs(30 * 60);
/// From where to where to drag the list, and back. It can roll on by two rows, and still none
/// may be missed.
const LOW: Place = right(150.0, 495.0);
const HIGH: Place = right(150.0, 165.0);
/// At its end the list moves by less than this, in units.
const HARDLY: f64 = 165.0;
/// The longest list has about this many pages.
const PAGES: i32 = 16;

/// What's known from the last time.
#[derive(Default)]
pub struct Memory {
    /// Upgrades the game refused: name, price and when.
    refused: Vec<(String, u32, Instant)>,
    /// The lists that were read to their end, and when.
    lists: Vec<(List, Instant, Vec<Row>)>,
    /// What each list is saving for.
    saving: Vec<(List, Saving)>,
    /// Lists nobody works for until then, because everyone is busy.
    busy: Vec<(List, Instant)>,
    /// How many heroes are upgraded, as it was seen last.
    pub resting: u32,
    /// Rewards that wait for room in the storages.
    pub waiting: Vec<Rewards>,
}

/// A row of a list, and how many pages down it was.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    page: i32,
    offer: Offer,
}

impl Memory {
    pub fn refuse(&mut self, offer: Offer) {
        self.refused.push((offer.name, offer.price, Instant::now()));
    }

    pub fn forget_refused(&mut self) {
        self.refused.clear();
    }

    /// Adds what came up since a list was read, like the next level of something.
    fn update(&mut self, list: List, page: i32, offers: &[Offer]) {
        if let Some(rows) = self.list(list) {
            add(rows, page, offers);
        }
    }

    fn list(&mut self, list: List) -> Option<&mut Vec<Row>> {
        self.lists
            .retain(|(_, when, _)| when.elapsed() < REMEMBERED);
        let known = self.lists.iter_mut().find(|(which, _, _)| *which == list);
        known.map(|(_, _, rows)| rows)
    }

    /// Whether there's something in a list worth opening it for, as far as it's known.
    pub fn has(&mut self, list: List, wish: &mut Wish<'_>) -> bool {
        let rows = self.list(list).cloned();
        rows.is_none_or(|rows| self.best(&rows, wish).is_some())
    }

    /// What a list is saving for, if that's news.
    pub fn saves(&mut self, list: List, wish: &Wish<'_>) -> Option<Saving> {
        let now = wish.saving.first();
        let same = |(which, one): &(List, Saving)| {
            *which == list && now.is_some_and(|now| now.name == one.name)
        };
        if self.saving.iter().any(same) {
            return None;
        }
        self.saving.retain(|(which, _)| *which != list);
        let now = now?;
        self.saving.push((list, now.clone()));
        Some(now.clone())
    }

    /// What a list is saving for, as far as it's known.
    pub fn saving(&self, list: List) -> Option<String> {
        let mut all = self.saving.iter();
        all.find(|(which, _)| *which == list)
            .map(|(_, one)| one.name.clone())
    }

    /// What other lists are saving for, or all of them for walls, which come last.
    pub fn others(&self, list: List, only_walls: bool) -> Vec<Saving> {
        let others = self.saving.iter();
        let others = others.filter(|(which, _)| only_walls || *which != list);
        others
            .filter(|(which, _)| which.is_builder() == list.is_builder())
            .map(|(_, one)| one.clone())
            .collect()
    }

    /// Whether a list saves for something that costs this.
    pub fn saves_up(&self, resource: Resource) -> bool {
        self.saving.iter().any(|(_, one)| one.resource == resource)
    }

    /// Notes for how long nobody is free.
    pub fn set_busy(&mut self, list: List, time: Option<Duration>) {
        self.busy.retain(|(which, _)| *which != list);
        self.busy
            .extend(time.map(|time| (list, Instant::now() + time)));
    }

    pub fn is_busy(&self, list: List) -> bool {
        let now = Instant::now();
        self.busy
            .iter()
            .any(|(which, until)| *which == list && *until > now)
    }

    /// The best of some rows that can be paid, and how early it comes. Saves for what's better
    /// than that.
    fn best(&self, rows: &[Row], wish: &mut Wish<'_>) -> Option<(usize, Row)> {
        let refused = |offer: &Offer| {
            let mut all = self.refused.iter();
            all.any(|(name, price, when)| {
                (name, price) == (&offer.name, &offer.price) && when.elapsed() < REFUSED
            })
        };
        let open = || rows.iter().filter(|row| !refused(&row.offer));
        wish.save(open().map(|row| &row.offer));
        let ranked = open().filter_map(|row| Some((wish.rank(&row.offer)?, row)));
        // Of equipment and walls the cheapest are the furthest behind.
        let (rank, row) = ranked.min_by_key(|(rank, row)| match row.offer.resource {
            Resource::Ore => (*rank, row.offer.price),
            _ if row.offer.name == WALL => (*rank, row.offer.price),
            _ => (*rank, 0),
        })?;
        Some((rank, row.clone()))
    }
}

impl Screen {
    /// Opens a list. How many builders or laboratories are free, or `None` if it doesn't open.
    pub(super) async fn open_list(
        &mut self,
        look: &Look,
        list: List,
    ) -> Result<Option<u32>, Error> {
        self.go(look, Word::Build).await?;
        // While it slides in its numbers look like others.
        let free = self.until_still(OPENS, |frame, known| free(frame, known, list));
        let free = free.await?;
        if free > Some(0) && ![List::Buildings, List::BuilderBuildings].contains(&list) {
            self.tap_place(list.tab(), 0.05, 0.05).await?;
            self.pause(0.5, 1.0).await;
        }
        Ok(free)
    }

    /// How many builders or laboratories are free, while a list is open.
    pub(super) async fn free(&mut self, list: List) -> Result<Option<u32>, Error> {
        Ok(free(&self.device.frame().await?, &self.known, list))
    }

    /// Finds what to upgrade next in the open list, and leaves it in view. `page` is where the
    /// list is. `None` if there's nothing, or if something is over the list.
    pub(super) async fn choose(
        &mut self,
        wish: &mut Wish<'_>,
        page: &mut i32,
    ) -> Result<Option<Offer>, Error> {
        let list = wish.wanted.list;
        if self.notes.upgrades.list(list).is_none() {
            let mut rows: Vec<Row> = Vec::new();
            let mut last = Vec::new();
            loop {
                let offers = self.offers(list).await?;
                if offers.is_empty() && self.free(list).await?.is_none() {
                    return Ok(None);
                }
                add(&mut rows, *page, &offers);
                let best = self.notes.upgrades.best(&rows, wish);
                if let Some((rank, row)) = best
                    && rank <= wish.possible(offers.last())
                {
                    return self.find(&row, wish, page).await;
                }
                if *page == PAGES || self.is_end(&last, &offers) {
                    break;
                }
                last = offers;
                self.turn(true).await?;
                *page += 1;
            }
            // There's nearly always a building to upgrade, while all troops can be locked.
            if rows.is_empty() && list == List::Buildings {
                record::keep("list", &self.device.frame().await?);
                warn!("Found nothing in the list of buildings");
            }
            self.notes.upgrades.lists.push((list, Instant::now(), rows));
        } else {
            let offers = self.offers(list).await?;
            self.notes.upgrades.update(list, *page, &offers);
        }
        while let Some(rows) = self.notes.upgrades.list(list).cloned() {
            let Some((_, row)) = self.notes.upgrades.best(&rows, wish) else {
                break;
            };
            let found = self.find(&row, wish, page).await?;
            if found.is_some() || self.free(list).await?.is_none() {
                return Ok(found);
            }
            if let Some(rows) = self.notes.upgrades.list(list) {
                rows.retain(|other| *other != row);
            }
        }
        Ok(None)
    }

    /// Turns the list to where a row should be. `None` if it's gone or too expensive.
    async fn find(
        &mut self,
        row: &Row,
        wish: &Wish<'_>,
        page: &mut i32,
    ) -> Result<Option<Offer>, Error> {
        let list = wish.wanted.list;
        let down = row.page > *page;
        let mut last = Vec::new();
        loop {
            let offers = self.offers(list).await?;
            if let Some(offer) = offers.iter().find(|offer| same(offer, &row.offer)) {
                // Right now its price is red if there isn't enough, whatever was read of the
                // storages. A wall's can be paid with something else.
                let white = offer.affordable || offer.name == WALL;
                return Ok((white && wish.affordable(offer)).then(|| offer.clone()));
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

    /// Whether the list hardly moved from one page to the next, or has nothing.
    fn is_end(&self, last: &[Offer], now: &[Offer]) -> bool {
        now.is_empty() || moved(last, now).is_some_and(|by| by < HARDLY * self.unit())
    }

    /// The rows in view, once the list stands still.
    async fn offers(&mut self, list: List) -> Result<Vec<Offer>, Error> {
        let start = Instant::now();
        let mut last = None;
        loop {
            let frame = self.device.frame().await?;
            let known = &self.known;
            let names = names(known, list);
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
        let (from, to) = if down { (LOW, HIGH) } else { (HIGH, LOW) };
        self.pull_places(from, to).await?;
        self.pause(0.3, 0.6).await;
        Ok(())
    }
}

/// The names that can be in a list.
pub(super) fn names(known: &Known, list: List) -> &[String] {
    match list {
        List::Buildings => &known.buildings,
        List::Army => &known.army,
        List::BuilderBuildings => &known.builder_buildings,
        List::BuilderArmy => &known.builder_army,
        List::Equipment => &known.equipment,
        List::Pets => &known.pets,
    }
}

/// How many are free besides a goblin, who wants gems, and how many there are.
pub(super) fn free_and_total(frame: &Frame, known: &Known, list: List) -> Option<(u32, u32)> {
    let (free, all) = upgrades::free_and_total(frame, &known.lettering, list)?;
    let goblin = u32::from(upgrades::has_goblin(frame, list));
    Some((free.saturating_sub(goblin), all.saturating_sub(goblin)))
}

/// See `Screen::free`.
fn free(frame: &Frame, known: &Known, list: List) -> Option<u32> {
    let free = |list| Some(free_and_total(frame, known, list)?.0);
    match list {
        // Nobody has to be for equipment.
        List::Equipment => free(List::Buildings).map(|_| 1),
        _ => free(list),
    }
}

/// Whether it's the same row of the list.
fn same(a: &Offer, b: &Offer) -> bool {
    (&a.name, a.price, a.new) == (&b.name, b.price, b.new)
}

/// Adds those that aren't there yet.
fn add(rows: &mut Vec<Row>, page: i32, offers: &[Offer]) {
    for offer in offers {
        if !rows.iter().any(|row| same(&row.offer, offer)) {
            let offer = offer.clone();
            rows.push(Row { page, offer });
        }
    }
}

/// How far the list moved, in pixels, if a row is in view both times.
fn moved(last: &[Offer], now: &[Offer]) -> Option<f64> {
    last.iter().find_map(|a| {
        let b = now.iter().find(|b| same(a, b))?;
        Some((a.at.1 - b.at.1).abs())
    })
}

#[cfg(test)]
mod tests {
    use super::super::wish::samples::{offer, on, wish};
    use super::*;
    use crate::config::{Choice, Upgrades};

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
            ..on()
        };
        let mut memory = Memory::default();
        let best = |memory: &Memory, gold| {
            let mut wish = wish(&settings, &choice, Some((gold, 0)));
            memory.best(&rows, &mut wish).map(|(_, row)| row.offer.name)
        };
        assert_eq!(best(&memory, 599), None);
        // It saves for the Town Hall.
        assert_eq!(best(&memory, 600), None);
        assert_eq!(best(&memory, 9100).as_deref(), Some("Town Hall"));
        let refused = ("Town Hall".into(), 9000, Instant::now());
        memory.refused.push(refused);
        assert_eq!(best(&memory, 600).as_deref(), Some("Cannon"));
        assert_eq!(best(&memory, 9100).as_deref(), Some("Cannon"));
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
                ..on()
            };
            let best = Memory::default().best(&rows, &mut wish(&settings, &choice, None));
            best.unwrap().1.offer.name
        };
        assert_eq!(best(&[]), "Life Gem");
        assert_eq!(best(&["Vampstache"]), "Vampstache");
        assert_eq!(best(&["Rage Vial"]), "Rage Vial");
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
