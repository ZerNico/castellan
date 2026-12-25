//! Claims what achievements, the season's challenges and the heroes' journey give.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Word;
use coc_vision::pixels::resize::preview;
use coc_vision::scene::{Place, middle};
use coc_vision::screens::rewards::Rewards;
use coc_vision::screens::windows::{ORE_FULL, STORAGE_FULL};
use tracing::{debug, info};

use super::EVERY_ROUND;
use crate::report::Doing;
use crate::screen::Screen;
use crate::screen::home::PATIENCE;
use crate::screen::view::View;

/// How long until it looks again if there was nothing to claim.
const AGAIN: Duration = Duration::from_secs(2 * 60 * 60);
/// How often to look for new rewards of the journey. They wait for days.
const JOURNEY: Duration = Duration::from_secs(12 * 60 * 60);
/// How many are claimed in one go at most.
const MOST: usize = 60;
/// How many taps may bring nothing.
const MISSES: usize = 3;
/// How long the chests of one reward may take to open.
const OPENS: Duration = Duration::from_secs(90);

/// How long a list may move on after it was dragged.
const RESTS: Duration = Duration::from_secs(4);
/// How wide pictures are to see whether a list moved.
const SMALL: usize = 160;

/// Whether two pictures show the same, except for small things that move.
fn same(a: &Frame, b: &Frame) -> bool {
    let changed = a.pixels.iter().zip(&b.pixels);
    let changed = changed.filter(|(a, b)| a.abs_diff(**b) > 40).count();
    changed * 50 < a.pixels.len()
}

/// What came of claiming.
#[derive(Default)]
struct Claimed {
    count: usize,
    /// Something is left that doesn't fit into the storages.
    waits: bool,
}

/// How often a list is dragged at most.
fn pages(rewards: Rewards) -> usize {
    match rewards {
        Rewards::Achievements | Rewards::Season => 12,
        // It opens at the newest ones, and there are four in view.
        Rewards::Journey => 2,
    }
}

impl Screen {
    /// Claims all there are, if something at home says so.
    pub(super) async fn claim_news(
        &mut self,
        rewards: Rewards,
        sell: bool,
    ) -> Result<Duration, Error> {
        self.home().await?;
        let frame = self.device.frame().await?;
        let Some((x, y)) = rewards.news(&frame, &self.known.lettering) else {
            return Ok(EVERY_ROUND);
        };
        self.tap(x, y, 0.05, 0.05).await?;
        self.pause(1.0, 1.6).await;
        self.receive(sell).await?;
        let claimed = self.claim_all(rewards, sell).await?;
        // The next round takes what was behind the game's messages. If there was nothing,
        // the badge is there for something else.
        Ok(if claimed > 0 { EVERY_ROUND } else { AGAIN })
    }

    /// Claims what the Hero Hall has.
    pub(super) async fn claim_journey(&mut self, sell: bool) -> Result<Duration, Error> {
        let hall = "Hero Hall";
        if self.select(hall, hall).await? {
            self.choose_button(hall).await?;
            self.claim_all(Rewards::Journey, sell).await?;
        } else {
            // Small villages have none.
            debug!("Found no {hall}");
        }
        Ok(JOURNEY)
    }

    /// Claims all in the window that's open, and tells how many.
    async fn claim_all(&mut self, rewards: Rewards, sell: bool) -> Result<usize, Error> {
        self.doing(Doing::Collecting);
        let mut claimed = Claimed::default();
        self.claim_in_view(rewards, sell, &mut claimed).await?;
        // The game often goes to the rewards by itself.
        if claimed.count == 0 && !claimed.waits {
            let tab = |frame: &_, lettering: &_| rewards.tab(frame, lettering);
            if !self.press_button(tab).await? {
                debug!("Found neither a reward nor its tab");
                self.home().await?;
                return Ok(0);
            }
            // Something new can be explained first.
            self.receive(sell).await?;
            self.claim_in_view(rewards, sell, &mut claimed).await?;
        }
        let mut last = self.at_rest().await?;
        for _ in 0..pages(rewards) {
            if claimed.count >= MOST {
                break;
            }
            let (from, to) = more(rewards);
            self.pull_places(from, to).await?;
            let view = self.at_rest().await?;
            // It doesn't move any further at the end.
            if same(&last, &view) {
                break;
            }
            self.claim_in_view(rewards, sell, &mut claimed).await?;
            last = self.at_rest().await?;
        }
        self.home().await?;
        let count = claimed.count;
        if count > 0 {
            let what = if count == 1 { "reward" } else { "rewards" };
            info!("Claimed {count} {what}");
        }
        let waiting = &mut self.notes.upgrades.waiting;
        if claimed.waits && !waiting.contains(&rewards) {
            waiting.push(rewards);
            info!("A reward waits for room in the storages");
        }
        Ok(count)
    }

