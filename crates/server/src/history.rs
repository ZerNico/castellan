//! All attacks, one line of JSON each.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::sync::Mutex;

use chrono::{Local, NaiveTime};
use coc_bot::limits::Today;
use coc_bot::report::Village;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// How many are kept at hand, and at least all of the last day. The file has all of them.
const RECENT: usize = 1000;
const DAY: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Attack {
    /// When it was over, in milliseconds since 1970.
    pub at: u64,
    pub serial: String,
    /// `None` if the device had no accounts.
    #[schema(required)]
    pub account: Option<String>,
    pub village: Village,
    /// `None` in the Builder Base, which doesn't tell.
    #[schema(required)]
    pub offered: Option<Loot>,
    pub gained: Loot,
    /// In percent, up to 200 in the Builder Base.
    pub damage: u32,
    pub seconds: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Loot {
    pub gold: u32,
    pub elixir: u32,
    /// `None` if there's no such thing.
    #[schema(required)]
    pub dark_elixir: Option<u32>,
}

impl From<coc_vision::Loot> for Loot {
    fn from(loot: coc_vision::Loot) -> Self {
        Self {
            gold: loot.gold,
            elixir: loot.elixir,
            dark_elixir: loot.dark_elixir,
        }
    }
}

impl From<coc_vision::Stored> for Loot {
    fn from(stored: coc_vision::Stored) -> Self {
        Self {
            gold: stored.gold,
            elixir: stored.elixir,
            dark_elixir: stored.dark_elixir,
        }
    }
}

pub struct History {
    kept: Mutex<(File, VecDeque<Attack>)>,
}

impl History {
    pub fn open(file: &Path) -> io::Result<Self> {
        let mut options = OpenOptions::new();
        let writer = options.create(true).append(true).open(file)?;
        let mut recent = VecDeque::new();
        for line in BufReader::new(File::open(file)?).lines() {
            // The last line can be cut off after a crash.
            if let Ok(attack) = serde_json::from_str(&line?) {
                push(&mut recent, attack);
            }
        }
        Ok(Self {
            kept: Mutex::new((writer, recent)),
        })
    }

    pub fn add(&self, attack: Attack) -> io::Result<()> {
        // It starts with the line break, so a cut off line only loses itself.
        let line = format!("\n{}", serde_json::to_string(&attack)?);
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        let (file, recent) = &mut *kept;
        push(recent, attack);
        file.write_all(line.as_bytes())
    }

    /// What a village did at home since midnight.
    pub fn today(&self, serial: &str, account: Option<&str>) -> Today {
        let midnight = Local::now().with_time(NaiveTime::MIN).earliest();
        let midnight = midnight.map_or(0, |at| at.timestamp_millis() as u64);
        self.since(midnight, serial, account)
    }

    fn since(&self, at: u64, serial: &str, account: Option<&str>) -> Today {
        let kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        let mut today = Today::default();
        for attack in kept.1.iter().rev().take_while(|attack| attack.at >= at) {
            if attack.serial == serial
                && attack.account.as_deref() == account
                && attack.village == Village::Home
            {
                today.attacks += 1;
                today.gained += attack.gained.gold + attack.gained.elixir;
            }
        }
        today
    }

    /// The last ones, the newest first.
    pub fn recent(&self) -> Vec<Attack> {
        let kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.1.iter().rev().cloned().collect()
    }
}

fn push(recent: &mut VecDeque<Attack>, attack: Attack) {
    let old = |first: &Attack| first.at + DAY < attack.at;
    if recent.len() >= RECENT && recent.front().is_some_and(old) {
        recent.pop_front();
    }
    recent.push_back(attack);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_restart_and_a_cut_off_line() {
        let name = format!("coc-history-{}.jsonl", std::process::id());
        let file = std::env::temp_dir().join(name);
        let attack = |at| Attack {
            at,
            serial: "a".into(),
            account: None,
            village: Village::Home,
            offered: None,
            gained: Loot::default(),
            damage: 50,
            seconds: 60,
        };
        let history = History::open(&file).unwrap();
        history.add(attack(1)).unwrap();
        history.add(attack(2)).unwrap();
        drop(history);
        let mut broken = OpenOptions::new().append(true).open(&file).unwrap();
        broken.write_all(b"\n{\"at\": 3, \"ser").unwrap();
        let history = History::open(&file).unwrap();
        history.add(attack(4)).unwrap();
        let since = |at, serial, account| history.since(at, serial, account).attacks;
        assert_eq!((since(2, "a", None), since(0, "b", None)), (2, 0));
        assert_eq!(since(0, "a", Some("x")), 0);
        drop(history);
        let recent = History::open(&file).unwrap().recent();
        assert_eq!(recent, [attack(4), attack(2), attack(1)]);
        std::fs::remove_file(file).unwrap();
    }
}
