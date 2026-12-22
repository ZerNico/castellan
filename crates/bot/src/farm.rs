//! Farms: finds a base with enough loot, attacks it and comes home.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::cards::Kind;
use coc_vision::{Base, Loot, Word, base, gray};

use crate::bar::{Bar, Slot};
use crate::plan;
use crate::rng::Rng;
use crate::screen::{Look, Screen};
use crate::view::View;

/// The squares the detector looks at, in screen heights. Whole bases are small
/// when zoomed out, so not the full height.
const SIDE: f64 = 0.6;
/// How sure the detector has to be to count at all.
const LEAST: f32 = 0.5;
/// Attacks come from this many edges.
const WAVES: usize = 2;
/// A battle takes three minutes at most, and half a minute to start.
const BATTLE: Duration = Duration::from_secs(215);

/// How long a screen may stay unknown before something is done about it.
const PATIENCE: Duration = Duration::from_secs(6);
/// The game's package.
pub const GAME: &str = "com.supercell.clashofclans";

pub struct Farm {
    pub screen: Screen,
    pub rng: Rng,
    /// The least gold and elixir together to attack for.
    pub least: u32,
}

impl Farm {
    /// One search and its attack, from home to home. The loot it went for, or
    /// `None` if nothing good came within `bases`.
    pub async fn once(&mut self, bases: usize) -> Result<Option<Loot>, Error> {
        self.home().await?;
        self.screen.zoom_out().await?;
        let (mut seen, mut last) = (0, None);
        // Since when the loot can't be read.
        let mut unread = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(180) {
            let look = self.screen.look().await?;
            match look.view {
                View::Home => self.go(&look, Word::Battle).await?,
                View::BattleMenu => self.go(&look, Word::FindMatch).await?,
                View::Army => self.go(&look, Word::Attack).await?,
                View::Scout => {
                    // Two pictures have to agree, clouds can hide a digit.
                    let loot = self.screen.known.lettering.loot(&gray(&look.frame));
                    if loot.is_none() || loot != last {
                        last = loot;
                        let since = *unread.get_or_insert_with(Instant::now);
                        if since.elapsed() > PATIENCE {
                            println!("can't read the loot, next one");
                            self.go(&look, Word::Next).await?;
                            (unread, last) = (None, None);
                        }
                        continue;
                    }
                    let Some(loot) = loot else { continue };
                    unread = None;
                    seen += 1;
                    println!("base {seen}: {} gold, {} elixir", loot.gold, loot.elixir);
                    if loot.gold + loot.elixir >= self.least && self.attack().await? {
                        self.home().await?;
                        return Ok(Some(loot));
                    }
                    if seen == bases {
                        self.go(&look, Word::EndBattle).await?;
                        self.home().await?;
                        return Ok(None);
                    }
                    self.screen.pause(0.4, 1.5).await;
                    self.go(&look, Word::Next).await?;
                    last = None;
                }
                // Clouds.
                View::Unknown | View::Battle => {
                    tokio::time::sleep(Duration::from_millis(200)).await
                }
                _ => self.clear(&look).await?,
            }
        }
        self.home().await?;
        Ok(None)
    }

    async fn go(&mut self, look: &Look, word: Word) -> Result<(), Error> {
        self.screen.press(look, word).await?;
        self.screen.pause(0.4, 1.0).await;
        Ok(())
    }

    /// Gets rid of whatever is over the village.
    async fn clear(&mut self, look: &Look) -> Result<(), Error> {
        println!("closing {:?}", look.view);
        match look.view {
            View::Result => self.go(look, Word::Return).await,
            View::StarBonus => self.go(look, Word::Claim).await,
            View::SkipChest => self.go(look, Word::Yes).await,
            View::Chest => {
                let (w, h) = (look.frame.width as f64, look.frame.height as f64);
                self.screen.tap(w * 0.49, h * 0.5, 0.1, 0.1).await?;
                self.screen.pause(0.3, 0.6).await;
                Ok(())
            }
            View::Popup | View::Army if self.screen.press(look, Word::Close).await? => {
                self.screen.pause(0.4, 1.0).await;
                Ok(())
            }
            _ => {
                self.screen.device.back().await?;
                self.screen.pause(0.6, 1.2).await;
                Ok(())
            }
        }
    }

