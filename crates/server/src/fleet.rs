//! The devices, and the bots that play on them.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::Timelike;
use coc_bot::check::{Checked, check};
use coc_bot::known::Folders;
use coc_bot::player::{self, Player, Visits};
use coc_bot::recovery::{self, Recovery};
use coc_bot::report::Event as Report;
use coc_bot::screen::PREVIEW;
use coc_device::{Device, Emulator, NoSleep, Server as Adb, emulators};
use coc_game::Frame;
use coc_vision::resize::preview;
use tokio::sync::{Notify, broadcast};

use crate::api::{Bot, Event, Line, State};
use crate::history::{Attack, History};
use crate::revive::Reviver;
use crate::store::{Account, Setup, Store, read_picture};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How many lines of log are kept for each device.
const LINES: usize = 300;
/// How old a picture of the screen may be.
const FRESH: Duration = Duration::from_secs(10);
/// How long to wait before playing on after something went wrong.
const RETRY: Duration = Duration::from_secs(15);

pub struct Fleet {
    adb: Adb,
    folders: Folders,
    store: Arc<Store>,
    /// The user's own commands to start emulators.
    own: PathBuf,
    shared: Arc<Shared>,
}

/// What the bots' threads write to.
struct Shared {
    bots: Mutex<BTreeMap<String, Entry>>,
    events: broadcast::Sender<Event>,
    history: Arc<History>,
}

#[derive(Default)]
struct Entry {
    bot: Bot,
    log: VecDeque<Line>,
    /// Stops the running bot.
    stop: Option<Arc<Notify>>,
    /// What the screen showed last.
    picture: Option<(Instant, Frame)>,
}

