//! The Clan Capital: collects what the Forge makes every day, and gives Capital Gold to the clan.

use std::time::Duration;

use coc_device::Error;
use coc_game::Frame;
use coc_vision::screens::capital::{self, Shown};
use coc_vision::{Resource, Stored, Word};
use tracing::info;

use super::FAILED;
use crate::config::{Capital, Craft, Keep, Upgrades};
use crate::known::Known;
use crate::report::Doing;
use crate::screen::Screen;
use crate::screen::building::missing;

/// How long the way there takes at most, and a window.
const TRAVELS: Duration = Duration::from_secs(20);
const OPENS: Duration = Duration::from_secs(4);
/// The Forge makes some once a day.
const DAY: Duration = Duration::from_secs(6 * 60 * 60);
/// How often something is given in one visit, and with how little it isn't worth it.
const GIFTS: usize = 12;
const LEAST: u32 = 100;

/// Capital Gold that builders should make.
struct Order {
    resource: Resource,
    /// How much of that may be spent.
    left: u32,
    /// How many builders may work on it.
    builders: u32,
}

impl From<Craft> for Resource {
    fn from(craft: Craft) -> Self {
        match craft {
            Craft::Gold => Self::Gold,
            Craft::Elixir => Self::Elixir,
            Craft::DarkElixir => Self::DarkElixir,
        }
    }
}

/// How much of something isn't kept for later.
fn spare(craft: Craft, stored: Stored, keep: Keep) -> u32 {
    let (has, keep) = match craft {
        Craft::Gold => (stored.gold, keep.gold),
        Craft::Elixir => (stored.elixir, keep.elixir),
        Craft::DarkElixir => (stored.dark_elixir.unwrap_or(0), keep.dark_elixir),
    };
    has.saturating_sub(keep)
}

impl Screen {
    /// Does what's wanted there, and tells how long it can wait.
    pub(super) async fn visit_capital(
        &mut self,
        wanted: &Capital,
        upgrades: &Upgrades,
        keep: Keep,
    ) -> Result<Duration, Error> {
        self.doing(Doing::Capital);
        self.home().await?;
        let mut fine = true;
        if wanted.collect || wanted.craft.is_some() {
            let stored = self.stored().await?;
            let free = self.free_builders().await?.unwrap_or(0);
            let order = wanted.craft.zip(stored).map(|(craft, stored)| Order {
                resource: craft.into(),
                // Upgrades that are saved for come first.
                left: if self.notes.upgrades.saves_up(craft.into()) {
                    0
                } else {
                    spare(craft, stored, keep)
                },
                builders: free.saturating_sub(upgrades.reserved),
            });
            fine = self.visit_forge(wanted.collect, order).await?;
        }
        if wanted.contribute {
            let done = self.contribute().await;
            // Also after something went wrong, because no other way leads home.
            self.leave_capital().await?;
            fine &= done?;
        }
        Ok(if fine { DAY } else { FAILED })
    }

    /// Moves the shore into view and says where something there is.
    pub(super) async fn at_shore(
        &mut self,
        place: fn(&Frame) -> Option<(f64, f64)>,
    ) -> Result<Option<(f64, f64)>, Error> {
        self.home().await?;
        self.zoom_out().await?;
        for by in [(0.0, 0.0), (0.2, -0.45), (0.0, -0.3), (0.2, 0.15)] {
            if by != (0.0, 0.0) {
                self.drag_map(by).await?;
                self.pause(0.6, 0.9).await;
            }
            if let Some(at) = self.still_place(place).await? {
                return Ok(Some(at));
            }
        }
        Ok(None)
    }

    /// `false` if there's no Forge.
    async fn visit_forge(&mut self, collect: bool, order: Option<Order>) -> Result<bool, Error> {
        let Some((x, y)) = self.at_shore(capital::forge).await? else {
            info!("Found no Forge");
            return Ok(true);
        };
        self.tap(x, y, 0.015, 0.015).await?;
        let open =
            |frame: &_, known: &Known| capital::is_forge(frame, &known.lettering).then_some(());
        if self.until(OPENS, open).await?.is_none() {
            return Err(missing("the Forge's window"));
        }
        self.pause(0.5, 1.0).await;
        let frame = self.device.frame().await?;
        if collect && let Some((x, y)) = capital::collect(&frame, &self.known.lettering) {
            self.tap(x, y, 0.06, 0.02).await?;
            self.pause(1.0, 1.6).await;
            info!("Collected from the Forge");
        }
        if let Some(order) = order {
            self.craft(order).await?;
        }
        self.home().await?;
        Ok(true)
    }

    /// Lets builders make Capital Gold, for as long as there's enough for it. Without that the game
    /// would ask for gems, so nothing is started that isn't sure.
    async fn craft(&mut self, mut order: Order) -> Result<(), Error> {
        while order.builders > 0 {
            let button = |frame: &_, known: &Known| capital::craft(frame, &known.lettering);
            let Some((x, y)) = self.until_sure(OPENS, button).await? else {
                return Ok(());
            };
            self.tap(x, y, 0.05, 0.02).await?;
            let window = |frame: &_, known: &Known| capital::crafting(frame, &known.lettering);
            let Some(mut shown) = self.until_sure(OPENS, window).await? else {
                return Ok(());
            };
            if shown.resource != order.resource {
                let frame = self.device.frame().await?;
                let Some((x, y)) = capital::pay_with(&frame, order.resource) else {
                    return Ok(());
                };
                self.pause(0.4, 0.8).await;
                self.tap(x, y, 0.04, 0.04).await?;
                self.pause(0.6, 1.0).await;
                let Some(now) = self.until_sure(OPENS, window).await? else {
                    return Ok(());
                };
                shown = now;
            }
            // A price of nothing was misread.
            let price = shown.price.filter(|price| *price > 0);
            let Some(price) =
                price.filter(|price| shown.resource == order.resource && *price <= order.left)
            else {
                return Ok(());
            };
            self.pause(0.4, 0.9).await;
            self.tap(shown.start.0, shown.start.1, 0.05, 0.02).await?;
            self.pause(1.2, 1.8).await;
            // Only the Forge is left if that worked.
            let frame = self.device.frame().await?;
            let lettering = &self.known.lettering;
            if !capital::is_forge(&frame, lettering)
                || capital::crafting(&frame, lettering).is_some()
            {
                return Ok(());
            }
            info!("Crafting Capital Gold for {price} {}", order.resource);
            order.left -= price;
            order.builders -= 1;
        }
        Ok(())
    }

