//! The devices, and the bots that play on them.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use coc_bot::config::Config;
use coc_bot::player::{self, Player};
use coc_bot::report::Event as Report;
use coc_device::{Device, Server as Adb};
use tokio::sync::{Notify, broadcast, watch};

use crate::api::{Bot, Event, Line, Session, State};

/// How many lines of log are kept for each device.
const LINES: usize = 300;
/// How long to wait before playing on after something went wrong.
const RETRY: Duration = Duration::from_secs(15);

pub struct Fleet {
    adb: Adb,
    data: PathBuf,
    config: watch::Receiver<Config>,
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
    pub fn new(adb: Adb, data: PathBuf, config: watch::Receiver<Config>) -> Self {
        let shared = Shared {
            bots: Mutex::default(),
            events: broadcast::Sender::new(256),
        };
        Self {
            adb,
            data,
            config,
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
        let stop = Arc::new(Notify::new());
        let started = self.shared.change(serial, |entry| {
            let free = entry.stop.is_none();
            if free {
                entry.stop = Some(stop.clone());
                entry.bot.state = State::Starting;
                entry.bot.problem = None;
            }
            free
        });
        if !started {
            return;
        }
        let (shared, serial) = (self.shared.clone(), serial.to_string());
        let (adb, data, config) = (self.adb.clone(), self.data.clone(), self.config.clone());
        let runtime = tokio::runtime::Handle::current();
        // It has a thread of its own, because it calculates a lot in between.
        std::thread::spawn(move || {
            let stopped = Stopped(&shared, &serial);
            runtime.block_on(async {
                tokio::select! {
                    () = stop.notified() => {}
                    () = keep_playing(adb, &serial, &data, config, &shared) => {}
                }
            });
            drop(stopped);
        });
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

/// Marks a bot as stopped however its thread ends.
struct Stopped<'a>(&'a Arc<Shared>, &'a str);

impl Drop for Stopped<'_> {
    fn drop(&mut self) {
        self.0.change(self.1, |entry| {
            entry.stop = None;
            entry.bot.state = State::Stopped;
            entry.bot.doing = None;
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
                entry.bot.state = State::Playing;
                entry.bot.doing = Some(doing);
                entry.bot.problem = None;
            }),
            Report::Attacked(loot) => self.change(serial, |entry| {
                let Session {
                    attacks,
                    gold,
                    elixir,
                } = &mut entry.bot.session;
                *attacks += 1;
                *gold += u64::from(loot.gold);
                *elixir += u64::from(loot.elixir);
            }),
            Report::Log(text) => self.log(serial, text),
        }
    }
}

/// Plays until it's dropped, and tries again if something goes wrong.
async fn keep_playing(
    adb: Adb,
    serial: &str,
    data: &Path,
    config: watch::Receiver<Config>,
    shared: &Arc<Shared>,
) {
    loop {
        let problem = match play(adb.clone(), serial, data, &config, shared).await {
            Ok(never) => match never {},
            Err(problem) => problem.to_string(),
        };
        shared.log(serial, format!("Problem: {problem}"));
        shared.change(serial, |entry| {
            entry.bot.state = State::Waiting;
            entry.bot.doing = None;
            entry.bot.problem = Some(problem);
        });
        tokio::time::sleep(RETRY).await;
    }
}

async fn play(
    adb: Adb,
    serial: &str,
    data: &Path,
    config: &watch::Receiver<Config>,
    shared: &Arc<Shared>,
) -> Result<std::convert::Infallible, Box<dyn std::error::Error + Send + Sync>> {
    let report = {
        let (shared, serial) = (shared.clone(), serial.to_string());
        Box::new(move |event| shared.report(&serial, event))
    };
    let mut player = Player::open(adb, serial, data, report).await?;
    loop {
        // Changes count from the next round on.
        let now = config.borrow().clone();
        player.chores(&now).await?;
        player.attack(&now).await?;
    }
}
