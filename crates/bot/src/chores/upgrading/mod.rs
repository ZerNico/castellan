//! Starts upgrades, new buildings, research and equipment.

mod list;
mod walls;
mod wish;
mod works;

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::scene::{Place, middle};
use coc_vision::screens::rewards::Rewards;
use coc_vision::screens::upgrades::{self, List, Offer, Running};
use coc_vision::screens::{battle, builder, shop};

use crate::chores::Chore;
use crate::config::{Full, Keep};
use crate::known::Known;
use crate::record;
use crate::report::Doing;
use crate::screen::Screen;
use crate::screen::view::View;

pub use list::Memory;
use tracing::{debug, info, warn};
use wish::{Saving, Wish};
pub use wish::{WALL, Wanted};

/// How many upgrades to start in one go. More than there are builders, because new
/// walls come one by one and need none for long.
const STARTS: usize = 12;
/// Where to tap to go on after a celebration.
const ANYWHERE: Place = middle(-100.0, 330.0);
/// How long a window may take to open.
const OPENS: Duration = Duration::from_secs(5);

impl Screen {
    /// Starts upgrades until nobody is free or nothing fits. What was started.
    pub async fn upgrade(&mut self, wanted: Wanted<'_>) -> Result<Vec<Offer>, Error> {
        let (list, mut started) = (wanted.list, Vec::new());
        self.doing(Doing::Upgrading);
        self.village(list).await?;
        let mut wish = Wish::new(wanted);
        wish.others = self.notes.upgrades.others(list, wanted.only_walls);
        wish.heroes = self.known.heroes.clone();
        wish.resting = self.notes.upgrades.resting;
        // Which page the list shows, while it's open.
        let mut open: Option<i32> = None;
        for _ in 0..STARTS {
            if !(wanted.still)() {
                break;
            }
            let mut page = match open.take() {
                Some(page) => page,
                None if self.open_for(&mut wish).await? => {
                    if list == List::Buildings {
                        // What runs is at the top of the list.
                        let frame = self.device.frame().await?;
                        self.count_heroes(&upgrades::running(
                            &frame,
                            &self.known.lettering,
                            &self.known.buildings,
                        ));
                        wish.resting = self.notes.upgrades.resting;
                    }
                    0
                }
                None => break,
            };
            let Some(offer) = self.choose(&mut wish, &mut page).await? else {
                break;
            };
            let what = if offer.new { "Building" } else { "Upgrading" };
            let Offer {
                name,
                price,
                resource,
                ..
            } = &offer;
            let news = format!("{what} {name} for {price} {resource}");
            debug!("Tapping {name} in the list");
            // The game goes there and closer.
            self.forget_zoom();
            self.tap(offer.at.0, offer.at.1, 0.1, 0.03).await?;
            let price = (*resource, *price);
            let paid = if offer.new {
                self.place(&offer).await?.then_some(price)
            } else if offer.name == WALL {
                self.upgrade_walls(&offer, &wish).await?
            } else {
                self.confirm(&offer, list).await?.then_some(price)
            };
            let Some((resource, price)) = paid else {
                let frame = self.device.frame().await?;
                if upgrades::wants_gems(&frame, &self.known.lettering) {
                    warn!("Only a goblin is free, and wants gems for it");
                    self.village(list).await?;
                    break;
                }
                warn!("Can't start {} now, trying again in an hour", offer.name);
                self.notes.upgrades.refuse(offer);
                self.village(list).await?;
                continue;
            };
            info!("{news}");
            wish.spend(resource, price);
            if self.known.heroes.contains(&offer.name) {
                self.notes.upgrades.resting += 1;
                wish.resting += 1;
            }
            started.push(offer);
            if list == List::Equipment {
                self.end_celebration().await?;
            }
            // It stays open, except after placing something.
            wish.free = self.free(list).await?;
            match wish.free {
                Some(0) => break,
                Some(_) => open = Some(page),
                None => self.village(list).await?,
            }
        }
        // The Town Hall may only have been waiting for them.
        if started.iter().any(|offer| offer.new) {
            self.notes.upgrades.forget_refused();
        }
        if !started.is_empty() {
            self.notes.hurry(Chore::Works);
            self.notes.hurry(Chore::Helpers);
            // There's room for them now.
            for rewards in std::mem::take(&mut self.notes.upgrades.waiting) {
                self.notes.hurry(Chore::Rewards(rewards));
                if rewards == Rewards::Journey {
                    self.notes.hurry(Chore::Journey);
                }
            }
        }
        self.village(list).await?;
        Ok(started)
    }

    /// Remembers how many heroes are upgraded, and can't fight.
    fn count_heroes(&mut self, running: &[Running]) {
        let heroes = &self.known.heroes;
        let resting = running.iter().filter(|one| heroes.contains(&one.name));
        self.notes.upgrades.resting = resting.count() as u32;
    }

