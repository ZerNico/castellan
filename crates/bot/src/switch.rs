//! Switches between the accounts that are signed in on a device.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Word;
use coc_vision::accounts::{self, Card};

use crate::report::Doing;
use crate::screen::Screen;

/// Where to tap, in units: the profile from the top left corner, and the tab
/// with the settings and the button to switch from the top middle.
const PROFILE: (f64, f64) = (60.0, 71.0);
const SETTINGS: (f64, f64) = (330.7, 53.0);
const SWITCH: (f64, f64) = (180.4, 121.8);
/// Closes the list of accounts, from the top left corner.
const CLOSE: (f64, f64) = (37.5, 42.0);
/// How long the list may take to open, and the other village to load.
const OPENS: Duration = Duration::from_secs(12);
const LOADS: Duration = Duration::from_secs(5);

impl Screen {
    /// What the signed in accounts look like in the game's list.
    pub async fn accounts(&mut self) -> Result<Vec<Frame>, Error> {
        let cards = self.open_accounts().await?;
        let unit = self.unit();
        self.tap(CLOSE.0 * unit, CLOSE.1 * unit, 0.03, 0.03).await?;
        self.pause(0.5, 1.0).await;
        self.home().await?;
        Ok(cards.into_iter().map(|card| card.picture).collect())
    }

    /// Goes to an account's village. If it's the open one already, the game
    /// just loads it again, so nobody has to know which one is open. `false` if it isn't
    /// signed in any more.
    pub async fn switch_to(&mut self, account: &Frame) -> Result<bool, Error> {
        self.doing(Doing::Switching);
        let cards = self.open_accounts().await?;
        let Some(at) = accounts::find(&cards, account) else {
            self.home().await?;
            return Ok(false);
        };
        let (x, y) = cards[at].at;
        self.tap(x, y, 0.3, 0.06).await?;
        tokio::time::sleep(LOADS).await;
        self.home().await?;
        Ok(true)
    }

    /// Waits until a word is there, and a moment longer.
    async fn wait_for(&mut self, word: Word) -> Result<(), Error> {
        let start = Instant::now();
        while start.elapsed() < OPENS {
            let look = self.look().await?;
            if look.words.iter().any(|seen| seen.word == word && seen.lit) {
                self.pause(0.4, 0.8).await;
                return Ok(());
            }
        }
        Err(Error::Odd(format!("there's no {word:?} on the screen")))
    }

    async fn open_accounts(&mut self) -> Result<Vec<Card>, Error> {
        self.home().await?;
        let (unit, middle) = (self.unit(), self.width() / 2.0);
        self.tap(PROFILE.0 * unit, PROFILE.1 * unit, 0.05, 0.05)
            .await?;
        for (x, y) in [SETTINGS, SWITCH] {
            self.wait_for(Word::Settings).await?;
            self.tap(middle + x * unit, y * unit, 0.03, 0.03).await?;
            self.pause(1.0, 1.6).await;
        }
        // It's loaded from the internet and slides in, so it has to stand still.
        let (start, mut last) = (Instant::now(), Vec::new());
        while start.elapsed() < OPENS {
            let cards = accounts::read(&self.device.frame().await?);
            let places: Vec<_> = cards.iter().map(|card| card.at.1 as i64).collect();
            if !cards.is_empty() && places == last {
                return Ok(cards);
            }
            last = places;
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Err(Error::Odd("the list of accounts didn't open".into()))
    }
}