    /// What a list looks like once it doesn't move any more. At its end it springs back, which
    /// takes a while.
    async fn at_rest(&mut self) -> Result<Frame, Error> {
        let start = Instant::now();
        let mut last = preview(&self.device.frame().await?, SMALL);
        loop {
            self.pause(0.3, 0.4).await;
            let now = preview(&self.device.frame().await?, SMALL);
            if same(&last, &now) || start.elapsed() > RESTS {
                return Ok(now);
            }
            last = now;
        }
    }

    /// Claims one after the other until there are none left in view, or only some that don't
    /// fit into the storages.
    async fn claim_in_view(
        &mut self,
        rewards: Rewards,
        sell: bool,
        claimed: &mut Claimed,
    ) -> Result<(), Error> {
        let near = 0.03 * self.height();
        let mut full: Vec<(f64, f64)> = Vec::new();
        // How many were in view before the last tap, which can have hit a message instead.
        let (mut before, mut missed) = (0, 0);
        loop {
            let frame = self.device.frame().await?;
            let mut claims = rewards.claims(&frame, &self.known.lettering);
            claims.retain(|(x, y)| !full.iter().any(|(a, b)| (x - a).hypot(y - b) < near));
            if claims.len() < before {
                claimed.count += 1;
            } else if before > 0 {
                missed += 1;
            }
            let Some(&(x, y)) = claims.first() else {
                return Ok(());
            };
            if missed == MISSES || claimed.count >= MOST {
                return Ok(());
            }
            before = claims.len();
            self.tap(x, y, 0.05, 0.02).await?;
            self.pause(0.8, 1.4).await;
            if !self.receive(sell).await? {
                full.push((x, y));
                claimed.waits = true;
                before = 0;
            }
        }
    }

    /// Opens chests and closes what else comes with a reward, until its window is back.
    /// `false` if it was left because it doesn't fit, or something unknown came.
    async fn receive(&mut self, sell: bool) -> Result<bool, Error> {
        let start = Instant::now();
        let mut known = start;
        while start.elapsed() < OPENS && known.elapsed() < PATIENCE {
            let look = self.look().await?;
            let lettering = &self.known.lettering;
            if let Some((x, y)) = ORE_FULL.button(&look.frame, lettering) {
                self.tap(x, y, 0.06, 0.03).await?;
                self.pause(0.4, 1.0).await;
                return Ok(false);
            }
            if let Some((x, y)) = STORAGE_FULL.button(&look.frame, lettering) {
                if !sell {
                    self.go(&look, Word::Close).await?;
                    return Ok(false);
                }
                info!("Selling what doesn't fit");
                self.tap(x, y, 0.06, 0.03).await?;
                self.pause(1.0, 1.5).await;
                continue;
            }
            match look.view {
                View::Chest | View::Reward | View::SkipChest | View::Introduction => {
                    self.clear(&look).await?;
                }
                // The next chest falls down.
                View::Unknown => {
                    self.pause(0.3, 0.5).await;
                    continue;
                }
                _ => return Ok(true),
            }
            known = Instant::now();
        }
        Ok(false)
    }
}

/// From where to where to drag, to see more.
fn more(rewards: Rewards) -> (Place, Place) {
    match rewards {
        Rewards::Achievements => (middle(0.0, 499.2), middle(0.0, 172.8)),
        // They open at the newest one.
        Rewards::Season | Rewards::Journey => (middle(-284.4, 384.0), middle(284.4, 384.0)),
    }
}