    /// Opens the list if someone is free and there may be something to pay for.
    async fn open_for(&mut self, wish: &mut Wish<'_>) -> Result<bool, Error> {
        let list = wish.wanted.list;
        if self.notes.upgrades.is_busy(list) {
            return Ok(false);
        }
        let look = self.look().await?;
        if ![View::Home, View::BuilderHome].contains(&look.view) {
            return Ok(false);
        }
        if list == List::Buildings {
            wish.free = self.free_builders().await?;
            if wish.free == Some(0) {
                return Ok(false);
            }
        }
        // Nothing is spent without knowing what stays, if something should.
        if list.is_builder() {
            wish.full = {
                let [gold, elixir] = builder::full(&look.frame);
                Full {
                    gold,
                    elixir,
                    dark_elixir: false,
                }
            };
            wish.stored = self.read_stored().await?;
            if wish.stored.is_none() && wish.wanted.keep != Keep::default() {
                return Ok(false);
            }
        } else {
            wish.full = Full::of(&battle::fills(&look.frame));
            wish.stored = self.stored().await?;
            if wish.stored.is_none() {
                return Ok(false);
            }
        }
        let has = self.notes.upgrades.has(list, wish);
        if !wish.wanted.only_walls
            && let Some(one) = self.notes.upgrades.saves(list, wish)
        {
            let Saving {
                name,
                price,
                resource,
                ..
            } = one;
            info!("Saving {price} {resource} for {name}");
        }
        if !has {
            return Ok(false);
        }
        wish.free = self.open_list(&look, list).await?;
        Ok(wish.free.is_some_and(|free| free > 0))
    }

    /// Back to the village a list belongs to.
    async fn village(&mut self, list: List) -> Result<(), Error> {
        if list.is_builder() {
            self.builder_home().await
        } else {
            self.home().await
        }
    }

    /// Taps away what's over the list after equipment was upgraded.
    async fn end_celebration(&mut self) -> Result<(), Error> {
        for _ in 0..4 {
            self.pause(0.5, 1.0).await;
            let look = self.look().await?;
            if upgrades::is_open(&look.frame, &self.known.lettering, List::Buildings) {
                break;
            }
            match look.view {
                View::Popup => self.clear(&look).await?,
                View::Unknown => self.tap_place(ANYWHERE, 0.2, 0.2).await?,
                _ => break,
            }
        }
        Ok(())
    }

    /// Confirms an upgrade, once the window asks for just this one.
    async fn confirm(&mut self, offer: &Offer, list: List) -> Result<bool, Error> {
        let confirm = match list {
            List::Equipment => upgrades::confirm_equipment,
            _ if list.is_builder() => upgrades::confirm_builder,
            _ => upgrades::confirm,
        };
        let asks = |frame: &_, known: &Known| confirm(frame, &known.lettering, offer);
        let Some((x, y)) = self.until(OPENS, asks).await? else {
            record::keep("confirm", &self.device.frame().await?);
            return Ok(false);
        };
        self.pause(0.4, 1.2).await;
        self.tap(x, y, 0.12, 0.05).await?;
        self.pause(1.0, 1.8).await;
        // It closes once it's paid, or if nobody is free after all.
        if !self.until_gone(OPENS, asks).await? {
            return Ok(false);
        }
        let frame = self.device.frame().await?;
        if let Some((x, y)) = upgrades::anyway(&frame, &self.known.lettering) {
            self.pause(0.4, 1.2).await;
            self.tap(x, y, 0.1, 0.05).await?;
            self.pause(1.0, 1.8).await;
        }
        self.is_back(offer, list).await
    }

    /// Whether no window is left after an upgrade. Otherwise the game wants something else, and
    /// nothing was started.
    async fn is_back(&mut self, offer: &Offer, list: List) -> Result<bool, Error> {
        // Equipment has no number of its own.
        let tab = match list {
            List::Equipment => List::Buildings,
            list => list,
        };
        let start = Instant::now();
        while start.elapsed() < OPENS {
            let look = self.look().await?;
            if upgrades::is_started(&look.frame, &self.known.lettering, offer) {
                return Ok(true);
            }
            // The game celebrates that until it's tapped.
            if list == List::Equipment
                && upgrades::is_celebrated(&look.frame, &self.known.lettering, offer)
            {
                return Ok(true);
            }
            let village = [View::Home, View::BuilderHome].contains(&look.view);
            if village || upgrades::is_open(&look.frame, &self.known.lettering, tab) {
                return Ok(true);
            }
            self.pause(0.1, 0.2).await;
        }
        record::keep("upgrade", &self.device.frame().await?);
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
            if let Some((yes, no)) = found
                && found == last
            {
                self.pause(0.3, 0.9).await;
                self.tap(yes.0, yes.1, 0.02, 0.02).await?;
                self.pause(1.0, 1.5).await;
                if offer.name == WALL {
                    self.extend_wall(yes, no).await?;
                }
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
        // In a full village it's put on top of something else. Then it's dragged to open ground,
        // which is only in view from far away.
        self.zoom_out().await?;
        if self.place_item().await? {
            return Ok(true);
        }
        record::keep("unplaced", &self.device.frame().await?);
        Ok(false)
    }
}
