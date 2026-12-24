//! Upgrades walls, several at once if there's enough for them.

use std::time::Instant;

use coc_device::Error;
use coc_vision::Resource;
use coc_vision::upgrades::{self, Offer};
use coc_vision::walls::{self, More};
use coc_vision::windows::UPGRADE_WALLS;

use super::OPENS;
use super::wish::Wish;
use crate::screen::Screen;

/// How many are upgraded in one go. More can follow.
const MOST: u32 = 60;

impl Screen {
    /// Upgrades the walls that were tapped in the list. What was paid, or `None` if it didn't
    /// work.
    pub(super) async fn upgrade_walls(
        &mut self,
        offer: &Offer,
        wish: &Wish<'_>,
    ) -> Result<Option<(Resource, u32)>, Error> {
        let Some(&resource) = wish.wall_resources(offer).first() else {
            return Ok(None);
        };
        let offer = Offer {
            resource,
            ..offer.clone()
        };
        let level = self.wall_level().await?;
        if let Some(most) = wish.wanted.settings.walls.level
            && level.is_none_or(|level| level >= most)
        {
            return Ok(None);
        }
        let left = wish.left(resource);
        let enough = left.map_or(1, |left| left / offer.price.max(1));
        let count = match level {
            Some(level) if enough > 1 => self.select_walls(level, enough.min(MOST)).await?,
            _ => Some(1),
        };
        let Some(count) = count.filter(|count| (1..=enough).contains(count)) else {
            return Ok(None);
        };
        let price = count * offer.price;
        // Several aren't in a window that says the price again, but the button does.
        let frame = self.device.frame().await?;
        let button = upgrades::button(&frame, &self.known.lettering, resource);
        let costs = |button: &_| walls::costs(&frame, &self.known.lettering, *button, price);
        let Some((x, y)) = button.filter(costs) else {
            return Ok(None);
        };
        self.pause(0.3, 0.8).await;
        self.tap(x, y, 0.05, 0.05).await?;
        let done = if count > 1 {
            self.log(format!("That's {count} walls for {price}"));
            self.use_window(&UPGRADE_WALLS).await?
        } else {
            self.confirm(&offer, wish.wanted.list).await?
        };
        Ok(done.then_some((resource, price)))
    }

    async fn wall_level(&mut self) -> Result<Option<u32>, Error> {
        let start = Instant::now();
        while start.elapsed() < OPENS {
            let frame = self.device.frame().await?;
            let level = walls::level(&frame, &self.known.lettering);
            if level.is_some() {
                return Ok(level);
            }
        }
        Ok(None)
    }

    /// Selects more of the same level. How many it are in the end, which is fewer if there
    /// aren't as many, or `None` if it can't be read.
    async fn select_walls(&mut self, level: u32, count: u32) -> Result<Option<u32>, Error> {
        if !self.select_more(More::Several).await? {
            return Ok(Some(1));
        }
        for _ in 0..(count - 1) / 10 {
            self.select_more(More::Ten).await?;
        }
        for _ in 0..(count - 1) % 10 {
            self.select_more(More::One).await?;
        }
        self.pause(0.4, 0.7).await;
        let frame = self.device.frame().await?;
        Ok(walls::count(&frame, &self.known.lettering, level))
    }

    async fn select_more(&mut self, more: More) -> Result<bool, Error> {
        let frame = self.device.frame().await?;
        let Some((x, y)) = walls::more(&frame, &self.known.lettering, more) else {
            return Ok(false);
        };
        self.tap(x, y, 0.03, 0.03).await?;
        self.pause(0.15, 0.4).await;
        Ok(true)
    }
}
