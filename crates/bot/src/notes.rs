//! What the bot remembers about one village. It outlives errors and other accounts' turns.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use crate::chores::Chore;
use crate::chores::upgrading::Memory;
use crate::config::{Army, BuilderArmy, Config};
use crate::report::Village;

/// When a chore that failed is tried again. That doubles so often at most.
const AGAIN: Duration = Duration::from_secs(60 * 60);
const MOST: u32 = 3;
/// Shorter waits aren't worth remembering over a restart.
const LONG: Duration = Duration::from_secs(20 * 60);

#[derive(Default)]
pub struct Notes {
    /// What's in the lists of upgrades, and what the game refused.
    pub upgrades: Memory,
    /// The army that was set last.
    pub army: Option<Army>,
    /// When that didn't work last.
    pub army_failed: Option<Instant>,
    /// The same in the Builder Base.
    pub builder_army: Option<BuilderArmy>,
    /// How many bases in a row weren't attacked.
    pub skipped: u32,
    /// The village whose battles a challenge of the Clan Games wants, while one runs.
    pub challenge: Option<Village>,
    /// When chores are due again. All others are.
    due: HashMap<Chore, Instant>,
    /// How often chores failed in a row.
    failed: HashMap<Chore, u32>,
    /// Those that failed one after the other, with none that worked in between.
    pub failing: Vec<Chore>,
    /// What the user wanted then.
    config: Option<Config>,
}

impl Notes {
    /// Once the user changed something, what depends on it is due again.
    pub fn follow(&mut self, config: &Config) {
        let Some(last) = self.config.replace(config.clone()) else {
            return;
        };
        let same = |chore: &Chore| chore.part(&last) == chore.part(config);
        self.due.retain(|chore, _| same(chore));
        self.failed.retain(|chore, _| same(chore));
        if !same(&Chore::Buildings) {
            self.upgrades.forget_refused();
        }
        if !same(&Chore::ClanGames) {
            self.challenge = None;
        }
    }

    /// The user played, so what was seen in the village may not be true any more.
    pub fn forget_village(&mut self) {
        self.upgrades = Memory::default();
        (self.army, self.army_failed, self.builder_army) = (None, None, None);
        self.challenge = None;
    }

    pub fn is_due(&self, chore: Chore) -> bool {
        self.due.get(&chore).is_none_or(|at| *at <= Instant::now())
    }

    /// Whether a challenge wants battles in the Builder Base, and the bot can get there.
    pub fn stays_in_builder_base(&self) -> bool {
        self.challenge == Some(Village::Builder) && self.is_due(Chore::BuilderBase)
    }

    /// The chores that wait for long, by their names, and for how many milliseconds.
    pub fn waits(&self) -> BTreeMap<String, u64> {
        let left = self
            .due
            .iter()
            .filter(|(chore, _)| self.failed(**chore) == 0);
        let left = left.map(|(chore, at)| (chore, at.saturating_duration_since(Instant::now())));
        let long = left.filter(|(_, time)| *time > LONG);
        long.map(|(chore, time)| (format!("{chore:?}"), time.as_millis() as u64))
            .collect()
    }

    /// Goes on with what `waits` told before the server was restarted.
    pub fn wait(&mut self, waits: &BTreeMap<String, u64>) {
        for chore in Chore::ALL {
            if let Some(time) = waits.get(&format!("{chore:?}")) {
                self.put_off(chore, Duration::from_millis(*time));
            }
        }
    }

    /// Doesn't wait any longer with one.
    pub fn hurry(&mut self, chore: Chore) {
        self.due.remove(&chore);
    }

    /// Puts one off as if it failed, longer each time in a row. How long.
    pub fn fail(&mut self, chore: Chore) -> Duration {
        let times = self.failed.entry(chore).or_default();
        let time = AGAIN * 2u32.pow((*times).min(MOST));
        *times += 1;
        self.put_off(chore, time);
        time
    }

    /// How often it failed in a row.
    pub fn failed(&self, chore: Chore) -> u32 {
        self.failed.get(&chore).copied().unwrap_or_default()
    }

    /// It didn't fail.
    pub fn worked(&mut self, chore: Chore) {
        self.failed.remove(&chore);
    }

    pub fn put_off(&mut self, chore: Chore, time: Duration) {
        self.due.insert(chore, Instant::now() + time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_waits_survive_a_restart() {
        let mut notes = Notes::default();
        notes.put_off(Chore::BuilderBase, Duration::from_secs(8 * 60 * 60));
        notes.put_off(Chore::Gifts, Duration::from_secs(60));
        notes.fail(Chore::Helpers);
        let mut next = Notes::default();
        next.wait(&notes.waits());
        assert!(!next.is_due(Chore::BuilderBase));
        assert!(next.is_due(Chore::Gifts) && next.is_due(Chore::Helpers));
    }

    #[test]
    fn a_chore_is_put_off_until_something_changes() {
        let mut notes = Notes::default();
        let mut config = Config::default();
        notes.follow(&config);
        assert!(notes.is_due(Chore::Helpers));
        notes.put_off(Chore::Helpers, Duration::from_secs(60));
        notes.follow(&config);
        assert!(!notes.is_due(Chore::Helpers) && notes.is_due(Chore::Gifts));
        config.helpers = true;
        notes.follow(&config);
        assert!(notes.is_due(Chore::Helpers));
        notes.put_off(Chore::Helpers, Duration::ZERO);
        assert!(notes.is_due(Chore::Helpers));
        notes.put_off(Chore::BuilderBase, Duration::from_secs(60));
        notes.hurry(Chore::BuilderBase);
        assert!(notes.is_due(Chore::BuilderBase));
        let hours = [1, 2, 4, 8, 8].map(|hours| Duration::from_secs(hours * 60 * 60));
        assert_eq!(hours.map(|_| notes.fail(Chore::Gifts)), hours);
        assert!(!notes.is_due(Chore::Gifts) && notes.failed(Chore::Gifts) == 5);
        notes.worked(Chore::Gifts);
        assert_eq!(notes.fail(Chore::Gifts), hours[0]);
    }
}
