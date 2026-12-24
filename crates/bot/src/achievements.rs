//! Claims what achievements give: gems and experience.

use std::time::Duration;

use coc_device::Error;
use coc_vision::profile;
use humantouch::Point;

use crate::due::Chore;
use crate::report::Doing;
use crate::screen::Screen;

/// How long until it looks again if there was nothing to claim.
const AGAIN: Duration = Duration::from_secs(6 * 60 * 60);
/// Where to tap to open the profile, in units.
const PROFILE: (f64, f64) = (60.0, 72.0);
/// From where to where the list is dragged, and how often at most.
const DRAG: (f64, f64) = (500.0, 170.0);
const PAGES: usize = 12;
/// How many rewards to claim in one go.
const MOST: usize = 60;

impl Screen {
    /// Claims all there are, if the village's picture has a badge.
    pub async fn claim_achievements(&mut self) -> Result<(), Error> {
        if !self.due.is(Chore::Achievements) {
            return Ok(());
        }
        self.home().await?;
        if !profile::has_news(&self.device.frame().await?) {
            return Ok(());
        }
        self.doing(Doing::Collecting);
        let unit = self.unit();
        self.tap(PROFILE.0 * unit, PROFILE.1 * unit, 0.05, 0.05)
            .await?;
        self.pause(1.0, 1.6).await;
        let (mut claimed, mut page) = (0, 0);
        while page < PAGES && claimed < MOST {
            let frame = self.device.frame().await?;
            if let Some(&(x, y)) = profile::claims(&frame, &self.known.lettering).first() {
                self.tap(x, y, 0.06, 0.02).await?;
                self.pause(0.8, 1.4).await;
                claimed += 1;
                continue;
            }
            // The game goes to the achievements by itself, unless another tab was open.
            if page == 0 && claimed == 0 {
                if !self.press_button(profile::tab).await? {
                    break;
                }
            } else {
                let x = self.width() / 2.0;
                let (from, to) = (Point::new(x, DRAG.0 * unit), Point::new(x, DRAG.1 * unit));
                self.pull(from, to).await?;
                self.pause(0.4, 0.8).await;
            }
            page += 1;
        }
        if claimed > 0 {
            let rewards = if claimed == 1 { "reward" } else { "rewards" };
            self.log(format!("Claimed {claimed} {rewards} for achievements"));
        } else {
            // The badge is there for something else. Otherwise the next round takes what was
            // behind the game's messages.
            self.due.again(Chore::Achievements, AGAIN);
        }
        self.home().await
    }
}
