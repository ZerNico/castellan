//! Claims what achievements and the season's challenges give.

use std::time::Duration;

use coc_device::Error;
use coc_game::Frame;
use coc_vision::resize::preview;
use coc_vision::rewards::Rewards;
use humantouch::Point;

use super::EVERY_ROUND;
use crate::report::Doing;
use crate::screen::Screen;

/// How long until it looks again if there was nothing to claim.
const AGAIN: Duration = Duration::from_secs(2 * 60 * 60);
/// How often the list is dragged at most, and how many are claimed in one go.
const PAGES: usize = 12;
const MOST: usize = 60;
/// How many taps may change nothing.
const MISSES: usize = 3;

/// How wide pictures are to see whether a list moved.
const SMALL: usize = 160;

/// Whether two pictures show the same, except for small things that move.
fn same(a: &Frame, b: &Frame) -> bool {
    let changed = a.pixels.iter().zip(&b.pixels);
    let changed = changed.filter(|(a, b)| a.abs_diff(**b) > 40).count();
    changed * 50 < a.pixels.len()
}

impl Screen {
    /// Claims all there are, if there's a badge at home.
    pub(super) async fn claim(&mut self, rewards: Rewards) -> Result<Duration, Error> {
        self.home().await?;
        let frame = self.device.frame().await?;
        if !rewards.has_news(&frame) {
            return Ok(EVERY_ROUND);
        }
        self.doing(Doing::Collecting);
        let (x, y) = rewards.opens(&frame);
        self.tap(x, y, 0.05, 0.05).await?;
        self.pause(1.0, 1.6).await;
        let (mut claimed, mut page) = (0, 0);
        // How many were in view before the last tap, which can have hit a message instead.
        let (mut before, mut missed) = (0, 0);
        let mut last = None;
        while page < PAGES && claimed < MOST && missed < MISSES {
            let frame = self.device.frame().await?;
            let claims = rewards.claims(&frame, &self.known.lettering);
            if before > 0 {
                if claims.len() < before {
                    claimed += 1;
                } else {
                    missed += 1;
                }
            }
            before = claims.len();
            if let Some(&(x, y)) = claims.first() {
                self.tap(x, y, 0.05, 0.02).await?;
                self.pause(0.8, 1.4).await;
                continue;
            }
            // The game often goes to the rewards by itself.
            if page == 0 && claimed == 0 {
                let tab = |frame: &_, lettering: &_| rewards.tab(frame, lettering);
                if !self.press_button(tab).await? {
                    break;
                }
            } else {
                // It doesn't move any further at the end.
                let view = preview(&frame, SMALL);
                if last.as_ref().is_some_and(|last| same(last, &view)) {
                    break;
                }
                last = Some(view);
                let (from, to) = self.more_rewards(rewards);
                self.pull(from, to).await?;
                self.pause(0.4, 0.8).await;
            }
            page += 1;
        }
        self.home().await?;
        if claimed == 0 {
            // The badge is there for something else.
            return Ok(AGAIN);
        }
        let what = if claimed == 1 { "reward" } else { "rewards" };
        self.log(format!("Claimed {claimed} {what}"));
        // The next round takes what was behind the game's messages.
        Ok(EVERY_ROUND)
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