    /// Gives all Capital Gold, first for what the clan has begun. `false` if there's no way there
    /// or nothing takes it.
    async fn contribute(&mut self) -> Result<bool, Error> {
        if !self.fly_to_capital().await? {
            return Ok(true);
        }
        let mut given = false;
        for name in capital::DISTRICTS {
            let frame = self.device.frame().await?;
            let lettering = &self.known.lettering;
            if capital::gold(&frame, lettering).is_some_and(|gold| gold < LEAST) {
                return Ok(true);
            }
            let Some((x, y)) = capital::district(&frame, lettering, name) else {
                continue;
            };
            self.tap(x, y, 0.02, 0.02).await?;
            // One that's still locked stays closed.
            if !self.arrived_at(Shown::District).await? {
                continue;
            }
            self.pause(0.8, 1.5).await;
            let more = self.contribute_here(name, &mut given).await?;
            if !more {
                return Ok(true);
            }
            let (x, y) = capital::leave(&self.device.frame().await?);
            self.tap(x, y, 0.03, 0.03).await?;
            if !self.arrived_at(Shown::Map).await? {
                return Ok(given);
            }
            self.pause(0.8, 1.5).await;
        }
        Ok(given)
    }

    /// Gives in the open district. `false` once there's nothing left to give.
    async fn contribute_here(&mut self, district: &str, given: &mut bool) -> Result<bool, Error> {
        // Rows that don't take anything are passed over.
        let mut row = 0;
        for _ in 0..GIFTS {
            let frame = self.device.frame().await?;
            let before = capital::gold(&frame, &self.known.lettering);
            if before.is_some_and(|gold| gold < LEAST) {
                return Ok(false);
            }
            if capital::rows(&frame, &self.known.lettering).is_none() {
                let (x, y) = capital::list(&frame);
                self.tap(x, y, 0.08, 0.02).await?;
            }
            let rows = |frame: &_, known: &Known| capital::rows(frame, &known.lettering);
            let Some(rows) = self.until_sure(OPENS, rows).await? else {
                return Ok(true);
            };
            let Some((x, y)) = rows.get(row) else {
                return Ok(true);
            };
            self.pause(0.4, 0.8).await;
            self.tap(*x, *y, 0.05, 0.01).await?;
            self.pause(1.0, 1.5).await;
            let button = |frame: &_, known: &Known| capital::upgrade(frame, &known.lettering);
            let Some((x, y)) = self.until(OPENS, button).await? else {
                row += 1;
                continue;
            };
            self.tap(x, y, 0.04, 0.03).await?;
            self.pause(0.8, 1.3).await;
            let button = |frame: &_, known: &Known| capital::contribute(frame, &known.lettering);
            let Some((x, y)) = self.until(OPENS, button).await? else {
                row += 1;
                self.close_window().await?;
                continue;
            };
            self.pause(0.4, 1.0).await;
            self.tap(x, y, 0.05, 0.02).await?;
            self.pause(1.5, 2.2).await;
            self.close_window().await?;
            let after = capital::gold(&self.device.frame().await?, &self.known.lettering);
            match (before, after) {
                (Some(before), Some(after)) if after < before => {
                    *given = true;
                    let gave = before - after;
                    info!("Gave {gave} Capital Gold in {district}");
                }
                _ => row += 1,
            }
        }
        Ok(true)
    }

    /// Closes what's over a district.
    pub(super) async fn close_window(&mut self) -> Result<(), Error> {
        for _ in 0..3 {
            let look = self.look().await?;
            if capital::shown(&look.frame, &self.known.lettering).is_some()
                && !look
                    .words
                    .iter()
                    .any(|seen| seen.word == Word::Close && seen.lit)
            {
                return Ok(());
            }
            self.go(&look, Word::Close).await?;
            self.pause(0.8, 1.2).await;
        }
        Ok(())
    }

    pub(super) async fn arrived_at(&mut self, place: Shown) -> Result<bool, Error> {
        let there = |frame: &_, known: &Known| {
            (capital::shown(frame, &known.lettering) == Some(place)).then_some(())
        };
        Ok(self.until(TRAVELS, there).await?.is_some())
    }

    pub(super) async fn leave_capital(&mut self) -> Result<(), Error> {
        for _ in 0..4 {
            self.close_window().await?;
            let frame = self.device.frame().await?;
            if capital::shown(&frame, &self.known.lettering).is_none() {
                break;
            }
            let (x, y) = capital::leave(&frame);
            self.tap(x, y, 0.03, 0.03).await?;
            self.pause(3.0, 4.5).await;
        }
        self.home().await
    }
}
