//! Takes on challenges of the Clan Games that battles fulfill, in either village.

use std::cmp::Reverse;
use std::ops::RangeInclusive;
use std::time::Duration;

use chrono::{Datelike, Utc};
use coc_device::Error;
use coc_game::Frame;
use coc_vision::scene::{Place, left, middle};
use coc_vision::screens::clan_games;
use tracing::{debug, info};

use super::{Chore, EVERY_ROUND};
use crate::known::Known;
use crate::record;
use crate::report::{Doing, Village};
use crate::screen::Screen;

/// What opens the list of events at home.
const EVENTS: Place = left(281.0, 594.0);
/// From where to where to drag the lists.
const LOW: Place = middle(113.8, 448.0);
const HIGH: Place = middle(113.8, 140.8);
/// Beside the challenges, which closes what one is about.
const BESIDE: Place = middle(426.0, 293.0);
/// How often to look whether one is done, and how long to wait if none is suitable, or if
/// there are no games.
const AGAIN: Duration = Duration::from_secs(10 * 60);
const NONE: Duration = Duration::from_secs(60 * 60);
const OVER: Duration = Duration::from_secs(6 * 60 * 60);
/// How long the window may take to show again.
const OPENS: Duration = Duration::from_secs(2);
/// The days of a month on which there always are games, everywhere.
const DAYS: RangeInclusive<u32> = 23..=27;
/// How far down the list it looks. The game sorts it by nothing in particular.
const PAGES: usize = 3;

impl Screen {
    /// Starts the one with the most points, unless one is running. `builder` if it can be one
    /// for the Builder Base.
    pub(super) async fn take_challenge(&mut self, builder: bool) -> Result<Duration, Error> {
        self.home().await?;
        self.doing(Doing::Challenges);
        self.tap_place(EVENTS, 0.03, 0.03).await?;
        let mut entry = self.wait_for_button(clan_games::entry).await?;
        if entry.is_none() {
            // Other events can be above it.
            self.pull_up().await?;
            entry = self.wait_for_button(clan_games::entry).await?;
        }
        let mut wait = OVER;
        if let Some((x, y)) = entry {
            self.tap(x, y, 0.06, 0.02).await?;
            // One that's done gives its points first.
            self.pause(4.0, 5.0).await;
            wait = self.choose_challenge(builder).await?;
        } else if DAYS.contains(&Utc::now().day()) {
            // Without a clan, or in a small village.
            info!("Found no Clan Games");
        } else {
            debug!("There are no Clan Games now");
        }
        self.home().await?;
        Ok(wait)
    }

    /// Drags a list up by most of what's in view.
    async fn pull_up(&mut self) -> Result<(), Error> {
        self.pull_places(LOW, HIGH).await?;
        self.pause(0.9, 1.3).await;
        Ok(())
    }

    async fn choose_challenge(&mut self, builder: bool) -> Result<Duration, Error> {
        for page in 0..PAGES {
            if page > 0 {
                self.pull_up().await?;
            }
            let open = |frame: &Frame, known: &Known| {
                clan_games::is_open(frame, &known.lettering).then_some(frame.moved)
            };
            // Everything in the window is as far off as its tabs.
            let moved = self.until(OPENS, open).await?;
            let frame = self.device.frame().await?;
            let Some(moved) = moved else {
                debug!("The Clan Games have no challenges now");
                record::keep("clan_games", &frame);
                return Ok(OVER);
            };
            let frame = frame.with_moved(moved);
            if let Some(at) = clan_games::running(&frame) {
                // It's from before the bot was started, or from the user.
                if self.notes.challenge.is_none() {
                    let village = self.running_challenge(at).await?;
                    self.follow_challenge(village.filter(|v| builder || *v == Village::Home));
                }
                return Ok(self.next_look());
            }
            self.notes.challenge = None;
            let mut tiles = clan_games::tiles(&frame, &self.known.lettering);
            tiles.retain(|tile| tile.home || builder);
            tiles.sort_by_key(|tile| Reverse(tile.points));
            for tile in tiles {
                self.tap(tile.at.0, tile.at.1, 0.06, 0.06).await?;
                self.pause(0.7, 1.2).await;
                let frame = self.device.frame().await?;
                let titles = self.known.challenges.keys().map(String::as_str);
                let chosen = clan_games::chosen(&frame, &self.known.lettering, titles);
                if let Some((title, (x, y))) = chosen
                    && let Some(village) = self.known.challenges[title]
                {
                    let title = title.to_string();
                    self.pause(0.4, 1.0).await;
                    self.tap(x, y, 0.08, 0.03).await?;
                    self.pause(1.5, 2.2).await;
                    info!("Clan Games: {title}, {} points", tile.points);
                    self.follow_challenge(Some(village));
                    return Ok(self.next_look());
                }
                self.close_challenge().await?;
            }
        }
        debug!("No challenge suits");
        Ok(NONE)
    }

    /// Which village the running challenge wants battles in.
    async fn running_challenge(&mut self, (x, y): (f64, f64)) -> Result<Option<Village>, Error> {
        self.tap(x, y, 0.06, 0.06).await?;
        self.pause(0.7, 1.2).await;
        let frame = self.device.frame().await?;
        let titles = self.known.challenges.keys().map(String::as_str);
        let title = clan_games::run(&frame, &self.known.lettering, titles);
        let village = title.and_then(|title| self.known.challenges[title]);
        self.close_challenge().await?;
        Ok(village)
    }

    /// Closes what a challenge is about.
    async fn close_challenge(&mut self) -> Result<(), Error> {
        self.tap_place(BESIDE, 0.02, 0.05).await?;
        self.pause(0.4, 0.8).await;
        Ok(())
    }

    /// Goes to the village that a challenge is about, without waiting for the next visit.
    fn follow_challenge(&mut self, village: Option<Village>) {
        self.notes.challenge = village;
        if village == Some(Village::Builder) {
            self.notes.hurry(Chore::BuilderBase);
        }
    }

    /// When to look whether it's done. After every visit, if it's in the Builder Base.
    fn next_look(&self) -> Duration {
        match self.notes.challenge {
            Some(Village::Builder) => EVERY_ROUND,
            _ => AGAIN,
        }
    }
}
