//! Whose turn it is on a device, and who is away for how long.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_bot::config::Config;
use coc_bot::config::limits::Limit;

use crate::store::{Account, Setup};

#[derive(Debug, PartialEq, Eq)]
pub enum Next<'a> {
    /// The village that's open.
    Open,
    /// An account, and whether its turn just begins.
    Account(&'a Account, bool),
    /// Nobody plays for this long. `None` is until the bot is started again.
    Nobody(Option<Duration>),
}

fn turn_length(setup: &Setup) -> Duration {
    Duration::from_secs(u64::from(setup.minutes) * 60)
}

/// Whose turn it is, after who played and for how long. `away` says for how long someone
/// can't play, and 0 is not at all. The open village is only right if no accounts are known:
/// otherwise it could be one the user doesn't want played.
pub fn next<'a>(
    setup: &'a Setup,
    current: Option<(&str, Duration)>,
    away: impl Fn(Option<&Account>) -> Option<Duration>,
) -> Result<Next<'a>, &'static str> {
    let plays = |account: Option<&Account>| away(account) == Some(Duration::ZERO);
    if setup.accounts.is_empty() {
        return Ok(if plays(None) {
            Next::Open
        } else {
            Next::Nobody(away(None))
        });
    }
    if !setup.accounts.iter().any(|account| account.on) {
        return Err("No account is switched on");
    }
    let now = |account: &&Account| account.on && plays(Some(account));
    let at = current.and_then(|(id, _)| setup.accounts.iter().position(|a| a.id == id));
    let goes_on = current.is_some_and(|(_, played)| played < turn_length(setup));
    if let Some(account) = at.map(|at| &setup.accounts[at]).filter(now)
        && goes_on
    {
        return Ok(Next::Account(account, false));
    }
    // The next one after it, which can be the same again.
    let (before, rest) = setup.accounts.split_at(at.map_or(0, |at| at + 1));
    if let Some(account) = rest.iter().chain(before).find(now) {
        return Ok(Next::Account(account, true));
    }
    let on = setup.accounts.iter().filter(|account| account.on);
    Ok(Next::Nobody(on.filter_map(|a| away(Some(a))).min()))
}

/// The villages that can't be played for a while, by the ids of their accounts.
#[derive(Default)]
pub struct Away(HashMap<String, Reason>);

struct Reason {
    /// The limit that's reached. `None` is something the user can't change here.
    limit: Option<Limit>,
    /// `None` is until the bot is started again.
    until: Option<Instant>,
}

impl Away {
    /// For a limit that's reached.
    pub fn send(&mut self, village: &str, limit: &Limit, time: Option<Duration>) {
        self.add(village, Some(limit.clone()), time);
    }

    /// For an account that can't be opened.
    pub fn skip(&mut self, village: &str, time: Duration) {
        self.add(village, None, Some(time));
    }

    fn add(&mut self, village: &str, limit: Option<Limit>, time: Option<Duration>) {
        let until = time.map(|time| Instant::now() + time);
        self.0.insert(village.into(), Reason { limit, until });
    }

