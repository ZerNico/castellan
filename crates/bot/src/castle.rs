//! What the Clan Castle is for: the treasury, and troops from the clan.

use std::time::Duration;

use coc_device::Error;
use coc_vision::windows::{REQUEST, TREASURY};
use coc_vision::{battle, signs};

use crate::due::Chore;
use crate::report::Doing;
use crate::screen::Screen;

/// What the detector and the game call it.
const CASTLE: &str = "Clan Castle";
/// How long until the treasury is looked at again. War and star bonuses fill it slowly.
const TREASURY_AGAIN: Duration = Duration::from_secs(60 * 60);
/// How often to look whether the castle has room. The game itself lets some minutes pass
/// between two requests.
const REQUEST_AGAIN: Duration = Duration::from_secs(5 * 60);

impl Screen {
    /// Empties the treasury once gold and elixir are both below some percent of what fits.
    pub async fn collect_treasury(&mut self, below: u32) -> Result<(), Error> {
        if !self.due.is(Chore::Treasury) {
            return Ok(());
        }
        self.home().await?;
        let fills = battle::fills(&self.device.frame().await?);
        if fills
            .iter()
            .take(2)
            .any(|fill| fill * 100.0 >= below.into())
        {
            return Ok(());
        }
        self.due.again(Chore::Treasury, TREASURY_AGAIN);
        self.doing(Doing::Collecting);
        if self.select(CASTLE, CASTLE).await?
            && self.choose_button("Treasury").await?
            && self.use_window(&TREASURY).await?
        {
            self.log("Collected from the treasury");
        }
        self.home().await
    }

    /// Asks the clan for troops while the castle has room, for the ones that were wished
    /// for last. That writes to the clan's chat.
    pub async fn request_troops(&mut self) -> Result<(), Error> {
        if !self.due.is(Chore::Request) {
            return Ok(());
        }
        self.due.again(Chore::Request, REQUEST_AGAIN);
        self.home().await?;
        self.zoom_out().await?;
        if !signs::shown(&self.device.frame().await?, &self.known.signs, "Request") {
            return Ok(());
        }
        self.doing(Doing::Collecting);
        if self.select(CASTLE, CASTLE).await?
            && self.choose_button("Request").await?
            && self.use_window(&REQUEST).await?
        {
            self.log("Asked the clan for troops");
        }
        self.home().await
    }
}
