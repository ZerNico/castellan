//! The Clan Capital: collects what the Forge makes every day, and gives Capital Gold to the clan.

use std::time::Duration;

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Word;
use coc_vision::screens::capital::{self, Shown};

use super::FAILED;
use crate::config::Capital;
use crate::known::Known;
use crate::report::Doing;
use crate::screen::Screen;

/// How long the way there takes at most, and a window.
const TRAVELS: Duration = Duration::from_secs(20);
const OPENS: Duration = Duration::from_secs(4);
/// The Forge makes some once a day.
const DAY: Duration = Duration::from_secs(6 * 60 * 60);
/// How often something is given in one visit, and with how little it isn't worth it.
const GIFTS: usize = 12;
const LEAST: u32 = 100;

impl Screen {
    /// Does what's wanted there, and tells how long it can wait.
    pub(super) async fn visit_capital(&mut self, wanted: &Capital) -> Result<Duration, Error> {
        self.doing(Doing::Collecting);
        self.home().await?;
        let mut fine = !wanted.collect || self.empty_forge().await?;
        if wanted.contribute {
            let done = self.contribute().await;
            // Also after something went wrong, because no other way leads home.
            self.leave_capital().await?;
            fine &= done?;
        }
        Ok(if fine { DAY } else { FAILED })
    }

    /// Moves the shore into view and says where something there is.
    async fn at_shore(
        &mut self,
        place: fn(&Frame) -> Option<(f64, f64)>,
    ) -> Result<Option<(f64, f64)>, Error> {
        self.home().await?;
        self.zoom_out().await?;
        for by in [(0.0, 0.0), (0.2, -0.45), (0.0, -0.3), (0.2, 0.15)] {
            if by != (0.0, 0.0) {
                self.drag_map(by).await?;
                self.pause(0.6, 0.9).await;
            }
            if let Some(at) = self.still_place(place).await? {
                return Ok(Some(at));
            }
        }
        Ok(None)
    }

    /// `false` if there's no Forge.
    async fn empty_forge(&mut self) -> Result<bool, Error> {
        let Some((x, y)) = self.at_shore(capital::forge).await? else {
            return Ok(false);
        };
        self.tap(x, y, 0.015, 0.015).await?;
        let open =
            |frame: &_, known: &Known| capital::is_forge(frame, &known.lettering).then_some(());
        if self.until(OPENS, open).await?.is_none() {
            self.home().await?;
            return Ok(false);
        }
        self.pause(0.5, 1.0).await;
        let frame = self.device.frame().await?;
        if let Some((x, y)) = capital::collect(&frame, &self.known.lettering) {
            self.tap(x, y, 0.06, 0.02).await?;
            self.pause(1.0, 1.6).await;
            self.log("Collected from the Forge");
        }
        self.home().await?;
        Ok(true)
    }

    /// Gives all Capital Gold, first for what the clan has begun. `false` if there's no way there
    /// or nothing takes it.
    async fn contribute(&mut self) -> Result<bool, Error> {
        let Some((x, y)) = self.at_shore(capital::airship).await? else {
            return Ok(false);
        };
        self.tap(x, y, 0.02, 0.02).await?;
        if !self.arrived_at(Shown::Map).await? {
            return Ok(false);
        }
        self.pause(0.8, 1.5).await;
        let mut given = false;
        for name in capital::DISTRICTS {
            let frame = self.device.frame().await?;
            let lettering = &self.known.lettering;
            if capital::gold(&frame, lettering).is_some_and(|gold| gold < LEAST) {
                return Ok(true);
            }
            let Some((x, y)) = capital::district(&frame, lettering, name) else {
                continue;
            };
            self.tap(x, y, 0.02, 0.02).await?;
            // One that's still locked stays closed.
            if !self.arrived_at(Shown::District).await? {
                continue;
            }
            self.pause(0.8, 1.5).await;
            let more = self.contribute_here(name, &mut given).await?;
            if !more {
                return Ok(true);
            }
            let (x, y) = capital::leave(&self.device.frame().await?);
            self.tap(x, y, 0.03, 0.03).await?;
            if !self.arrived_at(Shown::Map).await? {
                return Ok(given);
            }
            self.pause(0.8, 1.5).await;
        }
        Ok(given)
    }

    /// Gives in the open district. `false` once there's nothing left to give.
    async fn contribute_here(&mut self, district: &str, given: &mut bool) -> Result<bool, Error> {
        // Rows that don't take anything are passed over.
        let mut row = 0;
        for _ in 0..GIFTS {
            let frame = self.device.frame().await?;
            let before = capital::gold(&frame, &self.known.lettering);
            if before.is_some_and(|gold| gold < LEAST) {
                return Ok(false);
            }
            if capital::rows(&frame, &self.known.lettering).is_none() {
                let (x, y) = capital::list(&frame);
                self.tap(x, y, 0.08, 0.02).await?;
            }
            let rows = |frame: &_, known: &Known| capital::rows(frame, &known.lettering);
            let Some(rows) = self.until(OPENS, rows).await? else {
                return Ok(true);
            };
            let Some((x, y)) = rows.get(row) else {
                return Ok(true);
            };
            self.pause(0.4, 0.8).await;
            self.tap(*x, *y, 0.05, 0.01).await?;
            self.pause(1.0, 1.5).await;
            let button = |frame: &_, known: &Known| capital::upgrade(frame, &known.lettering);
            let Some((x, y)) = self.until(OPENS, button).await? else {
                row += 1;
                continue;
            };
            self.tap(x, y, 0.04, 0.03).await?;
            self.pause(0.8, 1.3).await;
            let button = |frame: &_, known: &Known| capital::contribute(frame, &known.lettering);
            let Some((x, y)) = self.until(OPENS, button).await? else {
                row += 1;
                self.close_window().await?;
                continue;
            };
            self.pause(0.4, 1.0).await;
            self.tap(x, y, 0.05, 0.02).await?;
            self.pause(1.5, 2.2).await;
            self.close_window().await?;
            let after = capital::gold(&self.device.frame().await?, &self.known.lettering);
            match (before, after) {
                (Some(before), Some(after)) if after < before => {
                    *given = true;
                    let gave = before - after;
                    self.log(format!("Gave {gave} Capital Gold in {district}"));
                }
                _ => row += 1,
            }
        }
        Ok(true)
    }

    /// Closes what's over a district.
    async fn close_window(&mut self) -> Result<(), Error> {
        for _ in 0..3 {
            let look = self.look().await?;
            if capital::shown(&look.frame, &self.known.lettering).is_some()
                && !look
                    .words
                    .iter()
                    .any(|seen| seen.word == Word::Close && seen.lit)
            {
                return Ok(());
            }
            self.go(&look, Word::Close).await?;
            self.pause(0.8, 1.2).await;
        }
        Ok(())
    }

    async fn arrived_at(&mut self, place: Shown) -> Result<bool, Error> {
        let there = |frame: &_, known: &Known| {
            (capital::shown(frame, &known.lettering) == Some(place)).then_some(())
        };
        Ok(self.until(TRAVELS, there).await?.is_some())
    }

    async fn leave_capital(&mut self) -> Result<(), Error> {
        for _ in 0..4 {
            self.close_window().await?;
            let frame = self.device.frame().await?;
            if capital::shown(&frame, &self.known.lettering).is_none() {
                break;
            }
            let (x, y) = capital::leave(&frame);
            self.tap(x, y, 0.03, 0.03).await?;
            self.pause(3.0, 4.5).await;
        }
        self.home().await
    }
}
