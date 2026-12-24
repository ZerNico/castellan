//! Whose turn it is on a device, and who is away for how long.
//!
//! Switching takes a while, so nobody is interrupted: a turn ends between two attacks, and only if
//! someone else can play. Whoever has waited longest is next.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_bot::config::Config;
use coc_bot::config::limits::Limit;

use crate::store::{Account, Setup};

/// How long until an account with nothing to attack for is looked after again, while others play.
const LOOKS: Duration = Duration::from_secs(60 * 60);

/// What an account waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// Nothing, it can play.
    Ready,
    /// There's nothing to attack for. It only plays if nobody else can.
    Idle(Duration),
    Away(Duration),
    /// Until the bot is started again.
    Over,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next<'a> {
    /// The village that's open.
    Open,
    Account(&'a Account),
    /// Nobody plays for this long. `None` is until the bot is started again.
    Nobody(Option<Duration>),
}

fn turn_length(setup: &Setup) -> Duration {
    Duration::from_secs(u64::from(setup.minutes) * 60)
}

/// Whose turn it is, after who played and for how long. `last` is when someone played last, 0 is
/// never.
pub fn next<'a>(
    setup: &'a Setup,
    current: Option<(&str, Duration)>,
    wait: impl Fn(Option<&Account>) -> Wait,
    last: impl Fn(&str) -> u64,
) -> Result<Next<'a>, &'static str> {
    if setup.accounts.is_empty() {
        // Otherwise it could be a village the user doesn't want played.
        if !setup.open {
            return Err("There's no account on this device");
        }
        return Ok(match wait(None) {
            Wait::Ready | Wait::Idle(_) => Next::Open,
            Wait::Away(time) => Next::Nobody(Some(time)),
            Wait::Over => Next::Nobody(None),
        });
    }
    let on = || setup.accounts.iter().filter(|account| account.on);
    if on().next().is_none() {
        return Err("No account is switched on");
    }
    let is_current = |account: &Account| current.is_some_and(|(id, _)| id == account.id);
    let ready = |account: &&Account| wait(Some(account)) == Wait::Ready;
    let others = || on().filter(ready).filter(|account| !is_current(account));
    if let Some(account) = on().filter(ready).find(|account| is_current(account)) {
        let goes_on = current.is_some_and(|(_, played)| played < turn_length(setup));
        if goes_on || others().next().is_none() {
            return Ok(Next::Account(account));
        }
    }
    // Of those that waited as long, the first in the list.
    if let Some(account) = others().min_by_key(|account| last(&account.id)) {
        return Ok(Next::Account(account));
    }
    let idle = |account: &'a Account| match wait(Some(account)) {
        // The one that's open stays, so nothing is switched for no reason.
        Wait::Idle(time) => Some((!is_current(account), time, account)),
        _ => None,
    };
    if let Some((_, _, account)) = on()
        .filter_map(idle)
        .min_by_key(|(other, time, _)| (*other, *time))
    {
        return Ok(Next::Account(account));
    }
    let away = on().filter_map(|account| match wait(Some(account)) {
        Wait::Away(time) => Some(time),
        _ => None,
    });
    Ok(Next::Nobody(away.min()))
}

/// The villages that can't be played for a while, by the ids of their accounts.
#[derive(Default)]
pub struct Away(HashMap<String, Reason>);

struct Reason {
    why: Why,
    /// `None` is until the bot is started again.
    until: Option<Instant>,
}

enum Why {
    /// A limit that's reached.
    Limit(Limit),
    /// There's nothing to attack for, with these settings.
    Idle(Box<Config>),
    /// Something the user can't change here.
    Trouble,
}

impl Away {
    /// For a limit that's reached.
    pub fn send(&mut self, village: &str, limit: &Limit, time: Option<Duration>) {
        self.add(village, Why::Limit(limit.clone()), time);
    }

    /// For an account that can't be played.
    pub fn skip(&mut self, village: &str, time: Option<Duration>) {
        self.add(village, Why::Trouble, time);
    }

