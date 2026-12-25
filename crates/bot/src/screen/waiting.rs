//! Waits until something is on the screen. Everything the game shows takes a moment, and some
//! of it slides in.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::scene;
use tracing::warn;

use crate::known::Known;
use crate::record;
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
            let found = self.find_here(&frame, &find);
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
        let (start, mut last) = (Instant::now(), None);
        while start.elapsed() < time {
            let frame = self.device.frame().await?;
            let found = self.find_here(&frame, &find);
            if found.is_some() && found == last {
                return Ok(found);
            }
            last = found;
            self.pause(0.1, 0.2).await;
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

    /// Where it's known to be, or as far off as the last window that was moved. The next one that
    /// belongs to it mostly is, too.
    fn find_here<T>(&self, frame: &Frame, find: impl Fn(&Frame, &Known) -> Option<T>) -> Option<T> {
        find(frame, &self.known).or_else(|| {
            let moved = (self.window_moved != (0, 0)).then_some(self.window_moved)?;
            find(&frame.clone().with_moved(moved), &self.known)
        })
    }

    /// The last try: an update of the game can have moved it.
    fn find_around<T>(
        &mut self,
        frame: &Frame,
        find: impl Fn(&Frame, &Known) -> Option<T>,
    ) -> Option<T> {
        let known = &self.known;
        let find = |frame: &Frame| find(frame, known).map(|found| (found, frame.moved));
        let ((found, moved), (x, y)) = scene::around(frame, find)?;
        self.window_moved = moved;
        record::keep("moved", frame);
        warn!("A window is {x}, {y} pixels from its usual place");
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
