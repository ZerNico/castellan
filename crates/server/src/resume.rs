//! Which devices were playing, so they go on after the server or the computer restarted.

use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use tracing::warn;

use crate::store::write;

pub struct Resume {
    file: PathBuf,
    serials: Mutex<BTreeSet<String>>,
}

impl Resume {
    pub fn open(file: PathBuf) -> io::Result<Self> {
        let serials = match std::fs::read(&file) {
            // Nothing important is lost if it can't be read.
            Ok(text) => serde_json::from_slice(&text).unwrap_or_default(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            file,
            serials: Mutex::new(serials),
        })
    }

    pub fn all(&self) -> BTreeSet<String> {
        self.lock().clone()
    }

    pub fn add(&self, serial: &str) {
        self.change(|serials| serials.insert(serial.into()));
    }

    pub fn remove(&self, serial: &str) {
        self.change(|serials| serials.remove(serial));
    }

    fn lock(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.serials.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `change` says whether it did anything.
    fn change(&self, change: impl FnOnce(&mut BTreeSet<String>) -> bool) {
        let mut serials = self.lock();
        if change(&mut serials)
            && let Err(e) = write(
                &self.file,
                serde_json::json!(*serials).to_string().as_bytes(),
            )
        {
            warn!("Can't save who plays: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_who_played() {
        let file = std::env::temp_dir().join(format!("coc-resume-{}.json", std::process::id()));
        let resume = Resume::open(file.clone()).unwrap();
        resume.add("a");
        resume.add("b");
        resume.remove("a");
        let all = |file: &PathBuf| Resume::open(file.clone()).unwrap().all();
        assert_eq!(all(&file), BTreeSet::from(["b".to_string()]));
        std::fs::write(&file, "[").unwrap();
        assert!(all(&file).is_empty());
        std::fs::remove_file(file).unwrap();
    }
}
