//! The devices, and the bots that play on them. What a bot does in which order is in `play`.

use std::collections::BTreeMap;
use std::io;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use coc_bot::check::{Checked, check};
use coc_bot::known::Folders;
use coc_bot::player::{self, Player};
use coc_bot::record;
use coc_bot::report::{Event as Report, Village};
use coc_bot::screen::PREVIEW;
use coc_device::{Device, Emulator, NoSleep, Server as Adb, emulators};
use coc_game::Frame;
use coc_vision::pixels::resize::preview;
use tokio::runtime::Handle;
use tokio::sync::{Notify, broadcast};
use tracing::{Instrument, error, info, info_span, warn};

use crate::PROBLEMS;
use crate::api::{Bot, Event, Line, State};
use crate::content::Library;
use crate::history::{Attack, History};
use crate::log::{self, Lines};
use crate::play::{Game, keep_playing};
use crate::resume::Resume;
use crate::revive::{self, Reviver};
use crate::store::{Account, Store, png};
use crate::works::{Kept, Works};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How long a device may take to show its screen.
const LOOKS: Duration = Duration::from_secs(10);
/// How old a picture of the screen may be.
const FRESH: Duration = Duration::from_secs(10);
/// How long it waits after a crash. That doubles each time, up to half an hour.
const CRASHED: Duration = Duration::from_secs(60);
/// How long to wait until every bot is done with what it does, and how often to look.
const FINISHES: Duration = Duration::from_secs(20 * 60);
const FINISHED: Duration = Duration::from_millis(500);

pub struct Fleet {
    adb: Adb,
    folders: Folders,
    library: Arc<Library>,
    store: Arc<Store>,
    /// The user's own commands to start emulators.
    own: PathBuf,
    shared: Arc<Shared>,
    lines: Arc<Lines>,
    resume: Arc<Resume>,
}

/// What the bots' threads write to.
pub(crate) struct Shared {
    bots: Mutex<BTreeMap<String, Entry>>,
    events: broadcast::Sender<Event>,
    pub(crate) history: Arc<History>,
    pub(crate) works: Kept,
}

#[derive(Default)]
pub(crate) struct Entry {
    pub(crate) bot: Bot,
    /// Stops the running bot.
    stop: Option<Arc<Notify>>,
    /// Whether it was told to, but isn't yet.
    stopping: bool,
    /// What the screen showed last.
    picture: Option<(Instant, Frame)>,
}

impl Fleet {
    pub fn new(
        adb: Adb,
        folders: Folders,
        store: Arc<Store>,
        history: Arc<History>,
        library: Arc<Library>,
        events: broadcast::Sender<Event>,
        folder: &Path,
    ) -> io::Result<Self> {
        let shared = Shared {
            bots: Mutex::default(),
            events,
            history,
            works: Kept::open(folder.join("upgrades.json"))?,
        };
        let problems = folder.join(PROBLEMS);
        let lines = log::start(&problems, shared.events.clone());
        record::keep_in(problems);
        Ok(Self {
            adb,
            folders,
            library,
            store,
            own: folder.join("emulators.json"),
            shared: Arc::new(shared),
            lines,
            resume: Arc::new(Resume::open(folder.join("playing.json"))?),
        })
    }

    pub fn adb(&self) -> &Adb {
        &self.adb
    }

