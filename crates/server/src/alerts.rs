//! Tells the user on their phone when a bot is stuck, and how a day went.
//!
//! Where to is a secret: whoever knows it can write there. It's saved in a file
//! of its own, and the API never sends it back.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::Timelike;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::watch;
use tokio::task::JoinSet;
use utoipa::ToSchema;

use crate::api::{Event, State};
use crate::discord;
use crate::fleet::{Fleet, now, picture};
use crate::history::{Attack, History};
use crate::store::{Store, write_secret};
use coc_bot::report::{Doing, Village};
use tracing::warn;

/// How long a bot has to be stuck. Most problems go away by themselves.
const STUCK: Duration = Duration::from_secs(5 * 60);
/// It also has to go wrong so often in a row, with less than this in between.
const TIMES: u32 = 3;
const QUIET: Duration = Duration::from_secs(30 * 60);
/// How often to check whether something is due.
const CHECK: Duration = Duration::from_secs(20);
const DAY: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Discord {
        /// The address of a channel's webhook.
        webhook: String,
    },
    Telegram {
        /// The bot's token from @BotFather.
        token: String,
        chat: String,
    },
    /// A bot of the user's own, which writes to them directly.
    DiscordBot {
        /// The bot's token from the developer portal.
        token: String,
        /// The user's own ID.
        user: String,
    },
    Ntfy {
        /// A topic's address, like `https://ntfy.sh/my-topic`.
        url: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Discord,
    DiscordBot,
    Telegram,
    Ntfy,
}

/// When to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct When {
    /// If a bot is stuck, and when it plays again.
    pub problems: bool,
    /// Once a limit is reached.
    pub limits: bool,
    /// The day's loot, at this minute after midnight.
    #[schema(required, maximum = 1439)]
    pub summary: Option<u32>,
}

impl Default for When {
    fn default() -> Self {
        Self {
            problems: true,
            limits: false,
            summary: None,
        }
    }
}

/// Somewhere alerts go, without its secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Connected {
    pub id: String,
    /// What the user calls it.
    pub name: String,
    pub kind: Kind,
    /// Whether bots can be started and stopped from there. `None` if that's not possible.
    #[schema(required)]
    pub remote: Option<bool>,
}

/// What the API tells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Shown {
    /// All of them get every alert.
    pub targets: Vec<Connected>,
    pub when: When,
}

