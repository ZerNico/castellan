//! Farms: finds a base with enough loot, attacks it and comes home.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::cards::Kind;
use coc_vision::{Base, Loot, Outcome, Word, base, gray};

use crate::bar::{Bar, Slot};
use crate::config::{End, Farming, Rule, Scouted};
use crate::end::Watch;
use crate::plan;
use crate::report::{Attack, Doing, Event};
use crate::rng::Rng;
use crate::screen::{Look, Screen};
use crate::view::View;

/// The squares the detector looks at, in screen heights. Whole bases are small
/// when zoomed out, so not the full height.
const SIDE: f64 = 0.6;
/// How sure the detector has to be to count at all.
const LEAST: f32 = 0.5;
/// A battle takes three minutes at most, and half a minute to start.
const BATTLE: Duration = Duration::from_secs(215);

/// How long the loot may stay unreadable.
const PATIENCE: Duration = Duration::from_secs(6);

pub struct Farm {
    pub screen: Screen,
    pub rng: Rng,
}

impl Farm {
    /// One search and its attack, from home to home. `None` if nothing good came within `bases`.
    pub async fn once(
        &mut self,
        settings: &Farming,
        bases: usize,
    ) -> Result<Option<Attack>, Error> {
        self.screen.doing(Doing::Searching);
        self.screen.home().await?;
        self.screen.zoom_out().await?;
        let (mut seen, mut last) = (0, None);
        // Since when the loot can't be read.
        let mut unread = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(180) {
            let look = self.screen.look().await?;
            match look.view {
                View::Home => self.screen.go(&look, Word::Battle).await?,
                View::BattleMenu => self.screen.go(&look, Word::FindMatch).await?,
                View::Army => self.screen.go(&look, Word::Attack).await?,
                View::Scout => {
                    // Two pictures have to agree, clouds can hide a digit.
                    let loot = self.screen.known.lettering.loot(&gray(&look.frame));
                    if loot.is_none() || loot != last {
                        last = loot;
                        let since = *unread.get_or_insert_with(Instant::now);
                        if since.elapsed() > PATIENCE {
                            self.screen.log("Can't read the loot, next base");
                            self.screen.go(&look, Word::Next).await?;
                            (unread, last) = (None, None);
                        }
                        continue;
                    }
                    let Some(loot) = loot else { continue };
                    unread = None;
                    seen += 1;
                    let Loot { gold, elixir, .. } = loot;
                    let dark = loot.dark_elixir.map(|dark| format!(", {dark} dark"));
                    let dark = dark.unwrap_or_default();
                    self.screen
                        .log(format!("Base {seen}: {gold} gold, {elixir} elixir{dark}"));
                    let rules: Vec<&Rule> = settings
                        .rules
                        .iter()
                        .filter(|rule| rule.fits(&loot))
                        .collect();
                    // Reading the whole base takes longer, so only if it's worth it.
                    if !rules.is_empty()
                        && let Some((base, scouted)) = self.read_base().await?
                        && let Some(rule) = rules.iter().find(|rule| rule.fits_base(&scouted))
                        && let Some(attack) = self.attack(settings, rule, loot, &base).await?
                    {
                        self.screen.report(Event::Attacked(attack));
                        self.screen.home().await?;
                        return Ok(Some(attack));
                    }
                    if seen == bases {
                        self.screen.go(&look, Word::EndBattle).await?;
                        self.screen.home().await?;
                        return Ok(None);
                    }
                    self.screen.pause(0.4, 1.5).await;
                    self.screen.go(&look, Word::Next).await?;
                    last = None;
                }
                // Clouds.
                View::Unknown | View::Battle => {
                    tokio::time::sleep(Duration::from_millis(200)).await
                }
                _ => self.screen.clear(&look).await?,
            }
        }
        self.screen.home().await?;
        Ok(None)
    }

