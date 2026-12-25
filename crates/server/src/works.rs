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
        all.insert(account.into(), works.into_iter().map(one).collect());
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
        let all = Kept::open(file.clone()).unwrap().all();
        assert_eq!(all["x"][0].running[0].done, 61_000);
        std::fs::remove_file(file).unwrap();
    }
}
