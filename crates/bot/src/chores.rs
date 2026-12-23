//! What's done at home between attacks: collecting, gifts and obstacles.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::battle::Stored;
use coc_vision::{battle, cart, gray, obstacles, shop};

use crate::report::{Doing, Event};
use crate::screen::Screen;
use crate::view::View;

/// How many things to tap in one go when looking for obstacles.
const THINGS: usize = 6;
/// How long a window may take to open.
const OPENS: Duration = Duration::from_secs(5);
/// How many free gifts to take in one go. There's rarely more than one.
const GIFTS: usize = 4;

impl Screen {
    /// Reads what's in the storages and tells it.
    pub async fn stored(&mut self) -> Result<Option<Stored>, Error> {
        // The numbers count up after an attack, so two have to agree.
        let mut last = None;
        for _ in 0..6 {
            let frame = self.device.frame().await?;
            let now = self.known.lettering.stored(&frame, &gray(&frame));
            if let Some(stored) = now
                && now == last
            {
                self.report(Event::Stored(stored));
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
    pub(crate) async fn free_builders(&mut self) -> Result<Option<u32>, Error> {
        let frame = self.device.frame().await?;
        Ok(obstacles::builders(&frame, &self.known.lettering))
    }
}
