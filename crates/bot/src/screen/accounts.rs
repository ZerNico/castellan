//! Switches between the accounts that are signed in on a device.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::scene::{Place, left};
use coc_vision::screens::accounts::{self, Card};
use coc_vision::screens::name::{self, Match};
use coc_vision::{Seen, Word};

use crate::known::Known;
use crate::report::Doing;
use crate::screen::Screen;

/// The profile at home.
const PROFILE: Place = left(60.0, 71.0);
/// Closes the list of accounts.
const CLOSE: Place = left(37.5, 42.0);
/// How long the list may take to open, and the other village to load.
const OPENS: Duration = Duration::from_secs(12);
const LOADS: Duration = Duration::from_secs(5);

impl Screen {
    /// What the signed in accounts look like in the game's list.
    pub async fn accounts(&mut self) -> Result<Vec<Frame>, Error> {
        let cards = self.open_accounts().await?;
        self.tap_place(CLOSE, 0.03, 0.03).await?;
        self.pause(0.5, 1.0).await;
        self.home().await?;
        Ok(cards.into_iter().map(|card| card.picture).collect())
    }

    /// The name of the village that's open, as a picture. `None` if two looks don't agree.
    pub async fn name(&mut self) -> Result<Option<Frame>, Error> {
        self.home().await?;
        let first = name::read(&self.device.frame().await?);
        self.pause(0.3, 0.6).await;
        let second = name::read(&self.device.frame().await?);
        let agree = |a: &Frame, b: &Frame| name::compare(a, b) == Match::Same;
        Ok(first.filter(|first| second.is_some_and(|second| agree(first, &second))))
    }

    /// Goes to an account's village. If it's the open one already, the game
    /// just loads it again, so nobody has to know which one is open. `false` if it isn't
    /// signed in any more. `tapped` is true from when the game was told to, also if something goes
    /// wrong after that.
    pub async fn switch_to(&mut self, account: &Frame, tapped: &mut bool) -> Result<bool, Error> {
        self.doing(Doing::Switching);
        let cards = self.open_accounts().await?;
        let Some(at) = accounts::find(&cards, account) else {
            self.home().await?;
            return Ok(false);
        };
        let (x, y) = cards[at].at;
        self.tap(x, y, 0.3, 0.06).await?;
        *tapped = true;
        tokio::time::sleep(LOADS).await;
        self.home().await?;
        Ok(true)
    }

    /// Waits until a word is there, and a moment longer. Tells where it is.
    async fn wait_for(&mut self, word: Word) -> Result<(f64, f64), Error> {
        let start = Instant::now();
        while start.elapsed() < OPENS {
            let look = self.look().await?;
            let found = look.words.iter().find(|seen| seen.word == word && seen.lit);
            if let Some(&Seen { at: (x, y), .. }) = found {
                self.pause(0.4, 0.8).await;
                return Ok((x as f64, y as f64));
            }
        }
        Err(Error::Odd(format!("there's no {word:?} on the screen")))
    }

    async fn open_accounts(&mut self) -> Result<Vec<Card>, Error> {
        self.home().await?;
        self.tap_place(PROFILE, 0.05, 0.05).await?;
        let (x, y) = self.wait_for(Word::Settings).await?;
        self.tap(x, y, 0.03, 0.03).await?;
        self.pause(1.0, 1.6).await;
        let button = |frame: &_, known: &Known| accounts::switch(frame, &known.lettering);
        let Some((x, y)) = self.until_still(OPENS, button).await? else {
            return Err(Error::Odd("there's no button to switch accounts".into()));
        };
        self.tap(x, y, 0.03, 0.03).await?;
        self.pause(1.0, 1.6).await;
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
        Err(Error::Odd(
            "the game shows no accounts with Supercell ID".into(),
        ))
    }
}
