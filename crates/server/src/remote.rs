//! Answers what the user writes to their Telegram bot, if they allow that. Only the chat that gets
//! the alerts is listened to, whoever else finds the bot gets no answer.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tracing::warn;

use crate::alerts::{Alerts, Target, send, send_with};
use crate::api::State;
use crate::fleet::{Fleet, picture};
use crate::store::{Account, Setup, Store};

/// How long Telegram waits for news before it answers, in seconds.
const POLL: u64 = 25;
/// How long until it's tried again after an error, or looked whether it's allowed now.
const AGAIN: Duration = Duration::from_secs(10);

const HELP: &str = "/status\n/picture\n/start\n/stop\n/next\n\nWith several devices or accounts add the number from /status, like /stop 2";

const BUSY: &str = "The device is busy, try again in a moment";

/// What someone wants, and the number after it.
#[derive(Debug, PartialEq, Eq)]
enum Wish {
    Status,
    Picture(Option<usize>),
    Start(Option<usize>),
    Stop(Option<usize>),
    /// Plays an account next.
    Next(Option<usize>),
    Help,
}

impl Wish {
    fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        // In groups it's followed by the bot's name.
        let first = words.next()?.strip_prefix('/')?;
        let word = first.split('@').next()?.to_lowercase();
        let number = words.next().and_then(|word| word.parse().ok());
        Some(match word.as_str() {
            "status" => Self::Status,
            "picture" => Self::Picture(number),
            "start" => Self::Start(number),
            "stop" => Self::Stop(number),
            "next" => Self::Next(number),
            _ => Self::Help,
        })
    }
}

/// What the user's chat wrote, and the number of the last update, to ask for later ones.
fn read(answer: &Value, chat: &str) -> (Option<i64>, Vec<Wish>) {
    let updates = answer["result"].as_array().map_or(&[][..], Vec::as_slice);
    let last = updates
        .iter()
        .filter_map(|one| one["update_id"].as_i64())
        .max();
    let wish = |update: &Value| {
        let message = &update["message"];
        let from = message["chat"]["id"].as_i64()?.to_string();
        let private = message["chat"]["type"] == "private";
        (private && from == chat).then(|| Wish::read(message["text"].as_str()?))?
    };
    (last, updates.iter().filter_map(wish).collect())
}

/// Asks for as long as the server runs.
pub async fn listen(alerts: Arc<Alerts>, fleet: Arc<Fleet>, store: Arc<Store>) {
    // For which bot, and what was read already.
    let mut known: Option<(String, i64)> = None;
    loop {
        let Some((token, chat)) = alerts.remote() else {
            known = None;
            tokio::time::sleep(AGAIN).await;
            continue;
        };
        let last = known
            .as_ref()
            .filter(|(of, _)| *of == token)
            .map(|(_, last)| *last);
        // What was written before it listened doesn't count any more.
        let (offset, wait) = last.map_or((-1, 0), |last| (last + 1, POLL));
        let Some(answer) = ask(&token, offset, wait).await else {
            tokio::time::sleep(AGAIN).await;
            continue;
        };
        let (newest, wishes) = read(&answer, &chat);
        known = Some((token.clone(), newest.or(last).unwrap_or(0)));
        if last.is_none() {
            continue;
        }
        // It may have been switched off while it waited.
        if alerts.remote() != Some((token.clone(), chat.clone())) {
            continue;
        }
        for wish in wishes {
            let target = Target::Telegram {
                token: token.clone(),
                chat: chat.clone(),
            };
            let sent = match fulfill(wish, &fleet, &store).await {
                (text, Some(picture)) => send_with(target, text, picture).await,
                (text, None) => send(target, text).await,
            };
            if let Err(e) = sent {
                warn!("An answer wasn't sent: {e}");
            }
        }
    }
}

/// `None` if Telegram can't be reached or doesn't like it.
async fn ask(token: &str, offset: i64, wait: u64) -> Option<Value> {
    let url = format!("https://api.telegram.org/bot{token}/getUpdates");
    let body = json!({ "offset": offset, "timeout": wait, "allowed_updates": ["message"] });
    let get = move || {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(wait + 15)))
            .max_redirects(0)
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let answer = agent.post(&url).header("content-type", "application/json");
        let mut answer = answer.send(body.to_string()).ok()?;
        serde_json::from_str(&answer.body_mut().read_to_string().ok()?).ok()
    };
    tokio::task::spawn_blocking(get).await.ok()?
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
                fleet.stop(&device.0);
                format!("Stopping {}", name(device))
            }
            None => which(&devices),
        },
        Wish::Next(number) => {
            let all = accounts(&devices);
            match choose(&all, number) {
                Some((_, account, _)) if !account.on => "This account is off".into(),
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
            (None, State::Resting) => "paused".into(),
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
    fn only_the_users_chat_counts() {
        let from = |id: i64, chat: i64, text: &str| {
            let chat = json!({ "id": chat, "type": "private" });
            json!({ "update_id": id, "message": { "chat": chat, "text": text } })
        };
        let answer = json!({ "ok": true, "result": [
            from(5, 7, "/status"),
            from(6, 8, "/stop"),
            from(7, 7, "/Stop@my_bot 2"),
            from(8, 7, "hello"),
            { "update_id": 9, "message": { "chat": { "id": 7, "type": "private" } } },
            { "update_id": 4, "message": { "text": "/stop", "chat": { "id": 7, "type": "group" } } },
        ] });
        let (last, wishes) = read(&answer, "7");
        assert_eq!(last, Some(9));
        assert_eq!(wishes, [Wish::Status, Wish::Stop(Some(2))]);
        assert_eq!(
            read(&json!({ "ok": true, "result": [] }), "7"),
            (None, vec![])
        );
        assert_eq!(Wish::read("/what"), Some(Wish::Help));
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
