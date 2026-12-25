//! What the Clan Castle is for: the treasury, and troops from the clan.

use std::time::Duration;

use coc_device::Error;
use coc_vision::screens::battle;
use coc_vision::screens::windows::{REQUEST, REQUEST_FIELD, TREASURY, request_says};
use coc_vision::text::signs;
use tracing::info;

use super::EVERY_ROUND;
use crate::report::Doing;
use crate::screen::Screen;
use crate::screen::building::missing;

/// What the detector and the game call it.
const CASTLE: &str = "Clan Castle";
/// How long until the treasury is looked at again. War and star bonuses fill it slowly.
const FILLS: Duration = Duration::from_secs(60 * 60);
/// How often to look whether the castle has room. The game itself lets some minutes pass
/// between two requests.
const ROOM: Duration = Duration::from_secs(5 * 60);

impl Screen {
    /// Empties the treasury once gold and elixir are both below some percent of what fits.
    pub(super) async fn collect_treasury(&mut self, below: u32) -> Result<Duration, Error> {
        self.home().await?;
        let fills = battle::fills(&self.device.frame().await?);
        if fills
            .iter()
            .take(2)
            .any(|fill| fill * 100.0 >= below.into())
        {
            return Ok(EVERY_ROUND);
        }
        self.doing(Doing::Collecting);
        if !self.select(CASTLE, CASTLE).await? {
            info!("Found no {CASTLE}");
            self.home().await?;
            return Ok(FILLS);
        }
        self.choose_button("Treasury").await?;
        if self.use_opened(&TREASURY).await? {
            info!("Collected from the treasury");
        }
        self.home().await?;
        Ok(FILLS)
    }

    /// Asks the clan for troops while the castle has room, for the ones that were wished
    /// for last. That writes to the clan's chat, with a text if there's one.
    pub(super) async fn request_troops(&mut self, text: &str) -> Result<Duration, Error> {
        self.home().await?;
        // Its sign is gone while it's selected, like after the treasury.
        if self.is_selected(CASTLE).await? {
            self.let_go().await?;
        }
        self.zoom_out().await?;
        if !signs::shown(&self.device.frame().await?, &self.known.signs, "Request") {
            return Ok(ROOM);
        }
        self.doing(Doing::Collecting);
        self.select_castle().await?;
        self.choose_button("Request").await?;
        self.write_request(text).await?;
        if self.use_opened(&REQUEST).await? {
            info!("Asked the clan for troops");
        }
        self.home().await?;
        Ok(ROOM)
    }

    async fn select_castle(&mut self) -> Result<(), Error> {
        let found = self.select(CASTLE, CASTLE).await?;
        found
            .then_some(())
            .ok_or_else(|| missing("the Clan Castle"))
    }

    /// Changes what the request that's open says. An error if that didn't work, so nobody gets
    /// an old text.
    async fn write_request(&mut self, text: &str) -> Result<(), Error> {
        let open = |frame: &_, lettering: &_| REQUEST.button(frame, lettering);
        if text.is_empty() {
            return Ok(());
        }
        if self.wait_for_button(open).await?.is_none() {
            return Err(missing("the request's window"));
        }
        self.tap_place(REQUEST_FIELD, 0.3, 0.04).await?;
        self.pause(1.2, 1.8).await;
        // The field empties once it's tapped.
        for word in text.split_inclusive(' ') {
            self.device.write(word).await?;
            self.pause(0.1, 0.4).await;
        }
        self.device.enter().await?;
        let written = self.wait_for_button(open).await?.is_some()
            && request_says(&self.device.frame().await?, &self.known.signs, text);
        if !written {
            return Err(Error::Odd("can't write the request's text".into()));
        }
        Ok(())
    }
}
