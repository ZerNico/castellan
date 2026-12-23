//! Keeps super troops active, for dark elixir. Potions and gems are never used.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::{Lettering, supers};
use humantouch::Point;

use crate::config::SuperTroops;
use crate::record;
use crate::report::Doing;
use crate::screen::Screen;

/// How many can be active at a time.
const MOST: usize = 2;
/// How long until it looks again whether one has run out.
const AGAIN: Duration = Duration::from_secs(60 * 60);
/// How long a window may take to open.
const OPENS: Duration = Duration::from_secs(4);
/// How often the list is dragged at most, and from where to where, in units.
const PAGES: usize = 5;
const DRAG: (f64, f64) = (540.0, 290.0);

/// A super troop there is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Super {
    pub name: String,
    /// In dark elixir.
    pub price: u32,
}

impl Screen {
    /// Activates those that are wanted and aren't yet, as far as the dark elixir goes.
    pub async fn activate_supers(&mut self, settings: &SuperTroops) -> Result<(), Error> {
        let looked = self.upgrades.supers;
        if settings.active.is_empty() || looked.is_some_and(|at| at.elapsed() < AGAIN) {
            return Ok(());
        }
        self.home().await?;
        for name in settings.active.iter().take(MOST) {
            let known = self.known.supers.iter().find(|one| one.name == *name);
            let Some(Super { price, .. }) = known.cloned() else {
                continue;
            };
            // Without enough it's tried again next time, not in an hour.
            let enough = price.saturating_add(settings.keep);
            let Some(before) = self.dark_elixir().await?.filter(|has| *has >= enough) else {
                return Ok(());
            };
            self.doing(Doing::Upgrading);
            let tapped = self.activate(name, price).await?;
            self.home().await?;
            if !tapped {
                continue;
            }
            let after = self.dark_elixir().await?;
            if after.is_some_and(|after| after < before) {
                self.log(format!("Activated {name} for {price} DarkElixir"));
            } else {
                self.log(format!("{name} wasn't activated, trying again in an hour"));
            }
        }
        self.upgrades.supers = Some(Instant::now());
        Ok(())
    }

    async fn dark_elixir(&mut self) -> Result<Option<u32>, Error> {
        Ok(self.stored().await?.and_then(|stored| stored.dark_elixir))
    }

    /// Goes to a troop's page and taps its button. `false` if there's none, because it's
    /// already active or the troop's level is too low.
    async fn activate(&mut self, name: &str, price: u32) -> Result<bool, Error> {
        self.zoom_out().await?;
        let frame = self.device.frame().await?;
        let sign = supers::sign(&frame, &self.known.signs);
        let (x, y) = sign.unwrap_or_else(|| supers::usual(&frame));
        self.tap(x, y, 0.02, 0.02).await?;
        self.pause(1.2, 1.8).await;
        let frame = self.device.frame().await?;
        let active = supers::active(&frame, &self.known.lettering);
        if active.is_none_or(|count| count >= MOST) {
            return Ok(false);
        }
        let mut page = 0;
        let (x, y) = loop {
            let frame = self.device.frame().await?;
            if let Some(card) = supers::card(&frame, &self.known.lettering, name) {
                break card;
            }
            if page == PAGES {
                return Ok(false);
            }
            page += 1;
            let (x, unit) = (self.width() / 2.0, self.unit());
            let (from, to) = (Point::new(x, DRAG.0 * unit), Point::new(x, DRAG.1 * unit));
            self.pull(from, to).await?;
            self.pause(0.5, 0.9).await;
        };
        self.tap(x, y, 0.08, 0.06).await?;
        let all: Vec<String> = self.known.supers.iter().map(|s| s.name.clone()).collect();
        // First on its page, then in a window that asks once more.
        let page = |frame: &Frame, lettering: &Lettering| {
            supers::activate(frame, lettering, &all, name, price)
        };
        let asks = |frame: &Frame, lettering: &Lettering| supers::confirm(frame, lettering, price);
        Ok(self.press_button(page).await? && self.press_button(asks).await?)
    }

    /// Taps a button once it shows up. `false` if it doesn't.
    async fn press_button(
        &mut self,
        find: impl Fn(&Frame, &Lettering) -> Option<(f64, f64)>,
    ) -> Result<bool, Error> {
        let start = Instant::now();
        while start.elapsed() < OPENS {
            self.pause(0.4, 0.8).await;
            let frame = self.device.frame().await?;
            if let Some((x, y)) = find(&frame, &self.known.lettering) {
                self.pause(0.4, 1.0).await;
                self.tap(x, y, 0.08, 0.03).await?;
                self.pause(1.0, 1.5).await;
                return Ok(true);
            }
        }
        record::keep("super", &self.device.frame().await?);
        Ok(false)
    }
}
