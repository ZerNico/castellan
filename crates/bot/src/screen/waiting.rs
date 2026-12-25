//! Waits until something is on the screen. Everything the game shows takes a moment, and some
//! of it slides in.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::scene;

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
            let frame = self.device.frame().await?;
            let found = find(&frame, &self.known);
            if found.is_some() {
                return Ok(found);
            }
            if start.elapsed() > time {
                return Ok(self.find_around(&frame, find));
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
        if let Some(found) = self.until_sure(time, &find).await? {
            return Ok(Some(found));
        }
        let frame = self.device.frame().await?;
        Ok(self.find_around(&frame, find))
    }

    /// Like `until_still`, but only where it's known to be. For buttons that could ask for gems
    /// if they aren't what they seem.
    pub async fn until_sure<T: PartialEq>(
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

    /// The last try: an update of the game can have moved it.
    fn find_around<T>(
        &mut self,
        frame: &Frame,
        find: impl Fn(&Frame, &Known) -> Option<T>,
    ) -> Option<T> {
        let known = &self.known;
        let (found, (x, y)) = scene::around(frame, |frame| find(frame, known))?;
        self.log(format!("Found something {x}, {y} from its usual place"));
        Some(found)
    }

    /// Whether something is gone after so much time at most.
    pub async fn until_gone<T>(
        &mut self,
        time: Duration,
        find: impl Fn(&Frame, &Known) -> Option<T>,
    ) -> Result<bool, Error> {
        let start = Instant::now();
        while start.elapsed() < time {
            if find(&self.device.frame().await?, &self.known).is_none() {
                return Ok(true);
            }
            self.pause(0.1, 0.2).await;
        }
        Ok(false)
    }
}