impl Fleet {
    pub fn new(
        adb: Adb,
        folders: Folders,
        store: Arc<Store>,
        history: Arc<History>,
        events: broadcast::Sender<Event>,
        own: PathBuf,
    ) -> Self {
        let shared = Shared {
            bots: Mutex::default(),
            events,
            history,
        };
        Self {
            adb,
            folders,
            store,
            own,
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
        if let Err(e) = player::prepare_touch(&device, &self.folders).await {
            self.note(serial, format!("No touches: {e}"));
        }
        Ok(device)
    }

    /// What the screen shows, small. The bot looks all the time while it plays, so the
    /// device is only asked while it rests or without a bot.
    pub async fn picture(&self, serial: &str) -> Result<Frame, coc_device::Error> {
        let known = self.shared.lock().get(serial).and_then(|entry| {
            let (at, frame) = entry.picture.as_ref()?;
            (at.elapsed() < FRESH).then(|| frame.clone())
        });
        if let Some(frame) = known {
            return Ok(frame);
        }
        let device = Device::open(self.adb.clone(), serial).await?;
        let frame = preview(&device.frame().await?, PREVIEW);
        self.shared.keep(serial, frame.clone());
        Ok(frame)
    }

    /// The emulators on this computer.
    pub async fn emulators(&self) -> Result<Vec<Emulator>, coc_device::Error> {
        emulators(&self.own).await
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
        let (adb, folders, store) = (self.adb.clone(), self.folders.clone(), self.store.clone());
        let reviver = Reviver::new(self.adb.clone(), &serial, &self.own);
        let runtime = tokio::runtime::Handle::current();
        // It has a thread of its own, because it calculates a lot in between.
        std::thread::spawn(move || {
            let _stopped = Stopped(shared.clone(), serial.clone());
            runtime.block_on(async {
                let _awake = NoSleep::new();
                tokio::select! {
                    () = stop.notified() => {}
                    () = keep_playing(adb, &serial, &folders, &store, &shared, reviver) => {}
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
            let mut player = Player::open(self.adb.clone(), serial, &self.folders, report).await?;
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

    /// Looks whether a device can be played. `None` if the bot is busy there.
    pub async fn check(&self, serial: &str) -> Option<Vec<Checked>> {
        let stop = self.claim(serial, State::Looking)?;
        let _stopped = Stopped(self.shared.clone(), serial.into());
        let report = reporter(&self.shared, serial);
        tokio::select! {
            () = stop.notified() => Some(Vec::new()),
            checked = check(self.adb.clone(), serial, &self.folders, report) => Some(checked),
        }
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
            entry.bot.stored = None;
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

    fn keep(&self, serial: &str, picture: Frame) {
        self.lock().entry(serial.into()).or_default().picture = Some((Instant::now(), picture));
    }

    fn log(&self, serial: &str, text: String) {
        let line = Line { at: now(), text };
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
            Report::Stored(stored) => self.change(serial, |entry| {
                entry.bot.stored = Some(stored.into());
            }),
            Report::Attacked(attack) => {
                let account = self.lock().get(serial).and_then(|e| e.bot.account.clone());
                let attack = Attack {
                    at: now(),
                    serial: serial.into(),
                    account,
                    village: attack.village,
                    offered: attack.offered.map(Into::into),
                    gained: attack.gained.into(),
                    damage: attack.damage,
                    seconds: attack.seconds,
                };
                if let Err(e) = self.history.add(attack.clone()) {
                    self.log(serial, format!("Can't save the attack: {e}"));
                }
                let _ = self.events.send(Event::Attack { attack });
            }
            Report::Units(units) => {
                let serial = serial.into();
                let _ = self.events.send(Event::Units { serial, units });
            }
            Report::Screen(frame) => self.keep(serial, frame),
            Report::Log(text) => self.log(serial, text),
        }
    }
}

fn reporter(shared: &Arc<Shared>, serial: &str) -> Box<dyn Fn(Report) + Send> {
    let (shared, serial) = (shared.clone(), serial.to_string());
    Box::new(move |event| shared.report(&serial, event))
}

/// What's still true after an error.
#[derive(Default)]
struct Memory {
    /// Whose turn it is and since when.
    turn: Option<(String, Instant)>,
    visits: Visits,
}

/// Why there's no point in going on.
struct Over(String);

/// Plays until it's dropped or it's over, and tries again if something goes wrong.
async fn keep_playing(
    adb: Adb,
    serial: &str,
    folders: &Folders,
    store: &Store,
    shared: &Arc<Shared>,
    mut reviver: Reviver,
) {
    let mut memory = Memory::default();
    loop {
        let played = play(adb.clone(), serial, folders, store, shared, &mut memory);
        let problem = match played.await {
            Ok(Over(problem)) => {
                shared.log(serial, format!("Stopping: {problem}"));
                shared.change(serial, |entry| entry.bot.problem = Some(problem));
                return;
            }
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
        let setup = store.settings().setup(serial);
        reviver
            .revive(&setup, |text| shared.log(serial, text))
            .await;
    }
}

async fn play(
    adb: Adb,
    serial: &str,
    folders: &Folders,
    store: &Store,
    shared: &Arc<Shared>,
    Memory { turn, visits }: &mut Memory,
) -> Result<Over, Error> {
    let mut player = Player::open(adb, serial, folders, reporter(shared, serial)).await?;
    // Which account's village is open. That isn't known at first.
    let mut open: Option<String> = None;
    let mut opened = Instant::now();
    loop {
        // Changes count from the next round on.
        let settings = store.settings();
        let scripts = settings.scripts.iter();
        player.set_scripts(scripts.map(|s| (s.id.clone(), s.text.clone())).collect());
        let setup = settings.setup(serial);
        let minute = chrono::Local::now().num_seconds_from_midnight() / 60;
        let config = |account: Option<&Account>| {
            let own = account.and_then(|account| account.config.as_ref());
            settings.config(own.or(setup.config.as_ref()))
        };
        let current = turn
            .as_ref()
            .map(|(id, since)| (id.as_str(), since.elapsed()));
        let plays = |account: Option<&Account>| config(account).plays_at(minute);
        let account = match next(&setup, current, plays)? {
            Next::Rest => {
                rest(&mut player, serial, shared).await?;
                *turn = None;
                continue;
            }
            Next::Open => None,
            Next::Account(account) => Some(account),
        };
        let config = config(account);
        let hours = |hours: u32| Duration::from_secs(u64::from(hours) * 60 * 60);
        if config
            .recovery
            .restart
            .is_some_and(|h| opened.elapsed() > hours(h))
        {
            shared.log(serial, "Closing the game and opening it again".into());
            player.close().await?;
            opened = Instant::now();
        }
        let new = account.filter(|a| open.as_ref() != Some(&a.id));
        let picture = new.map(|a| read_picture(&store.picture_file(&a.id)));
        let picture: Option<Frame> = picture.transpose()?;
        let goes_on = |a: &&Account| {
            current.is_some_and(|(id, since)| id == a.id && since <= turn_length(&setup))
        };
        let begins = account.filter(|a| !goes_on(a)).map(|a| a.id.clone());
        let round = async {
            if let (Some(account), Some(picture)) = (new, picture) {
                open = None;
                player.switch_to(&picture).await?;
                open = Some(account.id.clone());
                shared.change(serial, |entry| {
                    entry.bot.account = Some(account.id.clone());
                    entry.bot.stored = None;
                });
            }
            if let Some(id) = begins {
                *turn = Some((id, Instant::now()));
            }
            player.chores(config).await?;
            let village = account.map_or("", |account| &account.id);
            player.builder(config, village, visits).await?;
            player.attack(config).await
        };
        let Err(problem) = round.await else {
            continue;
        };
        let Some(coc_device::Error::Told(dialog)) = problem.downcast_ref() else {
            return Err(problem);
        };
        shared.log(serial, format!("The game says {dialog}"));
        // The message stays until it's opened again.
        player.close().await?;
        opened = Instant::now();
        match recovery::after(dialog) {
            Recovery::Reload => wait(serial, shared, dialog.title.clone(), RETRY).await,
            Recovery::Elsewhere => {
                let minutes = u64::from(config.recovery.elsewhere);
                let what = "Played on another device".into();
                wait(serial, shared, what, Duration::from_secs(minutes * 60)).await;
            }
            Recovery::Break(time) => wait(serial, shared, dialog.title.clone(), time).await,
            Recovery::Stop(problem) => return Ok(Over(problem)),
        }
    }
}

/// Waits before going on, and tells why and until when.
async fn wait(serial: &str, shared: &Arc<Shared>, why: String, time: Duration) {
    let problem = if time > Duration::from_secs(60) {
        let until = chrono::Local::now() + time;
        format!("{why}, waiting until {}", until.format("%H:%M"))
    } else {
        why
    };
    shared.log(serial, problem.clone());
    shared.change(serial, |entry| {
        entry.bot.state = State::Waiting;
        entry.bot.doing = None;
        entry.bot.problem = Some(problem);
    });
    tokio::time::sleep(time).await;
}

/// Closes the game and waits a minute.
async fn rest(player: &mut Player, serial: &str, shared: &Arc<Shared>) -> Result<(), Error> {
    let resting = |entry: &mut Entry| {
        entry.bot.doing = None;
        entry.bot.account = None;
        std::mem::replace(&mut entry.bot.state, State::Resting) == State::Resting
    };
    if !shared.change(serial, resting) {
        shared.log(serial, "Outside the playing times, closing the game".into());
        player.close().await?;
    }
    tokio::time::sleep(Duration::from_secs(60)).await;
    Ok(())
}

fn turn_length(setup: &Setup) -> Duration {
    Duration::from_secs(u64::from(setup.minutes) * 60)
}

#[derive(Debug, PartialEq, Eq)]
enum Next<'a> {
    /// The village that's open.
    Open,
    Account(&'a Account),
    /// Nobody plays at this time.
    Rest,
}

/// Whose turn it is, after who played and for how long. The open village is
/// only right if no accounts are known: otherwise it could be one the user
/// doesn't want played.
fn next<'a>(
    setup: &'a Setup,
    current: Option<(&str, Duration)>,
    plays: impl Fn(Option<&Account>) -> bool,
) -> Result<Next<'a>, Error> {
    if setup.accounts.is_empty() {
        return Ok(if plays(None) { Next::Open } else { Next::Rest });
    }
    if !setup.accounts.iter().any(|account| account.on) {
        return Err("No account is switched on".into());
    }
    let now = |account: &&Account| account.on && plays(Some(account));
    let at = current.and_then(|(id, _)| setup.accounts.iter().position(|a| a.id == id));
    let goes_on = current.is_some_and(|(_, played)| played < turn_length(setup));
    if let Some(account) = at.map(|at| &setup.accounts[at]).filter(now)
        && goes_on
    {
        return Ok(Next::Account(account));
    }
    // The next one after it, which can be the same again.
    let (before, rest) = setup.accounts.split_at(at.map_or(0, |at| at + 1));
    let next = rest.iter().chain(before).find(now);
    Ok(next.map_or(Next::Rest, Next::Account))
}

/// Milliseconds since 1970.
pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_millis() as u64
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
            name: None,
            accounts: vec![account("a", true), account("b", false), account("c", true)],
            minutes: 10,
            config: None,
            start_emulator: true,
        };
        // Who's next, if those in `asleep` don't play at this time.
        let who = |setup: &Setup, current: Option<(&str, u64)>, asleep: &[&str]| {
            let current = current.map(|(id, minutes)| (id, Duration::from_secs(minutes * 60)));
            let plays = |a: Option<&Account>| !asleep.contains(&a.map_or("open", |a| &a.id));
            match next(setup, current, plays) {
                Ok(Next::Account(account)) => account.id.clone(),
                Ok(other) => format!("{other:?}"),
                Err(_) => "problem".into(),
            }
        };
        assert_eq!(who(&setup, None, &[]), "a");
        assert_eq!(who(&setup, Some(("a", 9)), &[]), "a");
        assert_eq!(who(&setup, Some(("a", 10)), &[]), "c");
        assert_eq!(who(&setup, Some(("c", 10)), &[]), "a");
        // Switched off in the middle of its turn, or gone.
        assert_eq!(who(&setup, Some(("b", 1)), &[]), "c");
        assert_eq!(who(&setup, Some(("x", 1)), &[]), "a");
        // Outside its playing times.
        assert_eq!(who(&setup, Some(("a", 1)), &["a"]), "c");
        assert_eq!(who(&setup, Some(("c", 10)), &["a"]), "c");
        assert_eq!(who(&setup, Some(("c", 10)), &["a", "c"]), "Rest");
        // Never a village nobody chose.
        setup.accounts[0].on = false;
        setup.accounts[2].on = false;
        assert_eq!(who(&setup, None, &[]), "problem");
        setup.accounts.clear();
        assert_eq!(who(&setup, None, &[]), "Open");
        assert_eq!(who(&setup, None, &["open"]), "Rest");
    }
}
