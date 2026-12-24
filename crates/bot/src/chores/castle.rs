//! What the Clan Castle is for: the treasury, and troops from the clan.

use std::time::Duration;

use coc_device::Error;
use coc_vision::windows::{REQUEST, TREASURY};
use coc_vision::{battle, signs};

use super::EVERY_ROUND;
use crate::report::Doing;
use crate::screen::Screen;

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
        if self.select(CASTLE, CASTLE).await?
            && self.choose_button("Treasury").await?
            && self.use_window(&TREASURY).await?
        {
            self.log("Collected from the treasury");
        }
        self.home().await?;
        Ok(FILLS)
    }

    /// Asks the clan for troops while the castle has room, for the ones that were wished
    /// for last. That writes to the clan's chat.
    pub(super) async fn request_troops(&mut self) -> Result<Duration, Error> {
        self.home().await?;
        self.zoom_out().await?;
        if !signs::shown(&self.device.frame().await?, &self.known.signs, "Request") {
            return Ok(ROOM);
        }
        self.doing(Doing::Collecting);
        if self.select(CASTLE, CASTLE).await?
            && self.choose_button("Request").await?
            && self.use_window(&REQUEST).await?
        {
            self.log("Asked the clan for troops");
        }
        self.home().await?;
        Ok(ROOM)
    }
}
