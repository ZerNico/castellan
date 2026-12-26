//! Finds the way home from any screen.

use std::time::{Duration, Instant};

use coc_device::{Error, Signer};
use coc_vision::Word;
use coc_vision::scene::{Place, middle};
use coc_vision::screens::{capital, daily, speech};
use tracing::{debug, warn};

use crate::record;
use crate::screen::view::View;
use crate::screen::{Look, Screen};

/// The game's package.
pub const GAME: &str = "com.supercell.clashofclans";
/// What Supercell signs it with, as it says itself at
/// <https://link.clashofclans.com/.well-known/assetlinks.json>.
pub const SIGNER: Signer = [
    0x9e, 0xa1, 0x46, 0xd9, 0x35, 0xc0, 0xbe, 0x2e, 0x4b, 0x57, 0x63, 0x96, 0xe6, 0xa5, 0xe1, 0xde,
    0x6d, 0xcb, 0x69, 0xa7, 0x1a, 0xf4, 0xe4, 0x17, 0xb0, 0xa5, 0xb8, 0xfe, 0x8e, 0x0d, 0x4d, 0x9c,
];
/// How long it takes from the Clan Capital to the village.
const LEAVES: Duration = Duration::from_secs(3);
/// How long a screen may stay unknown before something is done about it.
pub const PATIENCE: Duration = Duration::from_secs(6);

/// Where a chest is that wants to be tapped open.
const CHEST: Place = middle(-11.4, 320.0);
/// Where something new is shown.
const NEWS: Place = middle(0.0, 310.0);
/// How often the same screen may come back after it was closed. Introductions have several
/// bubbles. After that its button isn't where the bot thinks.
const STUCK: usize = 12;

impl Screen {
    /// Taps a word and gives the game a moment.
    pub async fn go(&mut self, look: &Look, word: Word) -> Result<(), Error> {
        self.press(look, word).await?;
        self.pause(0.4, 1.0).await;
        Ok(())
    }

    /// Gets rid of whatever is over the village.
    pub async fn clear(&mut self, look: &Look) -> Result<(), Error> {
        // These two come all the time.
        if !matches!(look.view, View::Popup | View::Result) {
            debug!("Closing {:?}", look.view);
        }
        match look.view {
            View::Result => self.go(look, Word::Return).await,
            View::StarBonus => self.go(look, Word::Claim).await,
            View::DailyReward => {
                if let Some((x, y)) = daily::claim(&look.frame) {
                    self.tap(x, y, 0.06, 0.02).await?;
                } else if !self.press(look, Word::Close).await? {
                    self.device.back().await?;
                }
                self.pause(1.0, 2.0).await;
                Ok(())
            }
            View::Introduction => {
                if let Some((x, y)) = speech::answer(&look.frame) {
                    self.tap(x, y, 0.06, 0.02).await?;
                }
                self.pause(1.0, 1.6).await;
                Ok(())
            }
            View::Reward => self.go(look, Word::Continue).await,
            View::Notice => self.go(look, Word::Okay).await,
            View::Cart => {
                self.go(look, Word::Collect).await?;
                self.go(look, Word::Close).await
            }
            View::SkipChest => self.go(look, Word::Yes).await,
            View::Chest => {
                // It opens after four, sooner than waiting for a way to skip it.
                for _ in 0..4 {
                    self.tap_place(CHEST, 0.1, 0.1).await?;
                    self.pause(0.5, 0.9).await;
                }
                Ok(())
            }
            View::Unlocked => {
                self.tap_place(NEWS, 0.2, 0.1).await?;
                self.pause(0.8, 1.4).await;
                Ok(())
            }
            View::Popup | View::Army if self.press(look, Word::Close).await? => {
                self.pause(0.4, 1.0).await;
                Ok(())
            }
            _ => {
                self.device.back().await?;
                self.pause(0.6, 1.2).await;
                Ok(())
            }
        }
    }

    /// Comes home from any screen. If going back doesn't help, like after the
    /// game disconnected, it's started again.
    pub async fn home(&mut self) -> Result<(), Error> {
        let start = Instant::now();
        // When the screen got unknown, and how often going back was tried.
        let (mut unknown, mut backs) = (None, 0);
        // What was closed last, and how often in a row.
        let (mut closed, mut times) = (View::Unknown, 0);
        while start.elapsed() < Duration::from_secs(240) {
            let look = self.look().await?;
            match look.view {
                View::Home => return Ok(()),
                View::BuilderHome => {
                    // Its own loop, so it isn't tried forever.
                    if !Box::pin(self.sail(true)).await? {
                        self.restart().await?;
                    }
                }
                View::Scout => self.go(&look, Word::EndBattle).await?,
                View::Battle | View::Attacked => {}
                View::Unknown | View::Result
                    if capital::shown(&look.frame, &self.known.lettering).is_some() =>
                {
                    let (x, y) = capital::leave(&look.frame);
                    self.tap(x, y, 0.03, 0.03).await?;
                    tokio::time::sleep(LEAVES).await;
                }
                View::Unknown => {
                    // It may just be loading.
                    let since = *unknown.get_or_insert_with(Instant::now);
                    if since.elapsed() > PATIENCE {
                        if backs == 2 {
                            self.restart().await?;
                            backs = 0;
                        } else {
                            self.clear(&look).await?;
                            backs += 1;
                        }
                        unknown = None;
                    }
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    continue;
                }
                view => {
                    times = if view == closed { times + 1 } else { 1 };
                    closed = view;
                    if times > STUCK {
                        self.restart().await?;
                        times = 0;
                    } else {
                        self.clear(&look).await?;
                    }
                }
            }
            unknown = None;
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Err(Error::Odd("no way home".into()))
    }

    /// Starts the game again.
    pub(crate) async fn restart(&mut self) -> Result<(), Error> {
        self.zoomed_out = false;
        warn!("Restarting the game");
        record::keep("unknown", &self.device.frame().await?);
        self.device.stop(GAME).await?;
        self.pause(1.0, 3.0).await;
        self.wake().await
    }

    /// Opens the game if it's closed, and waits until it shows something known.
    pub async fn wake(&mut self) -> Result<(), Error> {
        if !self.device.wake().await? {
            return Err(Error::Odd("The device is locked with a code".into()));
        }
        if self.awake.is_none() {
            self.awake = Some(self.device.stay_awake().await?);
        }
        if self.device.is_running(GAME).await? {
            return Ok(());
        }
        self.device.start(GAME).await?;
        self.loaded().await
    }

    /// Waits until the game shows something known, a minute at most.
    pub async fn loaded(&mut self) -> Result<(), Error> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(60) {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if self.look().await?.view != View::Unknown {
                break;
            }
        }
        Ok(())
    }
}