    /// The base in view, and what rules want to know about it.
    async fn read_base(&mut self) -> Result<Option<(Base, Scouted)>, Error> {
        let frame = self.screen.device.frame().await?;
        let known = &mut self.screen.known;
        let found = known.detector.find(&frame, LEAST, SIDE);
        let found = found.map_err(|e| Error::Odd(format!("no detector: {e}")))?;
        let Some(base) = base::read(&frame, &found, &known.kinds) else {
            self.screen.log("Can't read this base");
            return Ok(None);
        };
        let collectors = known.collectors.read(&frame, &base.grid, &base.buildings);
        let halls = known.halls.read(&frame, &base.grid, &base.buildings);
        let mut scouted = Scouted {
            collectors: collectors.iter().map(|reading| reading.fill).collect(),
            town_hall: halls.first().map(|reading| reading.level),
        };
        scouted.collectors.sort_by(|a, b| b.cmp(a));
        let hall = scouted
            .town_hall
            .map_or("?".into(), |level| level.to_string());
        let fills = scouted.collectors.iter().map(|fill| format!("{fill}%"));
        let fills = fills.collect::<Vec<_>>().join(", ");
        self.screen
            .log(format!("Town Hall {hall}, collectors {fills}"));
        Ok(Some((base, scouted)))
    }

    /// Plans and plays an attack on the base in view, until its result shows.
    /// `None` if there's no way to attack it.
    async fn attack(
        &mut self,
        settings: &Farming,
        rule: &Rule,
        offered: Loot,
        base: &Base,
    ) -> Result<Option<Attack>, Error> {
        self.screen.doing(Doing::Attacking);
        let start = Instant::now();
        let mut bar = Bar::read(&mut self.screen).await?;
        // Farming works without spells.
        let units = bar.slots.iter().filter(|slot| slot.kind != Kind::Spell);
        let mut units: Vec<Slot> = units.cloned().collect();
        let groups = &self.screen.known.groups;
        settings
            .order
            .sort(&mut units, groups, |slot| slot.name.as_deref());
        let count = |slot: &Slot| slot.count.unwrap_or(1) as usize;
        let mut left: Vec<usize> = units.iter().map(count).collect();
        let troops = left.iter().sum();
        let known = &self.screen.known;
        let waves = plan::plan(
            base,
            troops,
            rule.sides as usize,
            &known.reach,
            &mut self.rng,
        );
        self.screen.log(format!(
            "Attacking {} buildings with {troops} units",
            base.buildings.len()
        ));
        if troops == 0 || waves.is_empty() {
            return Ok(None);
        }
        for (i, wave) in waves.iter().enumerate() {
            let shares = share(&mut left, wave.len(), waves[i..].iter().map(Vec::len).sum());
            let mut rest = &wave[..];
            for (slot, count) in units.iter().zip(shares) {
                let (part, after) = rest.split_at(count);
                rest = after;
                if !part.is_empty() {
                    bar.pick(&mut self.screen, slot).await?;
                    self.screen.taps(&on_screen(base, part)).await?;
                }
            }
            self.screen.pause(0.6, 1.8).await;
        }
        // Some may not have landed. They get another try at the first places.
        // Not heroes, a tap on one that's fighting uses its ability.
        bar.again(&mut self.screen).await?;
        for slot in bar.slots.clone() {
            if slot.kind != Kind::Troop {
                continue;
            }
            let count = slot.count.unwrap_or(5) as usize;
            self.screen.log(format!("Placing {count} that are left"));
            bar.pick(&mut self.screen, &slot).await?;
            let places: Vec<_> = waves[0].iter().copied().cycle().take(count).collect();
            self.screen.taps(&on_screen(base, &places)).await?;
        }
        self.see_through(start, &rule.end, offered).await.map(Some)
    }