/// What the user can change about one that's connected.
#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[schema(min_length = 1, max_length = 40)]
    pub name: String,
    pub remote: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Connection {
    id: String,
    name: String,
    target: Target,
    #[serde(default)]
    remote: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Kept {
    targets: Vec<Connection>,
    when: When,
}

/// How it was saved up to version 0.2, when there could only be one.
#[derive(Deserialize)]
struct Older {
    target: Option<Target>,
    #[serde(default)]
    when: serde_json::Map<String, serde_json::Value>,
}

impl Older {
    fn into_kept(mut self) -> serde_json::Result<Kept> {
        let remote = self.when.remove("remote") == Some(true.into());
        let when = serde_json::from_value(self.when.into())?;
        let target = self.target.into_iter();
        let targets = target.map(|target| Connection {
            id: "first".into(),
            name: target.kind().title().into(),
            target,
            remote,
        });
        let targets = targets.collect();
        Ok(Kept { targets, when })
    }
}

/// A bot of a chat service, and who may tell it what to do.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Remote {
    pub kind: Service,
    pub token: String,
    /// Telegram's chats or Discord's users.
    pub who: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Service {
    Telegram,
    Discord,
}

pub struct Alerts {
    file: PathBuf,
    kept: Mutex<Kept>,
    /// Hears of every change.
    changed: watch::Sender<()>,
}

impl Alerts {
    pub fn open(file: PathBuf) -> io::Result<Self> {
        let kept = match std::fs::read(&file) {
            Ok(text) => {
                let kept: serde_json::Value = serde_json::from_slice(&text)?;
                if kept.get("target").is_some() {
                    serde_json::from_value::<Older>(kept)?.into_kept()?
                } else {
                    serde_json::from_value(kept)?
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Kept::default(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            file,
            kept: Mutex::new(kept),
            changed: watch::Sender::new(()),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn shown(&self) -> Shown {
        let kept = self.lock();
        let shown = |one: &Connection| Connected {
            id: one.id.clone(),
            name: one.name.clone(),
            kind: one.target.kind(),
            remote: one.target.remote().map(|_| one.remote),
        };
        Shown {
            targets: kept.targets.iter().map(shown).collect(),
            when: kept.when,
        }
    }

    pub fn changes(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    /// The bots that listen, and to whom. Each only once: two that ask the same service with the
    /// same token would take each other's messages.
    pub fn remotes(&self) -> Vec<Remote> {
        let kept = self.lock();
        let mut all: Vec<Remote> = Vec::new();
        let allowed = kept.targets.iter().filter(|one| one.remote);
        for (kind, token, who) in allowed.filter_map(|one| one.target.remote()) {
            let same = |one: &&mut Remote| one.kind == kind && one.token == token;
            match all.iter_mut().find(same) {
                Some(one) => one.who.push(who.into()),
                None => all.push(Remote {
                    kind,
                    token: token.into(),
                    who: vec![who.into()],
                }),
            }
        }
        all
    }

    pub fn set_when(&self, when: When) -> io::Result<()> {
        self.change(|kept| kept.when = when)
    }

    /// Adds one, called by its service and a number if there's another one already.
    pub fn connect(&self, target: Target, id: String) -> io::Result<()> {
        self.change(|kept| {
            let title = target.kind().title();
            let is_taken = |name: &String| kept.targets.iter().any(|one| one.name == *name);
            let mut names = (2..).map(|count| format!("{title} {count}"));
            let first = Some(title.to_string()).filter(|name| !is_taken(name));
            let name = first.or_else(|| names.find(|name| !is_taken(name)));
            kept.targets.push(Connection {
                id,
                name: name.unwrap_or_default(),
                target,
                remote: false,
            });
        })
    }

    /// `false` if there's no such one.
    pub fn set(&self, id: &str, Change { name, remote }: Change) -> io::Result<bool> {
        let mut found = false;
        self.change(|kept| {
            if let Some(one) = kept.targets.iter_mut().find(|one| one.id == id) {
                one.remote = remote && one.target.remote().is_some();
                one.name = name;
                found = true;
            }
        })?;
        Ok(found)
    }

    pub fn disconnect(&self, id: &str) -> io::Result<()> {
        self.change(|kept| kept.targets.retain(|one| one.id != id))
    }

    fn change(&self, change: impl FnOnce(&mut Kept)) -> io::Result<()> {
        let mut current = self.lock();
        let mut kept = current.clone();
        change(&mut kept);
        write_secret(&self.file, &serde_json::to_vec_pretty(&kept)?)?;
        *current = kept;
        drop(current);
        self.changed.send_replace(());
        Ok(())
    }

    /// Writes to all that are connected, at once: one that can't be reached doesn't hold up the
    /// others. Nothing depends on it, so if it doesn't work that's only noted.
    async fn tell(&self, text: String, picture: Option<Vec<u8>>) {
        let targets = self.lock().targets.clone();
        let mut sent = JoinSet::new();
        for Connection { name, target, .. } in targets {
            let (text, picture) = (text.clone(), picture.clone());
            sent.spawn(async move {
                let sent = match picture {
                    Some(picture) => send_with(target, text, picture).await,
                    None => send(target, text).await,
                };
                if let Err(e) = sent {
                    warn!("An alert to {name} wasn't sent: {e}");
                }
            });
        }
        sent.join_all().await;
    }
}

impl Kind {
    fn title(self) -> &'static str {
        match self {
            Self::Discord | Self::DiscordBot => "Discord",
            Self::Telegram => "Telegram",
            Self::Ntfy => "ntfy",
        }
    }
}

impl Target {
    fn kind(&self) -> Kind {
        match self {
            Self::Discord { .. } => Kind::Discord,
            Self::DiscordBot { .. } => Kind::DiscordBot,
            Self::Telegram { .. } => Kind::Telegram,
            Self::Ntfy { .. } => Kind::Ntfy,
        }
    }

    /// The bot that can listen, and to whom. Only to one person: in a group anyone could tell it
    /// what to do.
    fn remote(&self) -> Option<(Service, &str, &str)> {
        match self {
            // Groups have negative numbers, and channels names.
            Self::Telegram { token, chat } if chat.parse::<u64>().is_ok() => {
                Some((Service::Telegram, token, chat))
            }
            Self::DiscordBot { token, user } => Some((Service::Discord, token, user)),
            _ => None,
        }
    }

    /// Where to post and what, as JSON or plain text.
    fn request(&self, text: &str) -> Result<Request, &'static str> {
        const JSON: &str = "application/json";
        let url = self.url("sendMessage")?;
        Ok(match self {
            Self::Discord { .. } => Request::new(url, JSON, quiet(text).to_string()),
            Self::Telegram { chat, .. } => {
                let body = serde_json::json!({ "chat_id": chat, "text": text });
                Request::new(url, JSON, body.to_string())
            }
            Self::Ntfy { .. } => Request::new(url, "text/plain; charset=utf-8", text),
            Self::DiscordBot { .. } => return Err(NOT_POSTED),
        })
    }

    /// The same with a picture as PNG.
    fn request_with(&self, text: &str, picture: &[u8]) -> Result<Request, &'static str> {
        let url = self.url("sendPhoto")?;
        Ok(match self {
            Self::Discord { .. } => {
                let fields = [("payload_json", quiet(text).to_string())];
                form(url, &fields, "files[0]", picture)
            }
            Self::Telegram { chat, .. } => {
                let fields = [("chat_id", chat.clone()), ("caption", text.into())];
                form(url, &fields, "photo", picture)
            }
            // The picture is all of the body there, and the text part of the address.
            Self::Ntfy { .. } => {
                let and = if url.contains('?') { '&' } else { '?' };
                let url = format!("{url}{and}filename=screen.png&message={}", escaped(text));
                Request::new(url, "image/png", picture)
            }
            Self::DiscordBot { .. } => return Err(NOT_POSTED),
        })
    }

    /// Where to post, checked so it can't be somewhere else. `method` is Telegram's.
    fn url(&self, method: &str) -> Result<String, &'static str> {
        match self {
            Self::Discord { webhook } => {
                let known = ["https://discord.com/api/", "https://discordapp.com/api/"];
                if !known.iter().any(|start| webhook.starts_with(start)) {
                    return Err("That isn't a Discord webhook");
                }
                Ok(webhook.clone())
            }
            Self::Telegram { token, .. } => {
                let odd = |c: char| !c.is_ascii_alphanumeric() && !":_-".contains(c);
                if token.is_empty() || token.contains(odd) {
                    return Err("That isn't a Telegram token");
                }
                Ok(format!("https://api.telegram.org/bot{token}/{method}"))
            }
            Self::Ntfy { url } => {
                if !url.starts_with("https://") && !url.starts_with("http://") {
                    return Err("That isn't an address");
                }
                Ok(url.clone())
            }
            Self::DiscordBot { .. } => Err(NOT_POSTED),
        }
    }
}

/// `discord` writes there, which takes more than one request.
const NOT_POSTED: &str = "That needs a bot";

struct Request {
    url: String,
    kind: String,
    body: Vec<u8>,
}

impl Request {
    fn new(url: String, kind: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            url,
            kind: kind.into(),
            body: body.into(),
        }
    }
}

/// A message for Discord. Names in the text shouldn't call anyone.
pub(crate) fn quiet(text: &str) -> serde_json::Value {
    serde_json::json!({ "content": text, "allowed_mentions": { "parse": [] } })
}

fn form(url: String, fields: &[(&str, String)], name: &str, picture: &[u8]) -> Request {
    let (kind, body) = parts(fields, name, picture);
    Request::new(url, &kind, body)
}

/// The type and body of a form with some fields and a picture.
pub(crate) fn parts(fields: &[(&str, String)], name: &str, picture: &[u8]) -> (String, Vec<u8>) {
    const EDGE: &str = "castellan-5f0c1d7e9ab34c62";
    let mut body = Vec::new();
    for (name, value) in fields {
        let part = format!(
            "--{EDGE}\r\ncontent-disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
        body.extend(part.into_bytes());
    }
    let head = format!(
        "--{EDGE}\r\ncontent-disposition: form-data; name=\"{name}\"; filename=\"screen.png\"\r\n\
         content-type: image/png\r\n\r\n"
    );
    body.extend(head.into_bytes());
    body.extend(picture);
    body.extend(format!("\r\n--{EDGE}--\r\n").into_bytes());
    (format!("multipart/form-data; boundary={EDGE}"), body)
}

/// A text as part of an address.
fn escaped(text: &str) -> String {
    let one = |byte: u8| match byte {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
            char::from(byte).to_string()
        }
        _ => format!("%{byte:02X}"),
    };
    text.bytes().map(one).collect()
}

/// Writes a message. Errors never have the address in them.
pub async fn send(target: Target, text: String) -> Result<(), String> {
    if let Target::DiscordBot { token, user } = target {
        return discord::write(token, user, text, None).await;
    }
    post(target.request(&text)?).await
}

/// The same with a picture, or without if that isn't taken.
pub async fn send_with(target: Target, text: String, picture: Vec<u8>) -> Result<(), String> {
    if let Target::DiscordBot { token, user } = target {
        return discord::write(token, user, text, Some(picture)).await;
    }
    if post(target.request_with(&text, &picture)?).await.is_ok() {
        return Ok(());
    }
    send(target, text).await
}

async fn post(Request { url, kind, body }: Request) -> Result<(), String> {
    let post = move || {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .max_redirects(0)
            .build();
        let agent = ureq::Agent::new_with_config(config);
        match agent.post(&url).header("content-type", &kind).send(&body) {
            Ok(answer) if answer.status().is_success() => Ok(()),
            Ok(answer) => Err(format!("It answered {}", answer.status().as_u16())),
            Err(ureq::Error::StatusCode(code)) => Err(format!("It answered {code}")),
            Err(_) => Err("It can't be reached".into()),
        }
    };
    let done = tokio::task::spawn_blocking(post).await;
    done.map_err(|_| "It can't be reached".to_string())?
}

/// Follows all bots for as long as the server runs.
pub async fn watch(
    alerts: Arc<Alerts>,
    fleet: Arc<Fleet>,
    history: Arc<History>,
    store: Arc<Store>,
) {
    let mut events = fleet.events();
    let mut check = tokio::time::interval(CHECK);
    let mut stuck = Stuck::default();
    let mut summed = minute_of_day();
    loop {
        tokio::select! {
            event = events.recv() => match event {
                Ok(event) => {
                    let when = alerts.shown().when;
                    let news = match &event {
                        Event::Limit { serial, text } => Some(News::new(serial, text))
                            .filter(|_| when.limits),
                        Event::Trouble { serial, text } => {
                            Some(News::new(serial, text)).filter(|_| when.problems)
                        }
                        _ => stuck.follow(&event, Instant::now()).filter(|_| when.problems),
                    };
                    if let Some(news) = news {
                        let picture = picture(&fleet, &news.serial).await;
                        alerts.tell(news.text(&store), picture).await;
                    }
                }
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return,
            },
            _ = check.tick() => {
                let when = alerts.shown().when;
                for news in stuck.due() {
                    if when.problems {
                        let picture = picture(&fleet, &news.serial).await;
                        alerts.tell(news.text(&store), picture).await;
                    }
                }
                let minute = minute_of_day();
                if when.summary.is_some_and(|at| passed(summed, minute, at)) {
                    alerts.tell(summary(&history, now()), None).await;
                }
                summed = minute;
            }
        }
    }
}

/// Something about a device.
#[derive(Debug, PartialEq, Eq)]
struct News {
    serial: String,
    what: String,
}

impl News {
    fn new(serial: &str, what: impl Into<String>) -> Self {
        Self {
            serial: serial.into(),
            what: what.into(),
        }
    }

    /// With what the user calls the device.
    fn text(&self, store: &Store) -> String {
        let name = store.settings().setup(&self.serial).name;
        format!("{}: {}", name.as_ref().unwrap_or(&self.serial), self.what)
    }
}

fn minute_of_day() -> u32 {
    chrono::Local::now().num_seconds_from_midnight() / 60
}

/// Whether the clock went past `at` between two minutes of the day.
fn passed(before: u32, now: u32, at: u32) -> bool {
    if before <= now {
        before < at && at <= now
    } else {
        at > before || at <= now
    }
}

fn summary(history: &History, now: u64) -> String {
    let attacks = history.recent();
    let today: Vec<_> = attacks.iter().filter(|a| a.at + DAY > now).collect();
    if today.is_empty() {
        return "No attacks in the last 24 hours".into();
    }
    let (today, builder): (Vec<&Attack>, Vec<&Attack>) =
        today.into_iter().partition(|a| a.village == Village::Home);
    let gold: u64 = today.iter().map(|a| u64::from(a.gained.gold)).sum();
    let elixir: u64 = today.iter().map(|a| u64::from(a.gained.elixir)).sum();
    let dark: u64 = today
        .iter()
        .filter_map(|a| a.gained.dark_elixir)
        .map(u64::from)
        .sum();
    let mut text = format!(
        "{} {} in the last 24 hours\n{} gold\n{} elixir",
        today.len(),
        if today.len() == 1 {
            "attack"
        } else {
            "attacks"
        },
        spaced(gold),
        spaced(elixir)
    );
    if dark > 0 {
        text += &format!("\n{} dark elixir", spaced(dark));
    }
    if !builder.is_empty() {
        text += &format!("\n{} in the Builder Base", builder.len());
    }
    text
}

/// With gaps between thousands, like the game writes them.
fn spaced(number: u64) -> String {
    let digits = number.to_string();
    let parts: Vec<&str> = digits
        .as_bytes()
        .rchunks(3)
        .rev()
        .filter_map(|part| std::str::from_utf8(part).ok())
        .collect();
    parts.join(" ")
}

/// Which bots have had problems for too long. A bot that tries again looks fine
/// for a moment, so only an attack or a long quiet time ends a problem.
#[derive(Default)]
struct Stuck {
    bots: HashMap<String, Problem>,
}

struct Problem {
    text: String,
    first: Instant,
    last: Instant,
    /// How often in a row.
    times: u32,
    told: bool,
}

impl Stuck {
    /// Something to tell right away.
    fn follow(&mut self, event: &Event, now: Instant) -> Option<News> {
        match event {
            Event::Bot { serial, bot } => match (bot.state, &bot.problem) {
                (State::Waiting, Some(problem)) => {
                    let new = |problem: &String| Problem {
                        text: problem.clone(),
                        first: now,
                        last: now,
                        times: 0,
                        told: false,
                    };
                    let known = self
                        .bots
                        .entry(serial.clone())
                        .or_insert_with(|| new(problem));
                    if now - known.last > QUIET {
                        *known = new(problem);
                    }
                    (known.text, known.last) = (problem.clone(), now);
                    known.times += 1;
                    None
                }
                // It stopped by itself.
                (State::Stopped, Some(problem)) => {
                    self.bots.remove(serial);
                    Some(News::new(serial, problem))
                }
                (State::Stopped, None) => {
                    self.bots.remove(serial);
                    None
                }
                // It got through all the chores, and has nothing to attack for.
                (State::Playing, None) if bot.doing == Some(Doing::Resting) => {
                    let known = self.bots.remove(serial)?;
                    known.told.then(|| News::new(serial, "Plays again"))
                }
                _ => None,
            },
            Event::Attack { attack } => {
                let known = self.bots.remove(&attack.serial)?;
                known.told.then(|| News::new(&attack.serial, "Plays again"))
            }
            _ => None,
        }
    }

    /// Problems that have gone on for too long.
    fn due(&mut self) -> Vec<News> {
        let mut out = Vec::new();
        for (serial, problem) in &mut self.bots {
            // Trying again can take longer than that each time.
            let long = problem.last - problem.first >= STUCK;
            if !problem.told && long && problem.times >= TIMES {
                problem.told = true;
                out.push(News::new(serial, format!("Stuck, {}", problem.text)));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Bot;
    use crate::history::Loot;

    fn bot(state: State, problem: Option<&str>) -> Event {
        Event::Bot {
            serial: "phone".into(),
            bot: Bot {
                state,
                problem: problem.map(String::from),
                ..Bot::default()
            },
        }
    }

    fn attack(at: u64, gold: u32) -> Attack {
        Attack {
            at,
            serial: "phone".into(),
            account: None,
            village: Village::Home,
            offered: None,
            gained: Loot {
                gold,
                elixir: 5,
                dark_elixir: None,
            },
            damage: 50,
            seconds: 60,
        }
    }

    #[test]
    fn tells_once_when_stuck_and_when_fine_again() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut stuck = Stuck::default();
        // It tries again all the time, and looks fine in between.
        for second in (0..=300).step_by(30) {
            assert!(stuck.due().is_empty(), "{second}");
            stuck.follow(&bot(State::Waiting, Some("lost")), at(second));
            stuck.follow(&bot(State::Playing, None), at(second + 15));
        }
        assert_eq!(stuck.due(), [News::new("phone", "Stuck, lost")]);
        assert!(stuck.due().is_empty());
        let fine = Event::Attack {
            attack: attack(0, 1),
        };
        let again = News::new("phone", "Plays again");
        assert_eq!(stuck.follow(&fine, at(400)), Some(again));
        assert!(stuck.follow(&fine, at(500)).is_none());
    }

    #[test]
    fn short_problems_and_stopping_arent_news() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut stuck = Stuck::default();
        stuck.follow(&bot(State::Waiting, Some("lost")), at(0));
        // Every try can take a while, too.
        for second in [900, 1800] {
            assert!(stuck.due().is_empty());
            stuck.follow(&bot(State::Waiting, Some("lost")), at(second));
        }
        assert_eq!(stuck.due(), [News::new("phone", "Stuck, lost")]);
        let mut stuck = Stuck::default();
        stuck.follow(&bot(State::Waiting, Some("lost")), at(0));
        // Much later something else, which isn't the same problem going on.
        stuck.follow(&bot(State::Waiting, Some("lost")), at(2000));
        assert!(stuck.due().is_empty());
        assert!(stuck.follow(&bot(State::Stopped, None), at(2020)).is_none());
        let crashed = stuck.follow(&bot(State::Stopped, Some("The bot crashed")), at(2030));
        assert_eq!(crashed, Some(News::new("phone", "The bot crashed")));
    }

    #[test]
    fn the_summary_comes_once_a_day() {
        assert!(passed(599, 600, 600) && !passed(600, 600, 600) && !passed(600, 601, 600));
        assert!(passed(1439, 0, 0) && passed(1438, 1, 1439) && !passed(1439, 1, 2));
        assert_eq!(spaced(1_234_567), "1 234 567");
        assert_eq!(spaced(12), "12");
        let name = format!("coc-alerts-{}.jsonl", std::process::id());
        let file = std::env::temp_dir().join(name);
        let history = History::open(&file).unwrap();
        history.add(attack(10, 7)).unwrap();
        history.add(attack(DAY + 5, 2000)).unwrap();
        // Its gold is another one.
        let builder = Attack {
            village: Village::Builder,
            ..attack(DAY + 6, 900)
        };
        history.add(builder).unwrap();
        let text = summary(&history, DAY + 20);
        assert_eq!(
            text,
            "1 attack in the last 24 hours\n2 000 gold\n5 elixir\n1 in the Builder Base"
        );
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn several_can_be_connected() {
        let file = std::env::temp_dir().join(format!("coc-alerts-{}.json", std::process::id()));
        // From when there was only one.
        let old = r#"{ "target": { "kind": "telegram", "token": "1:a", "chat": "7" },
            "when": { "problems": false, "remote": true } }"#;
        std::fs::write(&file, old).unwrap();
        let alerts = Alerts::open(file.clone()).unwrap();
        let telegram = |chat: &str| Target::Telegram {
            token: "1:a".into(),
            chat: chat.into(),
        };
        let remote = |who: &[&str]| Remote {
            kind: Service::Telegram,
            token: "1:a".into(),
            who: who.iter().map(|who| who.to_string()).collect(),
        };
        assert!(!alerts.shown().when.problems);
        assert_eq!(alerts.remotes(), [remote(&["7"])]);
        alerts.connect(telegram("8"), "b".into()).unwrap();
        alerts.connect(telegram("-9"), "c".into()).unwrap();
        let change = |name: &str, remote| Change {
            name: name.into(),
            remote,
        };
        // In a group anyone could tell it what to do.
        assert!(alerts.set("c", change("Clan", true)).unwrap());
        assert_eq!(alerts.remotes(), [remote(&["7"])]);
        // One bot listens to all that may use it, and it's all still there later.
        assert!(alerts.set("b", change("Telegram 2", true)).unwrap());
        assert!(!alerts.set("x", change("", true)).unwrap());
        for alerts in [&alerts, &Alerts::open(file.clone()).unwrap()] {
            let shown = alerts.shown().targets.into_iter();
            let shown: Vec<_> = shown.map(|one| (one.name, one.remote)).collect();
            let all = [
                ("Telegram".to_string(), Some(true)),
                ("Telegram 2".into(), Some(true)),
                ("Clan".into(), None),
            ];
            assert_eq!(shown, all);
            assert_eq!(alerts.remotes(), [remote(&["7", "8"])]);
        }
        alerts.disconnect("first").unwrap();
        assert_eq!(alerts.remotes(), [remote(&["8"])]);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn only_goes_where_it_should() {
        let discord = |webhook: &str| Target::Discord {
            webhook: webhook.into(),
        };
        assert!(
            discord("https://discord.com/api/webhooks/1/x")
                .request("a")
                .is_ok()
        );
        assert!(discord("https://example.com/").request("a").is_err());
        let telegram = |token: &str| Target::Telegram {
            token: token.into(),
            chat: "1".into(),
        };
        let Request { url, body, .. } = telegram("12:ab_C-d").request("a \"b\"").unwrap();
        assert_eq!(url, "https://api.telegram.org/bot12:ab_C-d/sendMessage");
        assert!(
            String::from_utf8(body)
                .unwrap()
                .contains(r#""text":"a \"b\"""#)
        );
        assert!(telegram("12/../x").request("a").is_err());
        assert!(telegram("12/../x").request_with("a", b"x").is_err());
    }

    #[test]
    fn pictures_go_along() {
        let telegram = Target::Telegram {
            token: "1:a".into(),
            chat: "7".into(),
        };
        let Request { url, kind, body } = telegram.request_with("Stuck, ä", b"PNG").unwrap();
        assert_eq!(url, "https://api.telegram.org/bot1:a/sendPhoto");
        let edge = kind.strip_prefix("multipart/form-data; boundary=").unwrap();
        let body = String::from_utf8(body).unwrap();
        assert!(body.contains("name=\"caption\"\r\n\r\nStuck, ä\r\n"));
        assert!(body.contains("content-type: image/png\r\n\r\nPNG\r\n"));
        assert!(body.ends_with(&format!("--{edge}--\r\n")));
        let ntfy = Target::Ntfy {
            url: "https://ntfy.sh/x".into(),
        };
        let Request { url, body, .. } = ntfy.request_with("a: ä&b", b"PNG").unwrap();
        let wanted = "https://ntfy.sh/x?filename=screen.png&message=a%3A%20%C3%A4%26b";
        assert_eq!((url.as_str(), &body[..]), (wanted, &b"PNG"[..]));
    }

    /// Against a server of its own, which answers like ntfy.
    #[tokio::test]
    async fn sends_and_says_if_it_didnt_work() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/topic", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut all = Vec::new();
            for answer in ["200 OK", "403 Forbidden"] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut part = [0; 1024];
                while !request.ends_with(b"hello") {
                    let n = stream.read(&mut part).unwrap();
                    request.extend(&part[..n]);
                }
                let head =
                    format!("HTTP/1.1 {answer}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
                stream.write_all(head.as_bytes()).unwrap();
                all.push(String::from_utf8(request).unwrap());
            }
            all
        });
        let target = Target::Ntfy { url };
        assert_eq!(send(target.clone(), "hello".into()).await, Ok(()));
        let refused = send(target, "hello".into()).await;
        assert_eq!(refused, Err("It answered 403".into()));
        assert!(server.join().unwrap()[0].starts_with("POST /topic "));
        let nobody = Target::Ntfy {
            url: "http://127.0.0.1:1/secret".into(),
        };
        assert_eq!(
            send(nobody, "a".into()).await,
            Err("It can't be reached".into())
        );
    }
}
