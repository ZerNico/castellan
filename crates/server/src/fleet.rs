//! The devices, and the bots that play on them.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use coc_bot::player::{self, Player};
use coc_bot::report::Event as Report;
use coc_device::{Device, Server as Adb};
use coc_game::Frame;
use tokio::sync::{Notify, broadcast};

use crate::api::{Bot, Event, Line, State, Stats};
use crate::store::{Account, Setup, Store, read_picture};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How many lines of log are kept for each device.
const LINES: usize = 300;
/// How long to wait before playing on after something went wrong.
const RETRY: Duration = Duration::from_secs(15);

pub struct Fleet {
    adb: Adb,
    data: PathBuf,
    store: Arc<Store>,
    shared: Arc<Shared>,
}

/// What the bots' threads write to.
struct Shared {
    bots: Mutex<BTreeMap<String, Entry>>,
    events: broadcast::Sender<Event>,
}

#[derive(Default)]
struct Entry {
    bot: Bot,
    log: VecDeque<Line>,
    /// Stops the running bot.
    stop: Option<Arc<Notify>>,
}

impl Fleet {
    pub fn new(adb: Adb, data: PathBuf, store: Arc<Store>) -> Self {
        let shared = Shared {
            bots: Mutex::default(),
            events: broadcast::Sender::new(256),
        };
        Self {
            adb,
            data,
            store,
            shared: Arc::new(shared),
        }
    }

    pub fn adb(&self) -> &Adb {
        &self.adb
    }

    /// A device to look at and touch.
    pub async fn device(&self, serial: &str) -> Result<Device, coc_device::Error> {
        let device = Device::open(self.adb.clone(), serial).await?;
        // Without it there's still a picture.
        if let Err(e) = player::prepare_touch(&device, &self.data).await {
            self.note(serial, format!("No touches: {e}"));
        }
        Ok(device)
    }

    pub fn note(&self, serial: &str, text: String) {
        self.shared.log(serial, text);
    }

    pub fn events(&self) -> broadcast::Receiver<Event> {
        self.shared.events.subscribe()
    }

    /// Every device that was ever started, by its serial.
    pub fn bots(&self) -> BTreeMap<String, Bot> {
        let bots = self.shared.lock();
        let bots = bots
            .iter()
            .map(|(serial, e)| (serial.clone(), e.bot.clone()));
        bots.collect()
    }

    pub fn log(&self, serial: &str) -> Vec<Line> {
        let bots = self.shared.lock();
        let log = bots.get(serial).map(|e| e.log.iter().cloned().collect());
        log.unwrap_or_default()
    }

    /// Starts a bot, unless there's one already.
    pub fn start(&self, serial: &str) {
        let Some(stop) = self.claim(serial, State::Starting) else {
            return;
        };
        let (shared, serial) = (self.shared.clone(), serial.to_string());
        let (adb, data, store) = (self.adb.clone(), self.data.clone(), self.store.clone());
        let runtime = tokio::runtime::Handle::current();
        // It has a thread of its own, because it calculates a lot in between.
        std::thread::spawn(move || {
            let _stopped = Stopped(shared.clone(), serial.clone());
            runtime.block_on(async {
                tokio::select! {
                    () = stop.notified() => {}
                    () = keep_playing(adb, &serial, &data, &store, &shared) => {}
                }
            });
        });
    }

    /// Looks up which accounts are signed in on a device, and adds new ones to
    /// its setup. `false` if the bot is busy there.
    pub async fn find_accounts(&self, serial: &str) -> Result<bool, Error> {
        let Some(stop) = self.claim(serial, State::Looking) else {
            return Ok(false);
        };
        let _stopped = Stopped(self.shared.clone(), serial.into());
        let find = async {
            let report = reporter(&self.shared, serial);
            let mut player = Player::open(self.adb.clone(), serial, &self.data, report).await?;
            player.accounts().await
        };
        let pictures = tokio::select! {
            () = stop.notified() => return Err("stopped".into()),
            pictures = find => pictures?,
        };
        let added = self.store.add_accounts(serial, &pictures);
        added.map_err(|e| format!("{e:?}"))?;
        Ok(true)
    }

