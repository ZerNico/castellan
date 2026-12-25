//! Keeps super troops active, for dark elixir. Potions and gems are never used.

use std::time::Duration;

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Lettering;
use coc_vision::scene::{Place, middle};
use coc_vision::screens::supers;
use tracing::{debug, info, warn};

use super::EVERY_ROUND;
use crate::config::SuperTroops;
use crate::report::Doing;
use crate::screen::Screen;
use crate::screen::building::missing;

/// How many can be active at a time.
const MOST: usize = 2;
/// How long until it looks again whether one has run out.
const AGAIN: Duration = Duration::from_secs(60 * 60);
/// How often the list is dragged at most, and from where to where.
const PAGES: usize = 5;
const LOW: Place = middle(0.0, 540.0);
const HIGH: Place = middle(0.0, 290.0);

/// A super troop there is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Super {
    pub name: String,
    /// In dark elixir.
    pub price: u32,
}

impl Screen {
    /// Activates those that are wanted and aren't yet, as far as the dark elixir goes.
    pub(super) async fn activate_supers(
        &mut self,
        settings: &SuperTroops,
    ) -> Result<Duration, Error> {
        self.home().await?;
        let mut wait = EVERY_ROUND;
        for name in settings.active.iter().take(MOST) {
            let known = self.known.supers.iter().find(|one| one.name == *name);
            let Some(Super { price, .. }) = known.cloned() else {
                continue;
            };
            let enough = price.saturating_add(settings.keep);
            let Some(before) = self.dark_elixir().await?.filter(|has| *has >= enough) else {
                // The next one can be cheaper, and this one may be active already.
                continue;
            };
            wait = AGAIN;
            self.doing(Doing::Upgrading);
            let tapped = self.activate(name, price).await?;
            self.home().await?;
            if !tapped {
                continue;
            }
            let after = self.dark_elixir().await?;
            if after.is_some_and(|after| after < before) {
                info!("Activated {name} for {price} dark elixir");
            } else {
                warn!("{name} wasn't activated, trying again in an hour");
            }
        }
        Ok(wait)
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
        if active.ok_or_else(|| missing("the super troops"))? >= MOST {
            debug!("{MOST} super troops are active");
            return Ok(false);
        }
        let mut page = 0;
        let (x, y) = loop {
            let frame = self.device.frame().await?;
            if let Some(card) = supers::card(&frame, &self.known.lettering, name) {
                break card;
            }
            if page == PAGES {
                return Err(missing(name));
            }
            page += 1;
            self.pull_places(LOW, HIGH).await?;
            self.pause(0.5, 0.9).await;
        };
        self.tap(x, y, 0.08, 0.06).await?;
        let all: Vec<String> = self.known.supers.iter().map(|s| s.name.clone()).collect();
        // First on its page, then in a window that asks once more.
        let page = |frame: &Frame, lettering: &Lettering| {
            supers::activate(frame, lettering, &all, name, price)
        };
        let asks = |frame: &Frame, lettering: &Lettering| supers::confirm(frame, lettering, price);
        if !self.press_button(page).await? {
            debug!("{name} can't be activated now");
            return Ok(false);
        }
        if !self.press_button(asks).await? {
            return Err(missing("the button that activates a super troop"));
        }
        Ok(true)
    }
}
