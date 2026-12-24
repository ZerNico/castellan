//! Loads one of the armies the player has saved in the game.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::screens::recipes;
use humantouch::Point;

use crate::known::Known;
use crate::screen::Screen;

/// How far to scroll at once, in parts of the screen's height. Less than one
/// army is high, so none is skipped.
const SCROLL: f64 = 0.28;
/// How long the window and the list may take to show.
const OPENS: Duration = Duration::from_secs(6);
/// More than anyone can save.
const MOST: usize = 40;

type Buttons = Vec<(f64, f64)>;

impl Screen {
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
        // It may still be scrolled from the last time.
        self.scroll(-2.0 * SCROLL).await?;
        let (start, mut buttons) = (Instant::now(), self.buttons().await?);
        while buttons.is_empty() && start.elapsed() < OPENS {
            buttons = self.buttons().await?;
        }
        let mut scrolled = 0.0;
        for _ in 0..MOST {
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
