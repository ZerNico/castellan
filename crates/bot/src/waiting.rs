//! Waits until something is on the screen. Everything the game shows takes a moment, and some
//! of it slides in.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;

use crate::known::Known;
use crate::screen::Screen;

impl Screen {
    /// What's found first. `None` if there's nothing after so much time.
    pub async fn until<T>(
        &mut self,
        time: Duration,
        find: impl Fn(&Frame, &Known) -> Option<T>,
    ) -> Result<Option<T>, Error> {
        let start = Instant::now();
        loop {
            let found = find(&self.device.frame().await?, &self.known);
            if found.is_some() || start.elapsed() > time {
                return Ok(found);
            }
            self.pause(0.1, 0.2).await;
        }
    }

    /// The same for what moves at first: two looks in a row have to find it just the same.
    pub async fn until_still<T: PartialEq>(
        &mut self,
        time: Duration,
        find: impl Fn(&Frame, &Known) -> Option<T>,
    ) -> Result<Option<T>, Error> {
        let (start, mut last) = (Instant::now(), None);
        while start.elapsed() < time {
            let found = find(&self.device.frame().await?, &self.known);
            if found.is_some() && found == last {
                return Ok(found);
            }
            last = found;
            self.pause(0.1, 0.2).await;
        }
        Ok(None)
    }
}