    /// Takes a device for something, unless it's taken. What stops it again.
    fn claim(&self, serial: &str, state: State) -> Option<Arc<Notify>> {
        let stop = Arc::new(Notify::new());
        self.shared.change(serial, |entry| {
            if entry.stop.is_some() {
                return None;
            }
            entry.stop = Some(stop.clone());
            entry.bot.state = state;
            entry.bot.problem = None;
            Some(stop)
        })
    }

    /// Stops a bot as soon as it waits for something, within a second or two.
    /// The game stays as it is.
    pub fn stop(&self, serial: &str) {
        let stop = self.shared.lock().get(serial).and_then(|e| e.stop.clone());
        if let Some(stop) = stop {
            stop.notify_one();
        }
    }
}

/// Marks a bot as stopped however it ends.
struct Stopped(Arc<Shared>, String);

impl Drop for Stopped {
    fn drop(&mut self) {
        self.0.change(&self.1, |entry| {
            entry.stop = None;
            entry.bot.state = State::Stopped;
            entry.bot.doing = None;
            entry.bot.account = None;
            if std::thread::panicking() {
                entry.bot.problem = Some("The bot crashed".into());
            }
        });
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Entry>> {
        self.bots.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Changes a bot and tells everyone.
    fn change<T>(&self, serial: &str, change: impl FnOnce(&mut Entry) -> T) -> T {
        let mut bots = self.lock();
        let entry = bots.entry(serial.into()).or_default();
        let out = change(entry);
        let (serial, bot) = (serial.into(), entry.bot.clone());
        // Sent while it's locked, so the order is right. Nobody may listen.
        let _ = self.events.send(Event::Bot { serial, bot });
        out
    }

    fn log(&self, serial: &str, text: String) {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let at = since.unwrap_or_default().as_millis() as u64;
        let line = Line { at, text };
        let mut bots = self.lock();
        let log = &mut bots.entry(serial.into()).or_default().log;
        if log.len() == LINES {
            log.pop_front();
        }
        log.push_back(line.clone());
        let serial = serial.into();
        let _ = self.events.send(Event::Log { serial, line });
    }

    fn report(&self, serial: &str, event: Report) {
        match event {
            Report::Doing(doing) => self.change(serial, |entry| {
                if entry.bot.state != State::Looking {
                    entry.bot.state = State::Playing;
                }
                entry.bot.doing = Some(doing);
                entry.bot.problem = None;
            }),
            Report::Attacked(loot) => self.change(serial, |entry| {
                let Stats {
                    attacks,
                    gold,
                    elixir,
                } = &mut entry.bot.stats;
                *attacks += 1;
                *gold += u64::from(loot.gold);
                *elixir += u64::from(loot.elixir);
            }),
            Report::Log(text) => self.log(serial, text),
        }
    }
}

fn reporter(shared: &Arc<Shared>, serial: &str) -> Box<dyn Fn(Report) + Send> {
    let (shared, serial) = (shared.clone(), serial.to_string());
    Box::new(move |event| shared.report(&serial, event))
}

/// Plays until it's dropped, and tries again if something goes wrong.
async fn keep_playing(adb: Adb, serial: &str, data: &Path, store: &Store, shared: &Arc<Shared>) {
    loop {
        let problem = match play(adb.clone(), serial, data, store, shared).await {
            Ok(never) => match never {},
            Err(problem) => problem.to_string(),
        };
        shared.log(serial, format!("Problem: {problem}"));
        shared.change(serial, |entry| {
            entry.bot.state = State::Waiting;
            entry.bot.doing = None;
            entry.bot.account = None;
            entry.bot.problem = Some(problem);
        });
        tokio::time::sleep(RETRY).await;
    }
}

async fn play(
    adb: Adb,
    serial: &str,
    data: &Path,
    store: &Store,
    shared: &Arc<Shared>,
) -> Result<std::convert::Infallible, Error> {
    let mut player = Player::open(adb, serial, data, reporter(shared, serial)).await?;
    // Whose turn it is and since when. It isn't known which village is open.
    let mut turn: Option<(String, Instant)> = None;
    loop {
        // Changes count from the next round on.
        let settings = store.settings();
        let setup = settings.setup(serial);
        let current = turn
            .as_ref()
            .map(|(id, since)| (id.as_str(), since.elapsed()));
        let account = next_account(&setup, current)?;
        if let Some(account) = account
            && current.is_none_or(|(id, _)| id != account.id)
        {
            let picture: Frame = read_picture(&store.picture_file(&account.id))?;
            player.switch_to(&picture).await?;
            shared.change(serial, |entry| entry.bot.account = Some(account.id.clone()));
        }
        if let Some(account) = account
            && current.is_none_or(|(id, since)| id != account.id || since > turn_length(&setup))
        {
            turn = Some((account.id.clone(), Instant::now()));
        }
        let own = account.and_then(|account| account.config.as_ref());
        let config = settings.config(own.or(setup.config.as_ref()));
        player.chores(config).await?;
        player.attack(config).await?;
    }
}

fn turn_length(setup: &Setup) -> Duration {
    Duration::from_secs(u64::from(setup.minutes) * 60)
}

/// Whose turn it is, after who played and for how long. `None` plays the
/// village that's open, which is only right if no accounts are known: otherwise
/// it could be one the user doesn't want played.
fn next_account<'a>(
    setup: &'a Setup,
    current: Option<(&str, Duration)>,
) -> Result<Option<&'a Account>, Error> {
    if setup.accounts.is_empty() {
        return Ok(None);
    }
    let at = current.and_then(|(id, _)| setup.accounts.iter().position(|a| a.id == id));
    let goes_on = current.is_some_and(|(_, played)| played < turn_length(setup));
    if let Some(account) = at.map(|at| &setup.accounts[at])
        && account.on
        && goes_on
    {
        return Ok(Some(account));
    }
    // The next one after it that's on, which can be the same again.
    let after = at.map_or(0, |at| at + 1);
    let (before, rest) = setup.accounts.split_at(after);
    let next = rest.iter().chain(before).find(|account| account.on);
    next.map(Some)
        .ok_or_else(|| "No account is switched on".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_take_turns() {
        let account = |id: &str, on| Account {
            id: id.into(),
            on,
            config: None,
        };
        let mut setup = Setup {
            accounts: vec![account("a", true), account("b", false), account("c", true)],
            minutes: 10,
            config: None,
        };
        let next = |setup: &Setup, current: Option<(&str, u64)>| {
            let current = current.map(|(id, minutes)| (id, Duration::from_secs(minutes * 60)));
            let next = next_account(setup, current);
            next.map(|a| a.map(|a| a.id.clone()))
                .map_err(|e| e.to_string())
        };
        let is = |id: &str| Ok(Some(id.to_string()));
        assert_eq!(next(&setup, None), is("a"));
        assert_eq!(next(&setup, Some(("a", 9))), is("a"));
        assert_eq!(next(&setup, Some(("a", 10))), is("c"));
        assert_eq!(next(&setup, Some(("c", 10))), is("a"));
        // Switched off in the middle of its turn, or gone.
        assert_eq!(next(&setup, Some(("b", 1))), is("c"));
        assert_eq!(next(&setup, Some(("x", 1))), is("a"));
        setup.accounts[2].on = false;
        assert_eq!(next(&setup, Some(("a", 99))), is("a"));
        // Never a village nobody chose.
        setup.accounts[0].on = false;
        assert!(next(&setup, None).is_err());
        setup.accounts.clear();
        assert_eq!(next(&setup, None), Ok(None));
    }
}