    /// Comes home from any screen. If going back doesn't help, like after the
    /// game disconnected, it's started again.
    async fn home(&mut self) -> Result<(), Error> {
        let start = Instant::now();
        // When the screen got unknown, and how often going back was tried.
        let (mut unknown, mut backs) = (None, 0);
        while start.elapsed() < Duration::from_secs(150) {
            let look = self.screen.look().await?;
            match look.view {
                View::Home => return Ok(()),
                View::Scout => self.go(&look, Word::EndBattle).await?,
                View::Battle => {}
                View::Unknown => {
                    // It may just be loading.
                    let since = *unknown.get_or_insert_with(Instant::now);
                    if since.elapsed() > PATIENCE {
                        if backs == 2 {
                            self.restart().await?;
                            backs = 0;
                        } else {
                            self.clear(&look).await?;
                            backs += 1;
                        }
                        unknown = None;
                    }
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    continue;
                }
                _ => self.clear(&look).await?,
            }
            unknown = None;
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Err(Error::Odd("no way home".into()))
    }

    /// Starts the game again and waits until it shows something known.
    async fn restart(&mut self) -> Result<(), Error> {
        println!("restarting the game");
        self.screen.device.stop(GAME).await?;
        self.screen.pause(1.0, 3.0).await;
        self.screen.device.start(GAME).await?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(60) {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if self.screen.look().await?.view != View::Unknown {
                break;
            }
        }
        Ok(())
    }

    /// Plans and plays an attack on the base in view, until its result shows.
    /// `false` if there's no way to attack it.
    async fn attack(&mut self) -> Result<bool, Error> {
        let start = Instant::now();
        let frame = self.screen.device.frame().await?;
        let known = &mut self.screen.known;
        let found = known.detector.find(&frame, LEAST, SIDE);
        let found = found.map_err(|e| Error::Odd(format!("no detector: {e}")))?;
        let Some(base) = base::read(&frame, &found, &known.kinds) else {
            return Ok(false);
        };
        let mut bar = Bar::read(&mut self.screen).await?;
        // Farming works without spells.
        let units = bar.slots.iter().filter(|slot| slot.kind != Kind::Spell);
        let units: Vec<Slot> = units.cloned().collect();
        let count = |slot: &Slot| slot.count.unwrap_or(1) as usize;
        for slot in &units {
            println!("{}x {}", count(slot), slot.name.as_deref().unwrap_or("?"));
        }
        let mut left: Vec<usize> = units.iter().map(count).collect();
        let troops = left.iter().sum();
        let known = &self.screen.known;
        let waves = plan::plan(&base, troops, WAVES, &known.reach, &mut self.rng);
        println!(
            "{} buildings, {} places, {} ms",
            base.buildings.len(),
            waves.iter().map(Vec::len).sum::<usize>(),
            start.elapsed().as_millis()
        );
        if troops == 0 || waves.is_empty() {
            return Ok(false);
        }
        for (i, wave) in waves.iter().enumerate() {
            let shares = share(&mut left, wave.len(), waves[i..].iter().map(Vec::len).sum());
            let mut rest = &wave[..];
            for (slot, count) in units.iter().zip(shares) {
                let (part, after) = rest.split_at(count);
                rest = after;
                if !part.is_empty() {
                    bar.pick(&mut self.screen, slot).await?;
                    self.screen.taps(&on_screen(&base, part)).await?;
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
            println!("{count} troops left");
            bar.pick(&mut self.screen, &slot).await?;
            let places: Vec<_> = waves[0].iter().copied().cycle().take(count).collect();
            self.screen.taps(&on_screen(&base, &places)).await?;
        }
        while start.elapsed() < BATTLE {
            let look = self.screen.look().await?;
            if matches!(look.view, View::Result | View::Home) {
                println!("battle over after {} s", start.elapsed().as_secs());
                self.screen.pause(1.0, 3.0).await;
                return Ok(true);
            }
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
        Err(Error::Odd("a battle that doesn't end".into()))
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
