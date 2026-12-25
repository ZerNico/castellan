//! Loads one of the armies the player has saved in the game.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::screens::recipes::{self, Imported, Saves};
use coc_vision::screens::windows::DELETE_RECIPE;
use humantouch::Point;
use tracing::{info, warn};

use crate::config::Army;
use crate::known::Known;
use crate::report::Event;
use crate::screen::Screen;
use crate::screen::home::GAME;

/// How far to scroll at once, in parts of the screen's height. That's less than an army is high:
/// all of them look the same, so more couldn't be told from not moving at all.
const SCROLL: f64 = 0.25;
/// The same on the way to an end, where nothing is counted. They're different, because one alone
/// can go by exactly some armies.
const SWIPES: [f64; 2] = [0.56, 0.37];
/// How long the window and the list may take to show.
const OPENS: Duration = Duration::from_secs(6);
/// How long to look for something that's most likely there.
const SHOWS: Duration = Duration::from_secs(2);
/// How long until it's tried again after it didn't work.
const AGAIN: Duration = Duration::from_secs(30 * 60);
/// More than anyone can save.
const MOST: usize = 40;
/// How often to scroll at most, a bit more than twice for each.
const SCROLLS: usize = 100;

type Buttons = Vec<(f64, f64)>;

impl Screen {
    /// Sets an army from a link, unless it's set already. The game only takes them as a recipe, so
    /// it's saved at the first empty place, used, and deleted again.
    pub async fn set_army(&mut self, army: &Army) -> Result<(), Error> {
        let Army::Link { code } = army else {
            return Ok(());
        };
        let failed = self.notes.army_failed;
        if self.notes.army.as_ref() == Some(army) || failed.is_some_and(|at| at.elapsed() < AGAIN) {
            return Ok(());
        }
        self.home().await?;
        self.device.open_link(GAME, &Army::link(code)).await?;
        let set = self.save_shared().await? && self.use_last().await?;
        if set {
            info!("Set the army");
            self.notes.army = Some(army.clone());
            self.notes.army_failed = None;
        } else {
            warn!(
                "Can't set the army, using the one in the game. It takes an empty place for a recipe"
            );
            // Once is enough to tell.
            if self.notes.army_failed.replace(Instant::now()).is_none() {
                let text = "Can't set the army. It takes an empty place for a saved army";
                self.report(Event::Trouble(text.into()));
            }
        }
        self.home().await
    }

    /// Saves the army that was shared at the first empty place, which is after all others.
    async fn save_shared(&mut self) -> Result<bool, Error> {
        let open = |frame: &_, known: &Known| recipes::saves(frame, &known.lettering);
        if self.until_still(OPENS, open).await?.is_none() {
            return Ok(false);
        }
        let (mut last, mut same) = (Vec::new(), 0);
        let mut past = false;
        for turn in 0..MOST {
            let Some(Saves { at, free }) = self.until_still(OPENS, open).await? else {
                return Ok(false);
            };
            if let Some(&(x, y)) = at.last().filter(|_| free) {
                self.tap(x, y, 0.08, 0.05).await?;
                let tab = |frame: &_, known: &Known| recipes::tab(frame, &known.lettering);
                return Ok(self.until_still(OPENS, tab).await?.is_some());
            }
            // Only places that can't be used yet are left, so it went past the empty one.
            past |= at.is_empty();
            if past {
                self.scroll(-SCROLL).await?;
                continue;
            }
            same = if self.stays(&last, &at) { same + 1 } else { 0 };
            if same == SWIPES.len() {
                break;
            }
            last = at;
            self.scroll(SWIPES[turn % SWIPES.len()]).await?;
        }
        Ok(false)
    }

    /// Uses the last recipe, which was just saved, and deletes it.
    async fn use_last(&mut self) -> Result<bool, Error> {
        let Some(Imported { button: (x, y), .. }) = self.imported().await? else {
            return Ok(false);
        };
        self.tap(x, y, 0.05, 0.03).await?;
        // Then it's on the tab with the army.
        let tab = |frame: &_, known: &Known| recipes::tab(frame, &known.lettering);
        self.pause(0.8, 1.2).await;
        if let Some((x, y)) = self.until_still(OPENS, tab).await? {
            self.tap(x, y, 0.1, 0.03).await?;
            if let Some(Imported { trash: (x, y), .. }) = self.imported().await? {
                self.tap(x, y, 0.02, 0.02).await?;
                self.use_window(&DELETE_RECIPE).await?;
            }
        }
        Ok(true)
    }

