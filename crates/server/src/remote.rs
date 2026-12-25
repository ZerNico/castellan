//! Answers what the user writes to their own bot on Telegram or Discord, if they allow that. How
//! it gets there is in `telegram` and `discord`, and here is what's done then.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinHandle;

use crate::alerts::{Alerts, Remote, Service};
use crate::api::State;
use crate::fleet::{Fleet, picture};
use crate::play::second_of_week;
use crate::store::{Account, Setup, Store};
use crate::{discord, telegram};

/// How often to look whether all still listen.
const CHECK: Duration = Duration::from_secs(60);

const HELP: &str = "/status\n/picture\n/start\n/pause\n/stop\n/next\n\nWith several devices or accounts add the number from /status, like /stop 2";

const BUSY: &str = "The device is busy, try again in a moment";

/// What someone wants, and the number after it.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    Status,
    Picture(Option<usize>),
    Start(Option<usize>),
    Stop(Option<usize>),
    Pause(Option<usize>),
    /// Plays an account next.
    Next(Option<usize>),
    Help,
}

impl Wish {
    pub fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        // In groups it's followed by the bot's name.
        let first = words.next()?.strip_prefix('/')?;
        let word = first.split('@').next()?.to_lowercase();
        let number = words.next().and_then(|word| word.parse().ok());
        Some(Self::of(&word, number))
    }

    /// By the command's name, in lower case.
    pub fn of(word: &str, number: Option<usize>) -> Self {
        match word {
            "status" => Self::Status,
            "picture" => Self::Picture(number),
            "start" => Self::Start(number),
            "stop" => Self::Stop(number),
            "pause" => Self::Pause(number),
            "next" => Self::Next(number),
            _ => Self::Help,
        }
    }
}

/// What it takes to do what someone wants.
pub struct Context {
    pub fleet: Arc<Fleet>,
    pub store: Arc<Store>,
}

/// Lets every bot listen that's allowed to, for as long as the server runs.
pub async fn listen(alerts: Arc<Alerts>, context: Arc<Context>) {
    let mut changes = alerts.changes();
    let mut running: HashMap<Remote, JoinHandle<()>> = HashMap::new();
    loop {
        let wanted = alerts.remotes();
        running.retain(|remote, listens| {
            let stays = wanted.contains(remote) && !listens.is_finished();
            if !stays {
                listens.abort();
            }
            stays
        });
        for remote in wanted {
            let start = |remote: &Remote| {
                let Remote { kind, token, who } = remote.clone();
                match kind {
                    Service::Telegram => {
                        tokio::spawn(telegram::listen(token, who, context.clone()))
                    }
                    Service::Discord => tokio::spawn(discord::listen(token, who, context.clone())),
                }
            };
            running.entry(remote).or_insert_with_key(start);
        }
        // One that crashed starts again.
        let _ = tokio::time::timeout(CHECK, changes.changed()).await;
    }
}

type Devices = Vec<(String, Setup)>;

fn name((serial, setup): &(String, Setup)) -> &str {
    setup.name.as_deref().unwrap_or(serial)
}

fn called(account: &Account, place: usize) -> String {
    let place = || format!("Account {}", place + 1);
    account.name.clone().unwrap_or_else(place)
}

/// One of several by the number the user sees, or the only one.
fn choose<T>(all: &[T], number: Option<usize>) -> Option<&T> {
    match number {
        Some(number) => all.get(number.checked_sub(1)?),
        None if all.len() == 1 => all.first(),
        None => None,
    }
}

impl Context {
    /// Does it, and gives the answer with a picture if one was wanted.
    pub async fn fulfill(&self, wish: Wish) -> (String, Option<Vec<u8>>) {
        fulfill(wish, &self.fleet, &self.store).await
    }
}

