//! Attacks on raid weekends, with the army the player has in the Clan Capital.

use std::time::{Duration, Instant, SystemTime};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Word;
use coc_vision::pixels::motion::Before;
use coc_vision::screens::cards::Kind;
use coc_vision::screens::raid::{self, Change, Front, Raid, Ready};
use coc_vision::screens::windows::{NEW_RAID, START_RAID};
use coc_vision::screens::{battle, capital};
use tracing::{debug, info, warn};

use super::{EVERY_ROUND, FAILED};
use crate::attack::bar::Bar;
use crate::known::Known;
use crate::record;
use crate::report::Doing;
use crate::screen::Screen;
use crate::screen::building::missing;
use crate::screen::view::View;

const OPENS: Duration = Duration::from_secs(6);
const TRAVELS: Duration = Duration::from_secs(20);
/// The game counts down once the first unit was placed, and takes no others meanwhile.
const COUNTDOWN: Duration = Duration::from_secs(4);
/// Three minutes, and what comes before and after.
const BATTLE: Duration = Duration::from_secs(4 * 60);
/// How many seconds the end takes until it shows the damage.
const COUNTS: (f64, f64) = (3.5, 5.0);
/// When the first spell follows the troops, and each other one that.
const SPELLS: Duration = Duration::from_secs(10);
const EACH_SPELL: (f64, f64) = (4.0, 6.0);
/// Movement shows between frames so far apart, and so many tell what moves before the battle.
const APART: Duration = Duration::from_millis(250);
const CALM: usize = 6;
/// How often to look whether there are attacks again.
const LATER: Duration = Duration::from_secs(3 * 60 * 60);

/// How far behind the front units are placed, in units, and how far ahead spells if no fight is
/// seen.
const BEHIND: f64 = 10.0;
const AHEAD: f64 = 45.0;
/// How often to try again to place what's left.
const TRIES: usize = 4;
/// The most units that are added to fill the army.
const UNITS: usize = 60;

impl Screen {
    /// One attack, if there are any left. Tells how long it can wait after that.
    pub(super) async fn raid(&mut self) -> Result<Duration, Error> {
        if !is_weekend(SystemTime::now()) {
            return Ok(LATER);
        }
        if !self.fly_to_capital().await? {
            return Ok(LATER);
        }
        let done = self.raid_there().await;
        // Also after something went wrong, because no other way leads home.
        self.leave_capital().await?;
        done
    }

    async fn raid_there(&mut self) -> Result<Duration, Error> {
        let state = |frame: &_, known: &Known| raid::state(frame, &known.lettering);
        let Some((state, (x, y))) = self.until_still(OPENS, state).await? else {
            return Err(missing("the raid"));
        };
        if state == Raid::Open(0) {
            debug!("No attacks left in this raid");
            return Ok(LATER);
        }
        self.tap(x, y, 0.04, 0.04).await?;
        self.pause(1.0, 1.6).await;
        if state == Raid::Closed {
            if !self.use_window(&START_RAID).await? {
                debug!("Can't start the raid, maybe only the clan's leaders can");
                return Ok(LATER);
            }
            info!("Started the clan's raid");
        }
        // Also after the clan destroyed a whole capital.
        let start = Instant::now();
        loop {
            let frame = self.device.frame().await?;
            if raid::is_enemy(&frame, &self.known.lettering) {
                break;
            }
            if let Some((x, y)) = NEW_RAID.button(&frame, &self.known.lettering) {
                self.pause(0.4, 0.9).await;
                self.tap(x, y, 0.05, 0.02).await?;
            }
            if start.elapsed() > TRAVELS {
                return Err(missing("the other clan's capital"));
            }
            self.pause(0.6, 1.0).await;
        }
        self.pause(1.0, 1.8).await;
        let frame = self.device.frame().await?;
        // What's begun is finished first.
        let all = raid::districts(&frame, &self.known.lettering);
        for district in all {
            self.tap(district.at.0, district.at.1, 0.02, 0.02).await?;
            let button = |frame: &_, known: &Known| raid::attack(frame, &known.lettering);
            let Some((x, y)) = self.until_still(OPENS, button).await? else {
                continue;
            };
            self.tap(x, y, 0.04, 0.03).await?;
            if !self.enter_raid().await? {
                return Err(missing("the way into the raid's battle"));
            }
            info!("Raiding {}, {}% so far", district.name, district.share);
            return Ok(if self.raid_battle().await? {
                EVERY_ROUND
            } else {
                FAILED
            });
        }
        // Others may be in the middle of the last ones.
        Ok(FAILED)
    }