    /// For one with nothing to attack for, so others can play.
    pub fn idle(&mut self, village: &str, config: &Config) {
        self.add(village, Why::Idle(Box::new(config.clone())), Some(LOOKS));
    }

    fn add(&mut self, village: &str, why: Why, time: Option<Duration>) {
        let until = time.map(|time| Instant::now() + time);
        self.0.insert(village.into(), Reason { why, until });
    }

    /// What someone waits for, also because of the time of the week. Once the user changed what
    /// it was about, it doesn't count any more.
    pub fn wait(&self, village: &str, config: &Config, second: u32) -> Wait {
        let hours = Duration::from_secs(config.starts_in(second).into());
        let holds = |reason: &&Reason| match &reason.why {
            Why::Limit(limit) => config.limits.contains(limit),
            Why::Idle(with) => **with == *config,
            Why::Trouble => true,
        };
        let reason = self.0.get(village).filter(holds);
        let left = match reason {
            None => Duration::ZERO,
            Some(Reason { until: None, .. }) => return Wait::Over,
            Some(Reason {
                until: Some(at), ..
            }) => at.saturating_duration_since(Instant::now()),
        };
        let is_idle = reason.is_some_and(|reason| matches!(reason.why, Why::Idle(_)));
        match (hours, left) {
            (Duration::ZERO, Duration::ZERO) => Wait::Ready,
            (Duration::ZERO, left) if is_idle => Wait::Idle(left),
            (hours, _) if is_idle => Wait::Away(hours),
            (hours, left) => Wait::Away(left.max(hours)),
        }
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

    const HOUR: Duration = Duration::from_secs(3600);

    /// Who's next. `waits` are those that aren't ready, and `last` when they played, of 9.
    fn who(
        setup: &Setup,
        current: Option<(&str, u64)>,
        waits: &[(&str, Wait)],
        last: &[(&str, u64)],
    ) -> String {
        let current = current.map(|(id, minutes)| (id, Duration::from_secs(minutes * 60)));
        let wait = |a: Option<&Account>| {
            let id = a.map_or("open", |a| &a.id);
            let own = waits.iter().find(|(one, _)| *one == id);
            own.map_or(Wait::Ready, |(_, wait)| *wait)
        };
        let last = |id: &str| {
            last.iter()
                .find(|(one, _)| *one == id)
                .map_or(0, |one| one.1)
        };
        match next(setup, current, wait, last) {
            Ok(Next::Account(account)) => account.id.clone(),
            Ok(Next::Nobody(Some(time))) => format!("nobody for {time:?}"),
            Ok(other) => format!("{other:?}"),
            Err(_) => "problem".into(),
        }
    }

    fn three() -> Setup {
        Setup {
            accounts: ["a", "b", "c"].map(|id| account(id, true)).to_vec(),
            minutes: 10,
            ..Setup::default()
        }
    }

    #[test]
    fn whoever_waited_longest_is_next() {
        let mut setup = three();
        assert_eq!(who(&setup, None, &[], &[]), "a");
        assert_eq!(who(&setup, None, &[], &[("a", 5), ("b", 3), ("c", 4)]), "b");
        assert_eq!(who(&setup, None, &[], &[("a", 5), ("b", 3)]), "c");
        // Nobody is interrupted, but then it's someone else's turn.
        let last = [("a", 9), ("b", 7), ("c", 6)];
        assert_eq!(who(&setup, Some(("a", 9)), &[], &last), "a");
        assert_eq!(who(&setup, Some(("a", 10)), &[], &last), "c");
        // Switched off in the middle of its turn, or gone.
        setup.accounts[0].on = false;
        assert_eq!(who(&setup, Some(("a", 1)), &[], &last), "c");
        assert_eq!(who(&setup, Some(("x", 1)), &[], &last), "c");
    }

    #[test]
    fn a_turn_goes_on_while_nobody_else_can_play() {
        let setup = three();
        let away = Wait::Away(HOUR);
        let asleep = [("b", away), ("c", Wait::Idle(HOUR))];
        assert_eq!(who(&setup, Some(("a", 500)), &asleep, &[]), "a");
        assert_eq!(who(&setup, Some(("a", 500)), &asleep[..1], &[]), "c");
        assert_eq!(
            who(&setup, Some(("a", 1)), &[("a", away)], &[("b", 1)]),
            "c"
        );
    }

    #[test]
    fn those_with_nothing_to_attack_for_make_way() {
        let setup = three();
        let idle = |minutes: u64| Wait::Idle(Duration::from_secs(minutes * 60));
        // b plays, although it has waited less than c.
        let two = [("a", idle(60)), ("c", idle(20))];
        assert_eq!(who(&setup, Some(("a", 1)), &two, &[("b", 9)]), "b");
        // If it's all of them, nothing is switched.
        let all = [("a", idle(60)), ("b", idle(40)), ("c", idle(20))];
        assert_eq!(who(&setup, Some(("a", 99)), &all, &[]), "a");
        assert_eq!(who(&setup, None, &all, &[]), "c");
        // The one that's open goes away.
        let all = [("a", Wait::Away(HOUR)), all[1], all[2]];
        assert_eq!(who(&setup, Some(("a", 1)), &all, &[]), "c");
    }

    #[test]
    fn waits_for_the_first_one_that_comes_back() {
        let mut setup = three();
        setup.accounts[2].on = false;
        let away = |seconds| Wait::Away(Duration::from_secs(seconds));
        let nobody = |a, b| who(&setup, None, &[("a", a), ("b", b)], &[]);
        assert_eq!(nobody(away(90), away(60)), "nobody for 60s");
        assert_eq!(nobody(Wait::Over, away(60)), "nobody for 60s");
        assert_eq!(nobody(Wait::Over, Wait::Over), "Nobody(None)");
    }

    #[test]
    fn never_plays_a_village_nobody_chose() {
        let mut setup = three();
        for account in &mut setup.accounts {
            account.on = false;
        }
        assert_eq!(who(&setup, None, &[], &[]), "problem");
        setup.accounts.clear();
        assert_eq!(who(&setup, None, &[], &[]), "Open");
        assert_eq!(
            who(&setup, None, &[("open", Wait::Idle(HOUR))], &[]),
            "Open"
        );
        let away = [("open", Wait::Away(HOUR))];
        assert_eq!(who(&setup, None, &away, &[]), "nobody for 3600s");
        // The last account was removed.
        setup.open = false;
        assert_eq!(who(&setup, None, &[], &[]), "problem");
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
        let long = |wait: Wait| matches!(wait, Wait::Away(time) if time > Duration::from_secs(590));
        let mut away = Away::default();
        assert_eq!(away.wait("a", &config, 0), Wait::Ready);
        away.send("a", &limit, Some(Duration::from_secs(600)));
        assert!(long(away.wait("a", &config, 0)));
        assert_eq!(away.wait("b", &config, 0), Wait::Ready);
        // The playing times still count.
        config.playing = vec![Hours {
            from: 60,
            to: 120,
            days: every_day(),
        }];
        assert_eq!(away.wait("a", &config, 0), Wait::Away(HOUR));
        away.send("a", &limit, None);
        assert_eq!(away.wait("a", &config, 3600), Wait::Over);
        config.limits[0].attacks = Some(20);
        assert_eq!(away.wait("a", &config, 3600), Wait::Ready);
        // Nothing the user changes brings back an account that's gone.
        away.skip("a", Some(Duration::from_secs(600)));
        assert!(long(away.wait("a", &config, 3600)));
    }

    #[test]
    fn changed_settings_end_idling() {
        let mut config = Config::default();
        let mut away = Away::default();
        away.idle("a", &config);
        assert!(matches!(away.wait("a", &config, 0), Wait::Idle(_)));
        config.farming.spells = !config.farming.spells;
        assert_eq!(away.wait("a", &config, 0), Wait::Ready);
    }
}
