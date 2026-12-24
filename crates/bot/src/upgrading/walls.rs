//! Upgrades walls, several at once if there's enough for them.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::Resource;
use coc_vision::upgrades::{self, Offer};
use coc_vision::walls::{self, More};
use coc_vision::windows::UPGRADE_WALLS;
use humantouch::Point;

use super::OPENS;
use super::wish::Wish;
use crate::screen::Screen;

/// How many are upgraded in one go. More can follow.
const MOST: u32 = 60;
/// How long to look for a new wall's arrows.
const GLOWS: Duration = Duration::from_secs(2);

impl Screen {
    /// Upgrades the walls that were tapped in the list. What was paid, or `None` if it didn't
    /// work.
    pub(super) async fn upgrade_walls(
        &mut self,
        offer: &Offer,
        wish: &Wish<'_>,
    ) -> Result<Option<(Resource, u32)>, Error> {
        let level = self.wall_level().await?;
        if let Some(most) = wish.wanted.settings.walls.level
            && level.is_none_or(|level| level >= most)
        {
            return Ok(None);
        }
        // Low levels only have a button for gold.
        let frame = self.device.frame().await?;
        let has = |one: &_| upgrades::button(&frame, &self.known.lettering, *one).is_some();
        let Some(resource) = wish.wall_resources(offer).into_iter().find(has) else {
            return Ok(None);
        };
        let offer = Offer {
            resource,
            ..offer.clone()
        };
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
        let (tens, ones) = ((count - 1) / 10, (count - 1) % 10);
        for _ in 0..tens {
            if !self.select_more(More::Ten).await? {
                break;
            }
        }
        for _ in 0..ones {
            if !self.select_more(More::One).await? {
                break;
            }
        }
        self.pause(0.4, 0.7).await;
        let frame = self.device.frame().await?;
        // It stays the only one if no other has its level.
        let single = walls::level(&frame, &self.known.lettering) == Some(level);
        let several = walls::count(&frame, &self.known.lettering, level);
        Ok(several.or(single.then_some(1)))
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

    /// Adds more to a new wall that was just placed with these buttons. The game places as
    /// many as there are.
    pub(super) async fn extend_wall(
        &mut self,
        yes: (f64, f64),
        no: (f64, f64),
    ) -> Result<(), Error> {
        let start = Instant::now();
        // Its arrows glow, so they aren't always bright enough.
        while start.elapsed() < GLOWS {
            let frame = self.device.frame().await?;
            if let Some((from, to)) = walls::extend(&frame, yes, no) {
                let point = |(x, y)| Point::new(x, y);
                self.pull(point(from), point(to)).await?;
                self.pause(0.8, 1.2).await;
                break;
            }
        }
        Ok(())
    }
}
