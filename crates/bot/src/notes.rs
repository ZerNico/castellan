//! What the bot remembers about one village. It outlives errors and other accounts' turns.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::chores::Chore;
use crate::chores::upgrading::Memory;
use crate::config::{Army, Config};
use crate::report::Village;

#[derive(Default)]
pub struct Notes {
    /// What's in the lists of upgrades, and what the game refused.
    pub upgrades: Memory,
    /// The army that was set last.
    pub army: Option<Army>,
    /// How many bases in a row weren't attacked.
    pub skipped: u32,
    /// The village whose battles a challenge of the Clan Games wants, while one runs.
    pub challenge: Option<Village>,
    /// When chores are due again. All others are.
    due: HashMap<Chore, Instant>,
    /// What the user wanted then.
    config: Option<Config>,
}

impl Notes {
    /// Once the user changed something, everything is due again.
    pub fn follow(&mut self, config: &Config) {
        if self.config.as_ref() != Some(config) {
            self.due.clear();
            self.upgrades.forget_refused();
            self.challenge = None;
            self.config = Some(config.clone());
        }
    }

    pub fn is_due(&self, chore: Chore) -> bool {
        self.due.get(&chore).is_none_or(|at| *at <= Instant::now())
    }

    /// Whether a challenge wants battles in the Builder Base, and the bot can get there.
    pub fn stays_in_builder_base(&self) -> bool {
        self.challenge == Some(Village::Builder) && self.is_due(Chore::BuilderBase)
    }

    /// Doesn't wait any longer with one.
    pub fn hurry(&mut self, chore: Chore) {
        self.due.remove(&chore);
    }

    pub fn put_off(&mut self, chore: Chore, time: Duration) {
        self.due.insert(chore, Instant::now() + time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