    /// Fills the army if there's room, and goes into the battle.
    async fn enter_raid(&mut self) -> Result<bool, Error> {
        for _ in 0..2 {
            let ready = |frame: &_, known: &Known| raid::ready(frame, &known.lettering);
            match self.until_still(OPENS, ready).await? {
                Some(Ready::Attack((x, y))) => {
                    self.pause(0.5, 1.2).await;
                    self.tap(x, y, 0.05, 0.02).await?;
                    self.pause(1.0, 1.5).await;
                    return self.until_gone(OPENS, ready).await;
                }
                Some(Ready::Edit((x, y))) => {
                    self.tap(x, y, 0.05, 0.02).await?;
                    self.pause(0.8, 1.2).await;
                    if !self.fill_raid_army().await? {
                        return Ok(false);
                    }
                }
                None => return Ok(false),
            }
        }
        Ok(false)
    }

    async fn fill_raid_army(&mut self) -> Result<bool, Error> {
        for _ in 0..UNITS {
            let change = |frame: &_, known: &Known| raid::change(frame, &known.lettering);
            let Some(Change { unit, save }) = self.until(OPENS, change).await? else {
                return Ok(false);
            };
            let Some((x, y)) = unit else {
                self.tap(save.0, save.1, 0.05, 0.02).await?;
                self.pause(1.0, 1.6).await;
                return Ok(true);
            };
            self.tap(x, y, 0.03, 0.03).await?;
            self.pause(0.3, 0.6).await;
        }
        Ok(false)
    }

    /// Places everything at the front, and waits until it's over. `false` if it didn't work.
    async fn raid_battle(&mut self) -> Result<bool, Error> {
        self.doing(Doing::Raiding);
        let front = self.raid_front().await?;
        let Some(front) = front else {
            record::keep("raid", &self.device.frame().await?);
            warn!("Can't find where to land");
            let look = self.look().await?;
            self.press(&look, Word::Surrender).await?;
            self.pause(0.8, 1.2).await;
            let look = self.look().await?;
            self.press(&look, Word::Okay).await?;
            self.pause(2.0, 3.0).await;
            return Ok(false);
        };
        let mut bar = Bar::read(self).await?;
        let troops: Vec<_> = bar
            .slots
            .iter()
            .filter(|s| s.kind != Kind::Spell)
            .cloned()
            .collect();
        let calm = self.moments(CALM).await?;
        let hud = raid::hud(&calm[0]);
        let before = Before::new(calm, &hud);
        // The first one only starts the countdown.
        if let Some(first) = troops.first()
            && bar.pick(self, first).await?
        {
            self.taps(&front.places(1, BEHIND)).await?;
            tokio::time::sleep(COUNTDOWN).await;
        }
        for _ in 0..TRIES {
            let mut left = 0;
            for slot in &troops {
                let count = bar.count(self, slot).await?.unwrap_or(0);
                if count == 0 {
                    continue;
                }
                left += count;
                if bar.pick(self, slot).await? {
                    self.taps(&front.places(count as usize, BEHIND)).await?;
                    self.pause(0.5, 0.9).await;
                }
            }
            if left == 0 {
                break;
            }
        }
        tokio::time::sleep(SPELLS).await;
        self.raid_spells(&mut bar, &front, before.as_ref()).await?;
        let over = |frame: &_, known: &Known| raid::done(frame, &known.lettering);
        if self.until(BATTLE, over).await?.is_none() {
            return Ok(false);
        }
        // It counts up from what was destroyed before.
        self.pause(COUNTS.0, COUNTS.1).await;
        let Some((share, (x, y))) = self.until_still(OPENS, over).await? else {
            return Ok(false);
        };
        let share = share.map_or("an unknown part".into(), |share| format!("{share}%"));
        info!("The raid destroyed {share} in all");
        self.pause(1.0, 2.0).await;
        self.tap(x, y, 0.05, 0.03).await?;
        self.pause(3.0, 4.0).await;
        Ok(true)
    }