    /// The army from a link, which is the last one. It has to be the end of the list, because
    /// another one further up can have the same name. Nothing if the last one is the user's own.
    async fn imported(&mut self) -> Result<Option<Imported>, Error> {
        let find = |frame: &_, known: &Known| recipes::imported(frame, &known.lettering);
        self.last_button().await?;
        self.until_still(SHOWS, find).await
    }

    /// Loads the army at a place in the list, from 0. Has to be on the screen
    /// with the army, and is there again afterwards. `false` if there's no such
    /// army.
    pub async fn load_army(&mut self, place: usize) -> Result<bool, Error> {
        // The window slides in, and doesn't take taps until it stands still.
        let tab = |frame: &_, known: &Known| recipes::tab(frame, &known.lettering);
        let Some((x, y)) = self.until_still(OPENS, tab).await? else {
            return Ok(false);
        };
        self.tap(x, y, 0.1, 0.03).await?;
        self.pause(0.8, 1.3).await;
        self.scroll_to_end(-1.0).await?;
        let (start, mut buttons) = (Instant::now(), self.buttons().await?);
        while buttons.is_empty() && start.elapsed() < OPENS {
            buttons = self.buttons().await?;
        }
        let mut scrolled = 0.0;
        for _ in 0..SCROLLS {
            let layout = self.layout();
            let found = buttons
                .iter()
                .find(|(_, y)| recipes::place(*y, scrolled, layout) == place);
            if let Some((x, y)) = found {
                self.tap(*x, *y, 0.05, 0.03).await?;
                self.pause(1.2, 1.8).await;
                return Ok(true);
            }
            self.scroll(SCROLL).await?;
            let next = self.buttons().await?;
            let expected = SCROLL * self.height();
            let by = recipes::scrolled(&buttons, &next, expected, layout);
            // Nothing but empty places, or the end.
            let Some(by) = by.filter(|by| *by > 0.03 * self.height()) else {
                break;
            };
            scrolled += by;
            buttons = next;
        }
        Ok(false)
    }

    /// Scrolls the list of recipes until it doesn't move any more: down with 1, up with -1.
    async fn scroll_to_end(&mut self, way: f64) -> Result<(), Error> {
        let (mut last, mut same) = (self.buttons().await?, 0);
        for turn in 0..MOST {
            self.scroll(way * SWIPES[turn % SWIPES.len()]).await?;
            let now = self.buttons().await?;
            same = if self.stays(&last, &now) { same + 1 } else { 0 };
            // Below the last army are only empty places.
            if same == SWIPES.len() || way > 0.0 && now.is_empty() {
                break;
            }
            last = now;
        }
        Ok(())
    }

    /// Shows the last army, at the top if there are empty places below it.
    async fn last_button(&mut self) -> Result<(), Error> {
        self.scroll_to_end(1.0).await?;
        for _ in 0..SCROLLS {
            if !self.buttons().await?.is_empty() {
                break;
            }
            self.scroll(-SCROLL).await?;
        }
        Ok(())
    }

    /// Whether a list didn't move. At its end it springs back, but not always to the same pixel.
    fn stays(&self, before: &Buttons, now: &Buttons) -> bool {
        let near = |(a, b): (&(f64, f64), &(f64, f64))| (a.1 - b.1).abs() < 0.015 * self.height();
        !now.is_empty() && now.len() == before.len() && now.iter().zip(before).all(near)
    }

    /// The buttons to use an army, once the list stands still.
    async fn buttons(&mut self) -> Result<Buttons, Error> {
        let mut last = None;
        for _ in 0..12 {
            let frame = self.device.frame().await?;
            let now = recipes::uses(&frame, &self.known.lettering);
            if last.as_ref() == Some(&now) {
                return Ok(now);
            }
            last = Some(now);
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        Ok(last.unwrap_or_default())
    }

    /// Scrolls the list down by a part of the screen's height, or up if it's
    /// negative.
    async fn scroll(&mut self, by: f64) -> Result<(), Error> {
        let (x, middle) = (self.width() * 0.45, self.height() * 0.55);
        let half = by * self.height() / 2.0;
        let (from, to) = (Point::new(x, middle + half), Point::new(x, middle - half));
        self.pull(from, to).await
    }
}
