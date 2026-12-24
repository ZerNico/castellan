//! All attacks, one line of JSON each.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use chrono::{Local, TimeZone};
use coc_bot::config::limits::Today;
use coc_bot::report::Village;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::fleet::now;
use crate::store::open_id;

/// How many attacks are kept at hand. The file has all of them.
const RECENT: usize = 1000;
/// How many days are told, and how long one is in milliseconds.
const DAYS: u64 = 30;
const DAY: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Attack {
    /// When it was over, in milliseconds since 1970.
    pub at: u64,
    pub serial: String,
    /// By its id. Only missing in older files.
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

/// What a village did on one day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Day {
    /// Like `2026-12-24`, by the server's clock.
    pub date: String,
    pub serial: String,
    #[schema(required)]
    pub account: Option<String>,
    /// At home, and what they brought.
    pub attacks: u32,
    pub gained: Loot,
    /// In the Builder Base.
    pub battles: u32,
}

pub struct History {
    kept: Mutex<Kept>,
}

struct Kept {
    file: File,
    recent: VecDeque<Attack>,
    /// The newest at the end.
    days: Vec<Day>,
}

impl History {
    pub fn open(file: &Path) -> io::Result<Self> {
        let mut options = OpenOptions::new();
        let mut kept = Kept {
            file: options.create(true).append(true).open(file)?,
            recent: VecDeque::new(),
            days: Vec::new(),
        };
        for line in BufReader::new(File::open(file)?).lines() {
            // The last line can be cut off after a crash.
            if let Ok(attack) = serde_json::from_str::<Attack>(&line?) {
                // Before 0.3 the village that's open had no account.
                let account = attack.account.or_else(|| Some(open_id(&attack.serial)));
                kept.push(Attack { account, ..attack });
            }
        }
        Ok(Self {
            kept: Mutex::new(kept),
        })
    }

    pub fn add(&self, attack: Attack) -> io::Result<()> {
        // It starts with the line break, so a cut off line only loses itself.
        let line = format!("\n{}", serde_json::to_string(&attack)?);
        let mut kept = self.lock();
        kept.push(attack);
        kept.file.write_all(line.as_bytes())
    }

    /// What a village did at home since midnight, on any device.
    pub fn today(&self, account: &str) -> Today {
        let today = date(now());
        let kept = self.lock();
        let days = kept.days.iter().rev().take_while(|day| day.date == today);
        let own = days.filter(|day| day.account.as_deref() == Some(account));
        own.fold(Today::default(), |sum, day| Today {
            attacks: sum.attacks + day.attacks,
            gained: sum
                .gained
                .saturating_add(day.gained.gold)
                .saturating_add(day.gained.elixir),
        })
    }

    /// The last ones, the newest first.
    pub fn recent(&self) -> Vec<Attack> {
        self.lock().recent.iter().rev().cloned().collect()
    }

    /// Every village on each of the last days, the oldest first.
    pub fn days(&self) -> Vec<Day> {
        let first = date(now().saturating_sub(DAYS * DAY));
        let kept = self.lock();
        let days = kept.days.iter().filter(|day| day.date > first);
        days.cloned().collect()
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Kept {
    fn push(&mut self, attack: Attack) {
        self.count(&attack);
        if self.recent.len() == RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(attack);
    }

    fn count(&mut self, attack: &Attack) {
        let date = date(attack.at);
        let is = |day: &Day| day.is(&date, &attack.serial, attack.account.as_deref());
        let at = self.days.iter().rposition(is).unwrap_or_else(|| {
            self.days.push(Day {
                date: date.clone(),
                serial: attack.serial.clone(),
                account: attack.account.clone(),
                attacks: 0,
                gained: Loot::default(),
                battles: 0,
            });
            self.days.len() - 1
        });
        let day = &mut self.days[at];
        // The Builder Base has gold of its own.
        if attack.village == Village::Builder {
            day.battles += 1;
            return;
        }
        day.attacks += 1;
        let (all, new) = (&mut day.gained, attack.gained);
        all.gold = all.gold.saturating_add(new.gold);
        all.elixir = all.elixir.saturating_add(new.elixir);
        if let Some(dark) = new.dark_elixir {
            all.dark_elixir = Some(all.dark_elixir.unwrap_or(0).saturating_add(dark));
        }
    }
}

impl Day {
    fn is(&self, date: &str, serial: &str, account: Option<&str>) -> bool {
        self.date == date && self.serial == serial && self.account.as_deref() == account
    }
}

/// The day of a time in milliseconds since 1970.
fn date(at: u64) -> String {
    let time = Local.timestamp_millis_opt(at as i64).earliest();
    time.map_or_else(String::new, |time| time.format("%F").to_string())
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
            account: Some("x".into()),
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
        drop(history);
        let recent = History::open(&file).unwrap().recent();
        assert_eq!(recent, [attack(4), attack(2), attack(1)]);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn sums_up_days() {
        let name = format!("coc-days-{}.jsonl", std::process::id());
        let file = std::env::temp_dir().join(name);
        let history = History::open(&file).unwrap();
        let attack = |at, account: Option<&str>, village| Attack {
            at,
            serial: "a".into(),
            account: account.map(String::from),
            village,
            offered: None,
            gained: Loot {
                gold: 10,
                elixir: 5,
                dark_elixir: None,
            },
            damage: 50,
            seconds: 60,
        };
        let at = now();
        for (at, account, village) in [
            (at - 40 * DAY, None, Village::Home),
            (at - 2 * DAY, None, Village::Home),
            (at, Some("x"), Village::Home),
            (at, None, Village::Home),
            (at, None, Village::Builder),
            (at, None, Village::Home),
        ] {
            history.add(attack(at, account, village)).unwrap();
        }
        assert_eq!(history.today("x").attacks, 1);
        assert_eq!(history.today("y").attacks, 0);
        // The same account played on another device, too.
        let there = Attack {
            serial: "b".into(),
            ..attack(at, Some("x"), Village::Home)
        };
        history.add(there).unwrap();
        let today = history.today("x");
        assert_eq!((today.attacks, today.gained), (2, 30));
        // Older versions didn't say whose the open village was.
        let history = History::open(&file).unwrap();
        assert_eq!(history.today(&open_id("a")).attacks, 2);
        let days = history.days();
        let short: Vec<_> = days.iter().map(|day| (day.attacks, day.battles)).collect();
        assert_eq!(short, [(1, 0), (1, 0), (2, 1), (1, 0)]);
        std::fs::remove_file(file).unwrap();
    }
}