async fn fulfill(wish: Wish, fleet: &Fleet, store: &Store) -> (String, Option<Vec<u8>>) {
    let devices: Devices = store.settings().devices.into_iter().collect();
    let text = match wish {
        Wish::Help => HELP.into(),
        Wish::Status => status(&devices, fleet),
        Wish::Picture(number) => match choose(&devices, number) {
            Some(device) => match picture(fleet, &device.0).await {
                Some(picture) => return (name(device).into(), Some(picture)),
                None => format!("{} doesn't answer", name(device)),
            },
            None => which(&devices),
        },
        Wish::Start(number) => match choose(&devices, number) {
            Some(device) => {
                if fleet.start(&device.0) {
                    format!("Starting {}", name(device))
                } else {
                    BUSY.into()
                }
            }
            None => which(&devices),
        },
        Wish::Stop(number) => match choose(&devices, number) {
            Some(device) => {
                if fleet.stop(&device.0) {
                    format!("Stopping {}", name(device))
                } else {
                    format!("{} isn't running", name(device))
                }
            }
            None => which(&devices),
        },
        Wish::Pause(number) => match choose(&devices, number) {
            Some(device) => {
                if fleet.pause(&device.0) {
                    format!("Pausing {}", name(device))
                } else {
                    format!("{} isn't running", name(device))
                }
            }
            None => which(&devices),
        },
        Wish::Next(number) => {
            let all = accounts(&devices);
            match choose(&all, number) {
                Some((_, account, _)) if !account.on => "This account is off".into(),
                Some((_, account, _)) if !plays_now(store, account) => {
                    "It's outside this account's playing times".into()
                }
                Some((serial, account, called)) => {
                    if fleet.play_next(serial, account.id.clone()) {
                        format!("{called} plays next")
                    } else {
                        BUSY.into()
                    }
                }
                None => format!("Which account?\n{}", listed(all.iter().map(|one| &*one.2))),
            }
        }
    };
    (text, None)
}

/// Whether an account may play at this time.
fn plays_now(store: &Store, account: &Account) -> bool {
    let settings = store.settings();
    let config = settings.config(&account.config);
    config.is_some_and(|config| config.starts_in(second_of_week()) == 0)
}

/// All accounts, with their devices and what they're called.
fn accounts(devices: &Devices) -> Vec<(&str, &Account, String)> {
    let of = |device: &'_ (String, Setup)| {
        let names = device.1.accounts.iter().enumerate();
        let names = names.map(|(i, account)| match device.1.accounts.len() {
            1 if account.name.is_none() => name(device).to_string(),
            _ => format!("{}, {}", name(device), called(account, i)),
        });
        names.collect::<Vec<_>>()
    };
    let all = devices.iter().flat_map(|device| {
        let accounts = device.1.accounts.iter().zip(of(device));
        accounts.map(|(account, called)| (device.0.as_str(), account, called))
    });
    all.collect()
}

fn listed<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let lines = names
        .enumerate()
        .map(|(i, name)| format!("{}. {name}", i + 1));
    lines.collect::<Vec<_>>().join("\n")
}

fn which(devices: &Devices) -> String {
    if devices.is_empty() {
        return "No devices".into();
    }
    format!("Which device?\n{}", listed(devices.iter().map(name)))
}

fn status(devices: &Devices, fleet: &Fleet) -> String {
    if devices.is_empty() {
        return "No devices".into();
    }
    let mut bots = fleet.bots();
    let lines = devices.iter().enumerate().map(|(i, device)| {
        let bot = bots.remove(&device.0).unwrap_or_default();
        let state = match (&bot.problem, bot.state) {
            (Some(problem), _) => problem.clone(),
            (None, State::Stopped) => "stopped".into(),
            (None, State::Resting) => "away".into(),
            (None, State::Paused) => "paused".into(),
            (None, _) => "playing".into(),
        };
        let playing = device.1.accounts.iter().enumerate();
        let playing = playing.filter(|(_, account)| Some(&account.id) == bot.account.as_ref());
        let whose: Vec<String> = playing.map(|(i, account)| called(account, i)).collect();
        let loot = bot.stored.map(|has| {
            let dark = has.dark_elixir.map(|dark| format!(", {dark} dark"));
            format!(
                "\n{} gold, {} elixir{}",
                has.gold,
                has.elixir,
                dark.unwrap_or_default()
            )
        });
        let whose = whose
            .first()
            .map(|one| format!(" ({one})"))
            .unwrap_or_default();
        format!(
            "{}. {}: {state}{whose}{}",
            i + 1,
            name(device),
            loot.unwrap_or_default()
        )
    });
    lines.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_someone_wants() {
        assert_eq!(Wish::read("/Stop@my_bot 2"), Some(Wish::Stop(Some(2))));
        assert_eq!(Wish::read("/what"), Some(Wish::Help));
        assert_eq!(Wish::read("hello"), None);
    }

    #[test]
    fn one_of_several_needs_its_number() {
        assert_eq!(choose(&["a"], None), Some(&"a"));
        assert_eq!(choose(&["a", "b"], None), None);
        assert_eq!(choose(&["a", "b"], Some(2)), Some(&"b"));
        assert_eq!(choose(&["a", "b"], Some(0)), None);
        assert_eq!(choose(&["a"], Some(3)), None);
    }
}