    /// Casts the spells one after the other, each where the fight is by then.
    async fn raid_spells(
        &mut self,
        bar: &mut Bar,
        front: &Front,
        before: Option<&Before>,
    ) -> Result<(), Error> {
        let slots = bar.slots.iter().filter(|s| s.kind == Kind::Spell);
        let slots: Vec<_> = slots.cloned().collect();
        let mut cast = Vec::new();
        for slot in &slots {
            for _ in 0..bar.count(self, slot).await?.unwrap_or(0) {
                if !bar.pick(self, slot).await? {
                    break;
                }
                let frames = self.moments(3).await?;
                let fight = before.and_then(|before| {
                    raid::fight(before, [&frames[0], &frames[1], &frames[2]], &cast)
                });
                let place = fight.unwrap_or_else(|| front.places(1, -AHEAD)[0]);
                self.taps(&[place]).await?;
                cast.push(place);
                self.pause(EACH_SPELL.0, EACH_SPELL.1).await;
            }
        }
        Ok(())
    }

    async fn moments(&mut self, count: usize) -> Result<Vec<Frame>, Error> {
        let mut frames = Vec::new();
        for _ in 0..count {
            frames.push(self.device.frame().await?);
            tokio::time::sleep(APART).await;
        }
        Ok(frames)
    }

    /// Where to land, once the battle shows up. The game moves the view there.
    async fn raid_front(&mut self) -> Result<Option<Front>, Error> {
        let start = Instant::now();
        let mut last: Option<Front> = None;
        while start.elapsed() < TRAVELS {
            let look = self.look().await?;
            if look.view == View::Battle && battle::loot(&self.known.scene(&look.frame)).is_none() {
                let now = raid::front(&look.frame);
                let still =
                    |a: &Front, b: &Front| (a.from.0 - b.from.0).hypot(a.from.1 - b.from.1) < 2.0;
                if let (Some(now), Some(before)) = (&now, &last)
                    && still(now, before)
                {
                    return Ok(Some(*now));
                }
                last = now;
            }
            self.pause(0.2, 0.4).await;
        }
        Ok(None)
    }

    /// Takes the airship to the clan's own capital. `false` if there's none, like without a clan.
    pub(super) async fn fly_to_capital(&mut self) -> Result<bool, Error> {
        for _ in 0..2 {
            let Some((x, y)) = self.at_shore(capital::airship).await? else {
                info!("Found no airship to the Clan Capital");
                return Ok(false);
            };
            self.tap(x, y, 0.02, 0.02).await?;
            if self.arrived_at(capital::Shown::Map).await? {
                self.forget_zoom();
                self.pause(0.8, 1.5).await;
                return Ok(true);
            }
            // Something can be in front of it, like news about the raid.
            record::keep("capital", &self.device.frame().await?);
        }
        Err(missing("the Clan Capital"))
    }
}

/// From Friday to Monday at 7 in the morning, UTC. The game only starts raids then.
fn is_weekend(now: SystemTime) -> bool {
    const DAY: u64 = 24 * 60 * 60;
    // The first Friday there was.
    const FRIDAY: u64 = DAY + 7 * 60 * 60;
    let now = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    now.checked_sub(FRIDAY)
        .is_some_and(|since| since % (7 * DAY) < 3 * DAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raids_are_on_weekends() {
        let at = |seconds| is_weekend(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
        // Friday, 2026-12-25, 7:00.
        let friday = 1_798_182_000;
        assert!(!at(friday - 1) && at(friday));
        let days = 24 * 60 * 60;
        assert!(at(friday + 3 * days - 1) && !at(friday + 3 * days));
        assert!(!at(0));
    }
}
