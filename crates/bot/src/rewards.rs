//! Claims what achievements and the season's challenges give.

use std::time::Duration;

use coc_device::Error;
use coc_vision::rewards::Rewards;
use humantouch::Point;

use crate::due::Chore;
use crate::report::Doing;
use crate::screen::Screen;

/// How long until it looks again if there was nothing to claim.
const AGAIN: Duration = Duration::from_secs(2 * 60 * 60);
/// How often the list is dragged at most, and how many are claimed in one go.
const PAGES: usize = 12;
const MOST: usize = 60;

impl Screen {
    /// Claims all there are, if there's a badge at home.
    pub async fn claim(&mut self, rewards: Rewards) -> Result<(), Error> {
        let chore = Chore::Rewards(rewards);
        if !self.due.is(chore) {
            return Ok(());
        }
        self.home().await?;
        let frame = self.device.frame().await?;
        if !rewards.has_news(&frame) {
            return Ok(());
        }
        self.doing(Doing::Collecting);
        let (x, y) = rewards.opens(&frame);
        self.tap(x, y, 0.05, 0.05).await?;
        self.pause(1.0, 1.6).await;
        let (mut claimed, mut page) = (0, 0);
        while page < PAGES && claimed < MOST {
            let frame = self.device.frame().await?;
            if let Some(&(x, y)) = rewards.claims(&frame, &self.known.lettering).first() {
                self.tap(x, y, 0.05, 0.02).await?;
                self.pause(0.8, 1.4).await;
                claimed += 1;
                continue;
            }
            // The game often goes to the rewards by itself.
            if page == 0 && claimed == 0 {
                let tab = |frame: &_, lettering: &_| rewards.tab(frame, lettering);
                if !self.press_button(tab).await? {
                    break;
                }
            } else {
                let (from, to) = self.more_rewards(rewards);
                self.pull(from, to).await?;
                self.pause(0.4, 0.8).await;
            }
            page += 1;
        }
        if claimed > 0 {
            let what = if claimed == 1 { "reward" } else { "rewards" };
            self.log(format!("Claimed {claimed} {what}"));
        } else {
            // The badge is there for something else. Otherwise the next round takes what was
            // behind the game's messages.
            self.due.again(chore, AGAIN);
        }
        self.home().await
    }

    /// From where to where to drag, to see more.
    fn more_rewards(&self, rewards: Rewards) -> (Point, Point) {
        let at = |x: f64, y: f64| Point::new(self.width() * x, self.height() * y);
        match rewards {
            Rewards::Achievements => (at(0.5, 0.78), at(0.5, 0.27)),
            // It opens at the newest one.
            Rewards::Season => (at(0.25, 0.6), at(0.75, 0.6)),
        }
    }
}
