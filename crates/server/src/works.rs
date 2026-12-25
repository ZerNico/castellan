//! What's upgraded in each village, as the bots saw it last. It's kept over a restart, because the
//! times still count.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use coc_bot::report::{Crew, Work};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::store::write;

/// An upgrade that runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Upgrade {
    pub name: String,
    /// When it's done, in milliseconds since 1970.
    pub done: u64,
}

/// What builders, the laboratory or the Pet House do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Works {
    pub crew: Crew,
    /// How many there are.
    pub all: u32,
    pub running: Vec<Upgrade>,
    /// What the bot is saving for.
    #[schema(required)]
    pub saving: Option<String>,
}

/// By the accounts' ids.
type All = BTreeMap<String, Vec<Works>>;

pub struct Kept {
    file: PathBuf,
    all: Mutex<All>,
}

impl Kept {
    pub fn open(file: PathBuf) -> io::Result<Self> {
        let all = match std::fs::read(&file) {
            // It's looked up again soon if it can't be read.
            Ok(text) => serde_json::from_slice(&text).unwrap_or_default(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => All::new(),
            Err(e) => return Err(e),
        };
        let all = Mutex::new(all);
        Ok(Self { file, all })
    }

    fn lock(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn all(&self) -> All {
        self.lock().clone()
    }

    /// Whether an upgrade was done in some time.
    pub fn is_done(&self, account: &str, since: u64, now: u64) -> bool {
        let all = self.lock();
        let works = all.get(account).into_iter().flatten();
        // Nobody visits the Builder Base just for that.
        let works = works.filter(|works| !works.crew.is_builder());
        let mut running = works.flat_map(|works| &works.running);
        running.any(|upgrade| since < upgrade.done && upgrade.done <= now)
    }

    /// When the next upgrade is done.
    pub fn next(&self, account: &str, now: u64) -> Option<u64> {
        let all = self.lock();
        let works = all.get(account).into_iter().flatten();
        let works = works.filter(|works| !works.crew.is_builder());
        let running = works.flat_map(|works| &works.running);
        running.map(|one| one.done).filter(|done| *done > now).min()
    }

    /// What was seen in a village at a time.
    pub fn save(&self, account: &str, works: Vec<Work>, now: u64) -> io::Result<()> {
        let upgrade = |(name, seconds): (String, u32)| Upgrade {
            name,
            done: now + u64::from(seconds) * 1000,
        };
        let one = |work: Work| Works {
            crew: work.crew,
            all: work.all,
            running: work.running.into_iter().map(upgrade).collect(),
            saving: work.saving,
        };
        let mut all = self.lock();
        let known = all.entry(account.into()).or_default();
        let new: Vec<Works> = works.into_iter().map(one).collect();
        known.retain(|old| new.iter().all(|new| new.crew != old.crew));
        known.extend(new);
        known.sort_by_key(|works| works.crew);
        write(&self.file, &serde_json::to_vec(&*all)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_still_count_after_a_restart() {
        let file = std::env::temp_dir().join(format!("coc-works-{}.json", std::process::id()));
        let kept = Kept::open(file.clone()).unwrap();
        let work = Work {
            crew: Crew::Builders,
            free: 1,
            all: 2,
            running: vec![("Cannon".into(), 60)],
            saving: None,
        };
        kept.save("x", vec![work], 1000).unwrap();
        let again = Kept::open(file.clone()).unwrap();
        assert_eq!(again.all()["x"][0].running[0].done, 61_000);
        assert!(again.is_done("x", 60_000, 61_000));
        assert!(!again.is_done("x", 60_000, 60_999) && !again.is_done("x", 61_000, 70_000));
        assert!(!again.is_done("y", 0, 70_000));
        std::fs::remove_file(file).unwrap();
    }
}
