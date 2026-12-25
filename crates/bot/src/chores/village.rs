//! What's done at home between attacks: collecting, gifts and obstacles.

use std::time::Duration;

use coc_device::Error;
use coc_vision::scene::{Place, middle};
use coc_vision::screens::battle::Stored;
use coc_vision::screens::{battle, cart, obstacles, shop};
use tracing::info;

use crate::known::Known;
use crate::report::{Doing, Event};
use crate::screen::Screen;
use crate::screen::building::missing;
use crate::screen::view::View;

/// How many things to tap in one go when looking for obstacles.
const THINGS: usize = 6;
/// A bubble floats, so it can be this far from where it was, in screen heights.
const NEAR: f64 = 0.02;
/// How long the shop may take to open, and its offers to come to rest.
const OPENS: Duration = Duration::from_millis(2500);
/// From where to where to drag the shop.
const FURTHER: Place = middle(364.1, 352.0);
const NEARER: Place = middle(-341.3, 352.0);
/// How far to the right it looks in the shop, in screens.
const PAGES: usize = 6;
/// How many free gifts to take in one go. There's rarely more than one.
const GIFTS: usize = 4;

impl Screen {
    /// Reads what's in the storages of the village that's open, and tells it.
    pub async fn stored(&mut self) -> Result<Option<Stored>, Error> {
        let stored = self.read_stored().await?;
        if let Some(stored) = stored {
            self.report(Event::Stored(stored));
        }
        Ok(stored)
    }

    /// The same in either village, without telling it. The numbers are in the same places.
    pub(crate) async fn read_stored(&mut self) -> Result<Option<Stored>, Error> {
        // The numbers count up after an attack, so two have to agree.
        let mut last = None;
        for _ in 0..6 {
            let frame = self.device.frame().await?;
            let now = battle::stored(&self.known.scene(&frame));
            if now.is_some() && now == last {
                return Ok(now);
            }
            last = now;
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        Ok(None)
    }

    /// Whether nothing more fits into the storages.
    pub async fn is_full(&mut self) -> Result<bool, Error> {
        self.home().await?;
        Ok(battle::full(&self.device.frame().await?))
    }

    /// Taps every bubble over a mine, collector or drill that isn't red, and
    /// empties the loot cart.
    pub(super) async fn collect(&mut self) -> Result<(), Error> {
        self.doing(Doing::Collecting);
        self.home().await?;
        self.zoom_out().await?;
        let frame = self.device.frame().await?;
        let mut left = self.known.bubbles.find(&frame);
        left.retain(|bubble| !bubble.full);
        let mut count = 0;
        // One tap can empty several, and what's below the others would be tapped instead.
        while let Some(bubble) = left.pop() {
            let (x, y) = bubble.at;
            self.tap(x as f64, y as f64, 0.03, 0.03).await?;
            count += 1;
            self.pause(0.3, 0.7).await;
            if !left.is_empty() {
                let now = self.known.bubbles.find(&self.device.frame().await?);
                let near = (NEAR * self.height()) as i64;
                left.retain(|old| {
                    now.iter().any(|new| {
                        let off = |a: usize, b: usize| (a as i64 - b as i64).abs() < near;
                        !new.full && off(new.at.0, old.at.0) && off(new.at.1, old.at.1)
                    })
                });
            }
        }
        if count > 0 {
            info!("Collected resources");
        }
        if let Some((x, y)) = cart::cart(&frame, &self.known.signs) {
            self.collect_cart(x, y).await?;
        }
        Ok(())
    }

    /// Collects what the loot cart brought back after someone attacked the village.
    async fn collect_cart(&mut self, x: f64, y: f64) -> Result<(), Error> {
        self.tap(x, y, 0.02, 0.02).await?;
        self.pause(0.6, 1.0).await;
        if self.is_selected("Loot Cart").await? {
            self.choose_button("Collect").await?;
            info!("Collected from the loot cart");
        }
        Ok(())
    }

    /// Takes what's free in the shop, while its button says that something is.
    pub(super) async fn take_gifts(&mut self) -> Result<(), Error> {
        let mut taken = 0;
        loop {
            self.home().await?;
            let frame = self.device.frame().await?;
            let Some((x, y)) = shop::gift(&frame, &self.known.lettering) else {
                break;
            };
            // Something is still free, so tapping it doesn't help.
            if taken == GIFTS {
                return Err(Error::Odd("the shop's free gift stays".into()));
            }
            self.doing(Doing::Collecting);
            self.tap(x, y, 0.05, 0.05).await?;
            let Some((x, y)) = self.find_gift().await? else {
                return Err(missing("the free gift in the shop"));
            };
            self.tap(x, y, 0.08, 0.08).await?;
            info!("Took a free gift");
            taken += 1;
            // The shop closes by itself then.
            self.pause(3.0, 4.0).await;
        }
        self.home().await
    }

    /// Looks for what's free in the shop that was just opened. Other offers can be before it.
    async fn find_gift(&mut self) -> Result<Option<(f64, f64)>, Error> {
        for page in 0..PAGES {
            if page > 0 {
                self.pull_places(FURTHER, NEARER).await?;
            }
            self.pause(0.5, 0.9).await;
            let free = |frame: &_, known: &Known| shop::free(frame, &known.lettering);
            let found = self.until_still(OPENS, free).await?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// Removes a few ordinary obstacles, while a builder is free.
    pub(super) async fn clear_obstacles(&mut self, reserved: u32) -> Result<(), Error> {
        self.doing(Doing::Clearing);
        self.home().await?;
        self.zoom_out().await?;
        let mut things = obstacles::things(&self.device.frame().await?);
        let mut tapped = 0;
        while tapped < THINGS && !things.is_empty() {
            // Any of them, so it isn't always the same that can't be removed.
            let at = self.random(things.len());
            let (x, y) = things.swap_remove(at);
            let free = self.free_builders().await?;
            // Whoever isn't there for sure could want gems.
            if free.is_none_or(|free| free <= reserved) {
                break;
            }
            tapped += 1;
            self.tap(x, y, 0.012, 0.012).await?;
            self.pause(0.6, 1.0).await;
            let frame = self.device.frame().await?;
            let known = &self.known;
            let found = obstacles::removal(&frame, &known.lettering, &known.obstacles);
            if let Some((name, (x, y))) = found {
                info!("Removing a {name}");
                self.tap(x, y, 0.06, 0.06).await?;
                self.pause(1.0, 2.0).await;
            }
            if self.look().await?.view != View::Home {
                self.home().await?;
            }
        }
        Ok(())
    }

    /// `None` if it can't be read, because a villager stands in front.
    pub(crate) async fn free_builders(&mut self) -> Result<Option<u32>, Error> {
        let frame = self.device.frame().await?;
        Ok(obstacles::builders(&frame, &self.known.lettering))
    }
}