    /// For how long someone can't play, also because of the time of the week. A limit that
    /// was changed doesn't count any more.
    pub fn time(&self, village: &str, config: &Config, second: u32) -> Option<Duration> {
        let hours = Duration::from_secs(config.starts_in(second).into());
        let holds = |reason: &&Reason| {
            let limit = reason.limit.as_ref();
            limit.is_none_or(|limit| config.limits.contains(limit))
        };
        let Some(reason) = self.0.get(village).filter(holds) else {
            return Some(hours);
        };
        let left = reason.until?.saturating_duration_since(Instant::now());
        Some(left.max(hours))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coc_bot::config::{Hours, every_day};

    fn account(id: &str, on: bool) -> Account {
        Account {
            id: id.into(),
            on,
            config: None,
        }
    }

    #[test]
    fn accounts_take_turns() {
        let mut setup = Setup {
            accounts: vec![account("a", true), account("b", false), account("c", true)],
            minutes: 10,
            ..Setup::default()
        };
        // Who's next, if those in `asleep` don't play for an hour.
        let who = |setup: &Setup, current: Option<(&str, u64)>, asleep: &[&str]| {
            let current = current.map(|(id, minutes)| (id, Duration::from_secs(minutes * 60)));
            let away = |a: Option<&Account>| {
                let asleep = asleep.contains(&a.map_or("open", |a| &a.id));
                Some(Duration::from_secs(if asleep { 3600 } else { 0 }))
            };
            match next(setup, current, away) {
                Ok(Next::Account(account, true)) => format!("{} begins", account.id),
                Ok(Next::Account(account, false)) => account.id.clone(),
                Ok(Next::Nobody(Some(time))) => format!("nobody for {time:?}"),
                Ok(other) => format!("{other:?}"),
                Err(_) => "problem".into(),
            }
        };
        assert_eq!(who(&setup, None, &[]), "a begins");
        assert_eq!(who(&setup, Some(("a", 9)), &[]), "a");
        assert_eq!(who(&setup, Some(("a", 10)), &[]), "c begins");
        assert_eq!(who(&setup, Some(("c", 10)), &[]), "a begins");
        // Switched off in the middle of its turn, or gone.
        assert_eq!(who(&setup, Some(("b", 1)), &[]), "c begins");
        assert_eq!(who(&setup, Some(("x", 1)), &[]), "a begins");
        // Outside its playing times.
        assert_eq!(who(&setup, Some(("a", 1)), &["a"]), "c begins");
        assert_eq!(who(&setup, Some(("c", 10)), &["a"]), "c begins");
        assert_eq!(
            who(&setup, Some(("c", 10)), &["a", "c"]),
            "nobody for 3600s"
        );
        // Never a village nobody chose.
        setup.accounts[0].on = false;
        setup.accounts[2].on = false;
        assert_eq!(who(&setup, None, &[]), "problem");
        setup.accounts.clear();
        assert_eq!(who(&setup, None, &[]), "Open");
        assert_eq!(who(&setup, None, &["open"]), "nobody for 3600s");
    }

    #[test]
    fn a_limit_sends_away_until_its_changed() {
        let limit = Limit {
            on: true,
            attacks: Some(10),
            ..Limit::default()
        };
        let mut config = Config {
            limits: vec![limit.clone()],
            ..Config::default()
        };
        let mut away = Away::default();
        assert_eq!(away.time("a", &config, 0), Some(Duration::ZERO));
        away.send("a", &limit, Some(Duration::from_secs(600)));
        assert!(away.time("a", &config, 0).unwrap() > Duration::from_secs(590));
        assert_eq!(away.time("b", &config, 0), Some(Duration::ZERO));
        // The playing times still count.
        config.playing = vec![Hours {
            from: 60,
            to: 120,
            days: every_day(),
        }];
        assert_eq!(away.time("a", &config, 0), Some(Duration::from_secs(3600)));
        away.send("a", &limit, None);
        assert_eq!(away.time("a", &config, 3600), None);
        config.limits[0].attacks = Some(20);
        assert_eq!(away.time("a", &config, 3600), Some(Duration::ZERO));
        // Nothing the user changes brings back an account that's gone.
        away.skip("a", Duration::from_secs(600));
        assert!(away.time("a", &config, 3600).unwrap() > Duration::from_secs(590));
    }

    #[test]
    fn waits_for_the_first_one_that_comes_back() {
        let setup = Setup {
            accounts: vec![account("a", true), account("b", true), account("c", false)],
            ..Setup::default()
        };
        let times = |a: Option<u64>, b: Option<u64>| {
            let away = |who: Option<&Account>| match who.map(|who| &*who.id) {
                Some("a") => a.map(Duration::from_secs),
                Some("b") => b.map(Duration::from_secs),
                _ => Some(Duration::from_secs(1)),
            };
            next(&setup, None, away).unwrap()
        };
        let nobody = |seconds| Next::Nobody(Some(Duration::from_secs(seconds)));
        assert_eq!(times(Some(90), Some(60)), nobody(60));
        assert_eq!(times(None, Some(60)), nobody(60));
        assert_eq!(times(None, None), Next::Nobody(None));
    }
}