    /// Follows the battle and ends it if the rule says so, until the result.
    async fn see_through(
        &mut self,
        start: Instant,
        end: &End,
        offered: Loot,
    ) -> Result<Attack, Error> {
        let (mut watch, mut left, mut damage) = (Watch::default(), offered, 0);
        // When it was last told to end.
        let mut ended: Option<Instant> = None;
        while start.elapsed() < BATTLE {
            let look = self.screen.look().await?;
            let gray = gray(&look.frame);
            let lettering = &self.screen.known.lettering;
            match look.view {
                View::Result | View::Home => {
                    let seconds = start.elapsed().as_secs() as u32;
                    // If the result can't be read, it's what was seen last.
                    let taken = |before: u32, after: u32| before.saturating_sub(after);
                    let mut outcome = Outcome {
                        damage,
                        loot: Loot {
                            gold: taken(offered.gold, left.gold),
                            elixir: taken(offered.elixir, left.elixir),
                            dark_elixir: offered
                                .dark_elixir
                                .map(|dark| taken(dark, left.dark_elixir.unwrap_or(0))),
                        },
                    };
                    if look.view == View::Result {
                        outcome = self.outcome().await?.unwrap_or(outcome);
                    }
                    let Outcome { damage, loot } = outcome;
                    self.screen.log(format!(
                        "Got {} gold and {} elixir, {damage}% in {seconds} s",
                        loot.gold, loot.elixir
                    ));
                    self.screen.pause(0.5, 2.0).await;
                    return Ok(Attack {
                        offered,
                        gained: loot,
                        damage,
                        seconds,
                    });
                }
                View::Battle => {
                    let (now, done) = (lettering.loot(&gray), lettering.damage(&gray));
                    left = now.unwrap_or(left);
                    damage = done.unwrap_or(damage);
                    let why = watch.over(end, start.elapsed(), now, done);
                    let waited = ended.is_none_or(|at| at.elapsed() > Duration::from_secs(8));
                    if let Some(why) = why.filter(|_| waited) {
                        self.screen.log(format!("Ending the battle, {why}"));
                        self.end(&look).await?;
                        ended = Some(Instant::now());
                    }
                }
                _ => {}
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Err(Error::Odd("a battle that doesn't end".into()))
    }

    /// The result, once its numbers stopped counting up.
    async fn outcome(&mut self) -> Result<Option<Outcome>, Error> {
        let (start, mut last) = (Instant::now(), None);
        while start.elapsed() < Duration::from_secs(8) {
            let frame = self.screen.device.frame().await?;
            let now = self.screen.known.lettering.outcome(&gray(&frame));
            if now.is_some() && now == last {
                return Ok(now);
            }
            last = now;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Ok(None)
    }

    /// Leaves a running battle, which the game wants to have confirmed.
    async fn end(&mut self, look: &Look) -> Result<(), Error> {
        if !self.screen.press(look, Word::EndBattle).await? {
            self.screen.press(look, Word::Surrender).await?;
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            self.screen.pause(0.4, 0.8).await;
            let look = self.screen.look().await?;
            if look.view == View::Result || self.screen.press(&look, Word::Okay).await? {
                break;
            }
        }
        Ok(())
    }
}

fn on_screen(base: &Base, places: &[(f64, f64)]) -> Vec<(f64, f64)> {
    places
        .iter()
        .map(|(a, b)| base.grid.screen(*a, *b))
        .collect()
}

/// How many of each troop go with a wave of `now` places when `all` are still
/// to come. Takes them from `left`.
fn share(left: &mut [usize], now: usize, all: usize) -> Vec<usize> {
    let mut rest = now;
    let last = left.len() - 1;
    let mut out = Vec::new();
    for (i, have) in left.iter_mut().enumerate() {
        let part = (*have * now + all / 2) / all.max(1);
        let count = if i == last { rest } else { part }.min(*have).min(rest);
        *have -= count;
        rest -= count;
        out.push(count);
    }
    // Rounding can leave a few places. Whoever is left takes them.
    for (have, count) in left.iter_mut().zip(&mut out) {
        let more = rest.min(*have);
        *have -= more;
        *count += more;
        rest -= more;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_share_all_troops() {
        for first in 0..=41 {
            let mut left = vec![10, 6, 10, 15];
            let one = share(&mut left, first, 41);
            let two = share(&mut left, 41 - first, 41 - first);
            assert_eq!(one.iter().sum::<usize>(), first);
            assert_eq!(two.iter().sum::<usize>(), 41 - first);
            assert_eq!(left, [0; 4]);
        }
        // Halves are about even.
        assert_eq!(share(&mut [10, 6, 10, 15], 20, 41), [5, 3, 5, 7]);
    }
}