    /// A device to look at and touch.
    pub async fn device(&self, serial: &str) -> Result<Device, coc_device::Error> {
        let device = Device::open(self.adb.clone(), serial).await?;
        // Without it there's still a picture.
        if let Err(e) = player::prepare_touch(&device).await {
            warn!(serial, "No touches: {e}");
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

    /// Hides or shows the window of a device's emulator.
    pub async fn hide(&self, serial: &str, hide: bool) -> Result<(), coc_device::Error> {
        revive::hide(&self.own, serial, hide).await
    }

    /// What's upgraded in each village, by the accounts' ids.
    pub fn works(&self) -> BTreeMap<String, Vec<Works>> {
        self.shared.works.all()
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
        self.lines.of(serial)
    }

    /// Starts a bot, or lets it go on if it's paused. `false` if something else is still going on
    /// there.
    pub fn start(&self, serial: &str) -> bool {
        // Whoever starts it means the village that's open now.
        let accounts = self.store.settings().setup(serial).accounts;
        for account in accounts.iter().filter(|account| account.open) {
            if let Err(e) = self.store.forget_name(&account.id) {
                warn!("Can't forget whose village it was: {e}");
            }
        }
        self.begin(serial, false)
    }

    fn begin(&self, serial: &str, resumed: bool) -> bool {
        if self.shared.bot(serial).pausing {
            self.shared
                .change(serial, |entry| entry.bot.pausing = false);
            self.resume.add(serial);
            return true;
        }
        let Some(stop) = self.claim(serial, State::Starting) else {
            let bots = self.shared.lock();
            let entry = bots.get(serial);
            return entry.is_some_and(|e| !e.stopping && e.bot.state != State::Looking);
        };
        let (shared, serial) = (self.shared.clone(), serial.to_string());
        let reviver = Reviver::new(self.adb.clone(), &serial, &self.own);
        let game = Game {
            adb: self.adb.clone(),
            serial: serial.clone(),
            folders: self.folders.clone(),
            own: self.own.clone(),
            library: self.library.clone(),
            store: self.store.clone(),
            shared: shared.clone(),
            resumed,
        };
        info!(serial = serial.as_str(), "Started");
        let resume = self.resume.clone();
        resume.add(&serial);
        let runtime = Handle::current();
        // It has a thread of its own, because it calculates a lot in between.
        std::thread::spawn(move || {
            let _stopped = Stopped(shared.clone(), serial.clone());
            let mut reviver = Some(reviver);
            let play = || {
                let new = || Reviver::new(game.adb.clone(), &serial, &game.own);
                let span = info_span!("device", serial);
                keep_playing(&game, reviver.take().unwrap_or_else(new)).instrument(span)
            };
            let crashed = || {
                error!(serial, "The bot crashed, starting again soon");
                shared.change(&serial, |entry| {
                    entry.bot.state = State::Waiting;
                    entry.bot.doing = None;
                    entry.bot.account = None;
                    entry.bot.problem = Some("The bot crashed".into());
                });
            };
            if survive(&runtime, &stop, CRASHED, play, crashed) {
                // The user knows why, so its last problem is no news.
                shared.change(&serial, |entry| entry.bot.problem = None);
            }
            // Not if it crashed or the server ends, then it goes on later.
            resume.remove(&serial);
        });
        true
    }

    /// Lets an account play as soon as possible, or says why it can't.
    pub fn play_next(&self, serial: &str, account: &Account) -> Result<(), &'static str> {
        if !account.on {
            return Err("Switch this account on first");
        }
        if !self.store.settings().plays_now(&account.id) {
            return Err("It's outside this account's playing times");
        }
        // First, so a bot that starts sees it.
        let next = Some(account.id.clone());
        self.shared.change(serial, |entry| entry.bot.next = next);
        if self.start(serial) {
            return Ok(());
        }
        self.shared.change(serial, |entry| entry.bot.next = None);
        Err(BUSY)
    }

    /// Goes on where the server stopped the last time.
    pub fn resume(&self) {
        for serial in self.resume.all() {
            info!(serial, "Playing on after a restart");
            self.begin(&serial, true);
        }
    }

    /// Looks up which accounts are signed in on a device, and adds new ones to
    /// its setup. `false` if the bot is busy there.
    pub async fn find_accounts(&self, serial: &str) -> Result<bool, Error> {
        let Some(stop) = self.claim(serial, State::Looking) else {
            return Ok(false);
        };
        let _stopped = Stopped(self.shared.clone(), serial.into());
        let span = info_span!("device", serial);
        let find = async {
            let report = reporter(&self.shared, serial);
            let mut player = Player::open(self.adb.clone(), serial, &self.folders, report).await?;
            player.accounts().await
        }
        .instrument(span);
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
        let span = info_span!("device", serial);
        tokio::select! {
            () = stop.notified() => Some(Vec::new()),
            checked = check(self.adb.clone(), serial, &self.folders, report).instrument(span) => Some(checked),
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

    /// Pauses a bot once it can. After a restart of the server it's stopped, so it never plays on
    /// by itself. `false` if there's none.
    pub fn pause(&self, serial: &str) -> bool {
        let pauses = self.shared.change(serial, |entry| {
            let plays = entry.stop.is_some() && !entry.stopping;
            entry.bot.pausing = plays && entry.bot.state != State::Looking;
            entry.bot.pausing
        });
        if pauses {
            self.resume.remove(serial);
        }
        pauses
    }

    /// Pauses every bot once it can, because the server ends then. Unlike after a pause by the user
    /// they play on when it starts again. Says why not if it takes too long, or if the user starts
    /// one meanwhile.
    pub async fn finish(&self) -> Result<(), &'static str> {
        for serial in self.playing() {
            self.shared.change(&serial, |entry| {
                let plays = entry.stop.is_some() && entry.bot.state != State::Looking;
                entry.bot.pausing |= plays;
            });
        }
        let finished = async {
            loop {
                if let Some(finished) = finished(self.shared.lock().values()) {
                    return finished;
                }
                tokio::time::sleep(FINISHED).await;
            }
        };
        match tokio::time::timeout(FINISHES, finished).await {
            Ok(true) => Ok(()),
            Ok(false) => Err("A bot was started again"),
            Err(_) => Err("The bots took too long to finish"),
        }
    }

    /// Lets those play on that `finish` paused.
    pub fn go_on(&self) {
        for serial in self.playing() {
            self.shared
                .change(&serial, |entry| entry.bot.pausing = false);
        }
    }

    /// Those that would play on after a restart, so not the ones the user paused.
    fn playing(&self) -> Vec<String> {
        let known = self.shared.lock();
        let all = self.resume.all().into_iter();
        all.filter(|serial| known.contains_key(serial)).collect()
    }

    /// Stops a bot as soon as it waits for something, within a second or two.
    /// The game stays as it is. `false` if there's none.
    pub fn stop(&self, serial: &str) -> bool {
        let mut bots = self.shared.lock();
        if let Some(entry) = bots.get_mut(serial)
            && let Some(stop) = &entry.stop
        {
            stop.notify_one();
            if !std::mem::replace(&mut entry.stopping, true) {
                info!(serial, "Stopped");
            }
            return true;
        }
        false
    }
}

/// Why nothing can be started on a device while something else goes on there.
pub const BUSY: &str = "The device is busy, try again in a moment";

/// What a device shows, if it answers.
pub async fn picture(fleet: &Fleet, serial: &str) -> Option<Vec<u8>> {
    let frame = tokio::time::timeout(LOOKS, fleet.picture(serial)).await;
    png(&frame.ok()?.ok()?).ok()
}

/// Plays until it's done or stopped, which is `true`. After a crash it starts again, and waits
/// twice as long each time.
fn survive<F: Future<Output = ()>>(
    runtime: &Handle,
    stop: &Notify,
    mut wait: Duration,
    mut play: impl FnMut() -> F,
    mut crashed: impl FnMut(),
) -> bool {
    let most = wait * 30;
    loop {
        let playing = AssertUnwindSafe(|| {
            runtime.block_on(async {
                let _awake = NoSleep::new();
                tokio::select! {
                    () = stop.notified() => true,
                    () = play() => false,
                }
            })
        });
        if let Ok(stopped) = std::panic::catch_unwind(playing) {
            return stopped;
        }
        crashed();
        let stopped = async { tokio::time::timeout(wait, stop.notified()).await.is_ok() };
        if runtime.block_on(stopped) {
            return true;
        }
        wait = (wait * 2).min(most);
    }
}

/// Whether no bot is in the middle of something. `None` if one still is, and `false` if one plays
/// that wasn't told to pause.
fn finished<'a>(bots: impl Iterator<Item = &'a Entry>) -> Option<bool> {
    let mut all = true;
    for entry in bots {
        let state = entry.bot.state;
        if entry.stop.is_none() || state == State::Paused {
            continue;
        }
        if !entry.bot.pausing && !entry.stopping && state != State::Looking {
            return Some(false);
        }
        all = false;
    }
    all.then_some(true)
}

/// Marks a bot as stopped however it ends.
struct Stopped(Arc<Shared>, String);

impl Drop for Stopped {
    fn drop(&mut self) {
        self.0.change(&self.1, |entry| {
            (entry.stop, entry.stopping) = (None, false);
            entry.bot.state = State::Stopped;
            entry.bot.pausing = false;
            entry.bot.doing = None;
            entry.bot.account = None;
            entry.bot.stored = None;
            entry.bot.village = Village::Home;
            entry.bot.until = None;
            entry.bot.waits.clear();
            entry.bot.next = None;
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

    pub(crate) fn bot(&self, serial: &str) -> Bot {
        let bots = self.lock();
        bots.get(serial)
            .map(|entry| entry.bot.clone())
            .unwrap_or_default()
    }

    /// Changes a bot and tells everyone.
    pub(crate) fn change<T>(&self, serial: &str, change: impl FnOnce(&mut Entry) -> T) -> T {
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

    /// Tells about something the user should look at, while the bot goes on.
    pub(crate) fn trouble(&self, serial: &str, text: String) {
        warn!(serial, "{text}");
        let serial = serial.into();
        let _ = self.events.send(Event::Trouble { serial, text });
    }

    /// Tells that a limit is reached.
    pub(crate) fn limit(&self, serial: &str, text: String) {
        info!(serial, "{text}");
        let serial = serial.into();
        let _ = self.events.send(Event::Limit { serial, text });
    }

    fn report(&self, serial: &str, event: Report) {
        match event {
            Report::Doing(doing) => self.change(serial, |entry| {
                if entry.bot.state != State::Looking {
                    entry.bot.state = State::Playing;
                }
                entry.bot.doing = Some(doing);
                entry.bot.problem = None;
                entry.bot.until = None;
            }),
            Report::Arrived(village) => self.change(serial, |entry| {
                if std::mem::replace(&mut entry.bot.village, village) != village {
                    entry.bot.stored = None;
                }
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
                    warn!(serial, "Can't save the attack: {e}");
                }
                let _ = self.events.send(Event::Attack { attack });
            }
            Report::Works(works) => {
                let account = self.lock().get(serial).and_then(|e| e.bot.account.clone());
                let Some(account) = account else { return };
                if let Err(e) = self.works.save(&account, works, now()) {
                    warn!(serial, "Can't save what's upgraded: {e}");
                }
                let _ = self.events.send(Event::Works);
            }
            Report::Units(units) => {
                let serial = serial.into();
                let _ = self.events.send(Event::Units { serial, units });
            }
            Report::Screen(frame) => self.keep(serial, frame),
            Report::Trouble(text) => self.trouble(serial, text),
        }
    }
}

pub(crate) fn reporter(shared: &Arc<Shared>, serial: &str) -> Box<dyn Fn(Report) + Send> {
    let (shared, serial) = (shared.clone(), serial.to_string());
    Box::new(move |event| shared.report(&serial, event))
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
    fn knows_when_everyone_is_done() {
        let entry = |state, pausing| Entry {
            bot: Bot {
                state,
                pausing,
                ..Bot::default()
            },
            stop: (state != State::Stopped).then(Arc::default),
            ..Entry::default()
        };
        let done = [entry(State::Stopped, false), entry(State::Paused, true)];
        assert_eq!(finished(done.iter()), Some(true));
        assert_eq!(finished([].iter()), Some(true));
        let busy = [entry(State::Playing, true), entry(State::Looking, false)];
        assert_eq!(finished(done.iter().chain(&busy)), None);
        let started = entry(State::Starting, false);
        assert_eq!(finished(busy.iter().chain([&started])), Some(false));
    }

    #[test]
    fn starts_again_after_a_crash() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (stop, wait) = (Notify::new(), Duration::from_millis(5));
        let (mut plays, mut crashes) = (0, 0);
        let play = || {
            plays += 1;
            let plays = plays;
            async move { assert!(plays > 2, "it crashes twice") }
        };
        assert!(!survive(runtime.handle(), &stop, wait, play, || crashes += 1));
        assert_eq!((plays, crashes), (3, 2));
        // It can be stopped while it plays, and while it waits.
        stop.notify_one();
        let forever = std::future::pending::<()>;
        assert!(survive(runtime.handle(), &stop, wait, forever, || {}));
        let long = Duration::from_secs(60);
        let crash = || async { panic!("always") };
        let stops = || stop.notify_one();
        assert!(survive(runtime.handle(), &stop, long, crash, stops));
    }
}
