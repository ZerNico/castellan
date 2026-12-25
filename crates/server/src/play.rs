//! What a bot does on its device, over and over: whose turn it is, the chores, and an attack.
//! After a problem it tries again.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Timelike};
use coc_bot::config::Config;
use coc_bot::config::limits::Action;
use coc_bot::known::Folders;
use coc_bot::notes::Notes;
use coc_bot::player::Player;
use coc_bot::screen::recovery::{self, Recovery};
use coc_device::{Device, Error, Server as Adb};
use coc_game::Frame;
use coc_vision::screens::name::{self, Match};

use crate::api::State;
use crate::content::{Content, Library};
use crate::fleet::{Shared, now, reporter};
use crate::revive::{self, Reviver};
use crate::store::{Account, Options, Settings, Setup, Store, read_picture};
use crate::turns::{Away, Next, next};

type Failure = Box<dyn std::error::Error + Send + Sync>;

/// How long to wait before playing on after something went wrong.
const RETRY: Duration = Duration::from_secs(15);
/// How long an account isn't tried that's not signed in any more.
const GONE: Duration = Duration::from_secs(60 * 60);
/// How often to look whether the settings changed while nobody plays.
const LOOKS: Duration = Duration::from_secs(60);
/// The same while it waits for something to do.
const GLANCES: Duration = Duration::from_secs(2);
/// How long ago an upgrade may have been done to visit for it, in milliseconds.
const VISITS: u64 = 10 * 60 * 1000;
/// How often in a row an account may not work before it's another one's turn, and for how long.
const FAILS: u32 = 3;
const FAILED: Duration = Duration::from_secs(30 * 60);
/// The shortest a limit sends an account away while others play. Switching takes a while.
const SHORTEST: Duration = Duration::from_secs(30 * 60);

/// How much memory has to be free, in parts of all, and how long the game is open at least
/// before it's closed for that.
const SCARCE: f64 = 0.06;
const FRESH: Duration = Duration::from_secs(20 * 60);

pub struct Game {
    pub adb: Adb,
    pub serial: String,
    pub folders: Folders,
    /// The user's own commands to start emulators.
    pub own: PathBuf,
    pub library: Arc<Library>,
    pub store: Arc<Store>,
    pub shared: Arc<Shared>,
}

/// What's still true after an error.
#[derive(Default)]
struct Memory {
    /// Whose turn it is and since when.
    turn: Option<(String, Instant)>,
    /// When everyone played last, in milliseconds since 1970.
    last: HashMap<String, u64>,
    /// How often in a row someone couldn't be played.
    failed: Option<(String, u32)>,
    /// About each village, by the ids of their accounts.
    notes: HashMap<String, Notes>,
    away: Away,
    /// Since when it plays, and how long until a break.
    session: Option<(Instant, Duration)>,
    /// When the break is over.
    pause: Option<Instant>,
    /// When someone was looked after last while nobody plays, in milliseconds since 1970.
    visited: HashMap<String, u64>,
    /// What was said last about each village's limits, to say it only once.
    limited: HashMap<String, String>,
}

/// The game on the device.
struct Open {
    player: Player,
    /// Whose village is open, as far as that's known. While the game is closed someone can
    /// open another one.
    account: Option<String>,
    since: Instant,
    /// What it knows about the game.
    content: Arc<Content>,
}

impl Open {
    /// Whether the game took nearly all memory over time. Android would end it soon, maybe
    /// in the middle of an attack.
    async fn is_worn(&mut self) -> Result<bool, Failure> {
        let free = self.player.screen().device.free_memory().await?;
        Ok(free < SCARCE && self.since.elapsed() > FRESH)
    }

    async fn close(&mut self) -> Result<(), Failure> {
        self.player.close().await?;
        self.account = None;
        self.since = Instant::now();
        Ok(())
    }
}

/// Why there's no point in going on.
struct Over(String);

/// Plays until it's dropped or it's over, and tries again if something goes wrong.
pub async fn keep_playing(game: &Game, mut reviver: Reviver) {
    let (serial, shared) = (&game.serial, &game.shared);
    let mut memory = Memory {
        last: game.store.turns(),
        ..Memory::default()
    };
    loop {
        let problem = match game.play(&mut memory).await {
            Ok(Over(problem)) => {
                game.log(format!("Stopping: {problem}"));
                shared.change(serial, |entry| entry.bot.problem = Some(problem));
                return;
            }
            Err(problem) => problem.to_string(),
        };
        game.log(format!("Problem: {problem}"));
        memory.fail();
        shared.change(serial, |entry| {
            entry.bot.state = State::Waiting;
            entry.bot.doing = None;
            entry.bot.account = None;
            entry.bot.problem = Some(problem);
        });
        tokio::time::sleep(RETRY).await;
        let setup = game.store.settings().setup(serial);
        reviver
            .revive(&setup, |text| shared.log(serial, text))
            .await;
    }
}

impl Memory {
    /// Gives the turn to an account, because the user wants it. Also during a break.
    fn play(&mut self, id: String) {
        self.away.forget(&id);
        self.limited.remove(&id);
        (self.pause, self.session) = (None, None);
        self.turn = Some((id, Instant::now()));
    }

    /// After something went wrong. If that's always with the same account, others can play.
    fn fail(&mut self) {
        let Some((id, _)) = &self.turn else { return };
        let before = self.failed.take().filter(|(last, _)| last == id);
        let times = before.map_or(1, |(_, times)| times + 1);
        if times >= FAILS {
            self.away.skip(id, "It failed several times", Some(FAILED));
        } else {
            self.failed = Some((id.clone(), times));
        }
    }

    /// Whether it played for long enough, and starts a break then.
    fn needs_break(&mut self, options: &Options, player: &mut Player) -> bool {
        let Some(breaks) = options.breaks else {
            return false;
        };
        let (since, length) = *self
            .session
            .get_or_insert_with(|| (Instant::now(), player.minutes(breaks.play)));
        let over = since.elapsed() > length;
        if over {
            self.session = None;
            self.pause = Some(Instant::now() + player.minutes(breaks.rest));
        }
        over
    }
}

impl Game {
    fn log(&self, text: impl Into<String>) {
        self.shared.log(&self.serial, text.into());
    }

    async fn open(&self) -> Result<Open, Failure> {
        // It may just have been started.
        if self
            .store
            .settings()
            .setup(&self.serial)
            .options
            .hide_emulator
            && let Err(e) = revive::hide(&self.own, &self.serial, true).await
        {
            self.log(e.to_string());
        }
        let report = reporter(&self.shared, &self.serial);
        let player = Player::open(self.adb.clone(), &self.serial, &self.folders, report);
        let content = self.library.content();
        let mut player = player.await?;
        self.follow(player.screen().device.clone());
        Ok(Open {
            player,
            account: None,
            since: Instant::now(),
            content,
        })
    }

    /// Catches up if the game was updated, while the bot already plays.
    fn follow(&self, device: Device) {
        let (library, shared) = (self.library.clone(), self.shared.clone());
        let serial = self.serial.clone();
        tokio::spawn(async move {
            match library.follow(device).await {
                Ok(None) => {}
                Ok(Some(version)) => {
                    shared.log(&serial, format!("Got the data of version {version}"))
                }
                Err(e) => shared.log(&serial, format!("Can't get the new version's data: {e}")),
            }
        });
    }

    async fn play(&self, memory: &mut Memory) -> Result<Over, Failure> {
        // Not before someone plays: opening the game ends it on the user's other devices.
        let mut open = None;
        loop {
            // Changes count from the next round on.
            let settings = self.store.settings();
            if let Some(id) = self.shared.bot(&self.serial).next {
                self.shared
                    .change(&self.serial, |entry| entry.bot.next = None);
                memory.play(id);
            }
            self.tell_waits(memory);
            let setup = settings.setup(&self.serial);
            let (account, config) = match turn(&settings, &setup, memory) {
                Turn::Play(account, config) => (account, config),
                Turn::Rest(why, time) => {
                    if self.visit(&mut open, &settings, &setup, memory).await? {
                        continue;
                    }
                    self.rest(open.as_mut(), &settings, why, time).await?;
                    continue;
                }
                Turn::Over(why) => return Ok(Over(why)),
            };
            let content = self.library.content();
            if open
                .as_ref()
                .is_some_and(|open: &Open| !Arc::ptr_eq(&open.content, &content))
            {
                open = None;
            }
            let open = match &mut open {
                Some(open) => open,
                closed => closed.insert(self.open().await?),
            };
            let scripts = settings.scripts.iter();
            let scripts = scripts.map(|s| (s.id.clone(), s.text.clone())).collect();
            open.player.set_scripts(scripts);
            if memory.needs_break(&setup.options, &mut open.player) {
                continue;
            }
            let hours = |hours: u32| Duration::from_secs(u64::from(hours) * 60 * 60);
            let restart = setup.options.restart;
            if restart.is_some_and(|h| open.since.elapsed() > hours(h)) {
                self.log("Closing the game and opening it again");
                open.close().await?;
            }
            if open.is_worn().await? {
                self.log("The device runs out of memory, opening the game again");
                open.close().await?;
            }
            let others = setup.accounts.iter().filter(|account| account.on).count() > 1;
            let whose = open.account.clone();
            let problem = match self.round(open, account, config, memory, others).await {
                Ok(done) => {
                    memory.failed = None;
                    self.note_turn(memory);
                    if let Round::Nothing(why) = done {
                        // It makes way, unless nobody else can play either.
                        memory.away.idle(&account.id, config, &why);
                        self.tell_waits(memory);
                        let stays = match turn(&settings, &setup, memory) {
                            Turn::Play(next, _) => next.id == account.id,
                            _ => false,
                        };
                        if stays {
                            tokio::select! {
                                () = open.player.idle() => {}
                                () = self.news(&settings) => {}
                            }
                        }
                    }
                    continue;
                }
                Err(problem) => problem,
            };
            let Some(Error::Told(dialog)) = problem.downcast_ref() else {
                return Err(problem);
            };
            self.log(format!("The game says {dialog}"));
            // The message stays until it's opened again.
            open.close().await?;
            match recovery::after(dialog) {
                Recovery::Reload => self.wait(dialog.title.clone(), RETRY).await,
                Recovery::Elsewhere => {
                    // Whoever it is can change anything there.
                    memory.notes.clear();
                    let minutes = u64::from(config.recovery.elsewhere);
                    let time = Duration::from_secs(minutes * 60);
                    self.wait("Played on another device".into(), time).await;
                }
                Recovery::Break(time) => self.wait(dialog.title.clone(), time).await,
                // The others go on. If it's still shown with them, nobody can be played.
                Recovery::Banned(problem) => {
                    if !others || whose.as_ref() != Some(&account.id) {
                        return Ok(Over(problem));
                    }
                    memory.away.skip(&account.id, &problem, None);
                    self.shared.limit(&self.serial, problem);
                }
                Recovery::Stop(problem) => return Ok(Over(problem)),
            }
        }
    }

    /// Opens an account's village, or says why that's not possible.
    async fn reach(
        &self,
        open: &mut Open,
        account: &Account,
    ) -> Result<Option<&'static str>, Failure> {
        let known = self.store.name(&account.id);
        let fits = |seen: &Option<Frame>| match (&known, seen) {
            (Some(known), Some(seen)) => name::compare(known, seen),
            _ => Match::Unclear,
        };
        // Whose village it is right now is only known if nothing was switched since it was opened.
        let is_fresh = open.account.take().is_none();
        if account.open {
            let mut seen = open.player.name().await?;
            if fits(&seen) == Match::Other {
                // Maybe something was in front of it.
                open.close().await?;
                seen = open.player.name().await?;
                if fits(&seen) == Match::Other {
                    return Ok(Some("Another village is open"));
                }
            }
            if let (None, Some(seen)) = (&known, &seen) {
                self.store.save_name(&account.id, seen)?;
            }
            return Ok(None);
        }
        if is_fresh
            && known
                .as_ref()
                .is_some_and(|name| self.is_unique(account, name))
        {
            let seen = open.player.name().await?;
            if fits(&seen) == Match::Same {
                return Ok(None);
            }
        }
        let picture = read_picture(&self.store.picture_file(&account.id))?;
        if !open.player.switch_to(&picture).await? {
            return Ok(Some("Not signed in any more"));
        }
        self.log(format!("Switched to {}", self.called(account)));
        if let Some(seen) = open.player.name().await? {
            self.store.save_name(&account.id, &seen)?;
        }
        Ok(None)
    }

    /// Whether no other account on the device can have the same name, as far as they're known.
    fn is_unique(&self, account: &Account, name: &Frame) -> bool {
        let accounts = self.store.settings().setup(&self.serial).accounts;
        let mut others = accounts.iter().filter(|other| other.id != account.id);
        others.all(|other| {
            let other = self.store.name(&other.id);
            other.is_some_and(|other| name::compare(&other, name) == Match::Other)
        })
    }

    /// What the user knows an account as.
    fn called(&self, account: &Account) -> String {
        let accounts = self.store.settings().setup(&self.serial).accounts;
        let at = accounts.iter().position(|other| other.id == account.id);
        let place = || format!("account {}", at.map_or(1, |at| at + 1));
        account.name.clone().unwrap_or_else(place)
    }

    /// Waits until the user changes something, or wants another account to play.
    async fn news(&self, settings: &Settings) {
        loop {
            tokio::time::sleep(GLANCES).await;
            let wants = self.shared.bot(&self.serial).next.is_some();
            if wants || self.store.settings() != *settings {
                return;
            }
        }
    }

    /// Looks after a village while nobody plays, if an upgrade is done there and the user wants
    /// that. `false` if there's nothing to do.
    async fn visit(
        &self,
        open: &mut Option<Open>,
        settings: &Settings,
        setup: &Setup,
        memory: &mut Memory,
    ) -> Result<bool, Failure> {
        let now = now();
        let due = |account: &&Account| {
            let config = settings.config(&account.config);
            // What was done before it rested was seen then.
            let since = memory.visited.get(&account.id).copied();
            let since = since.unwrap_or(now.saturating_sub(VISITS));
            account.on
                && config.is_some_and(|config| config.visits)
                && self.shared.works.is_done(&account.id, since, now)
        };
        let Some(account) = setup.accounts.iter().find(due) else {
            return Ok(false);
        };
        let Some(config) = settings.config(&account.config) else {
            return Ok(false);
        };
        memory.visited.insert(account.id.clone(), now);
        self.log(format!(
            "An upgrade is done, visiting {}",
            self.called(account)
        ));
        let open = match open {
            Some(open) => open,
            closed => closed.insert(self.open().await?),
        };
        if self.reach(open, account).await?.is_none() {
            open.account = Some(account.id.clone());
            self.shared.change(&self.serial, |entry| {
                entry.bot.account = Some(account.id.clone());
            });
            let mut notes = memory.notes.remove(&account.id).unwrap_or_default();
            open.player.swap_notes(&mut notes);
            let done = open.player.visit(config).await;
            open.player.swap_notes(&mut notes);
            memory.notes.insert(account.id.clone(), notes);
            done?;
        }
        open.close().await?;
        Ok(true)
    }

    /// Tells who doesn't play for now, and why.
    fn tell_waits(&self, memory: &Memory) {
        let waits = memory.away.told();
        let known = self.shared.bot(&self.serial).waits;
        if waits != known {
            self.shared
                .change(&self.serial, |entry| entry.bot.waits = waits);
        }
    }

    /// Remembers who just played, also for after a restart.
    fn note_turn(&self, memory: &mut Memory) {
        let Some((id, _)) = &memory.turn else { return };
        let at = now();
        memory.last.insert(id.clone(), at);
        if let Err(e) = self.store.save_turn(id, at) {
            self.log(format!("Can't save who played: {e}"));
        }
    }

    /// Everything for one village, up to one attack.
    async fn round(
        &self,
        open: &mut Open,
        account: &Account,
        config: &Config,
        memory: &mut Memory,
        others: bool,
    ) -> Result<Round, Failure> {
        let village = &account.id;
        if open.account.as_ref() != Some(village) {
            if let Some(why) = self.reach(open, account).await? {
                memory.away.skip(village, why, Some(GONE));
                self.shared
                    .limit(&self.serial, format!("{why}, trying again in an hour"));
                return Ok(Round::Played);
            }
            open.account = Some(village.clone());
            self.shared.change(&self.serial, |entry| {
                entry.bot.account = Some(village.clone());
                entry.bot.stored = None;
            });
            // Its time only counts from now on.
            memory.turn = Some((village.clone(), Instant::now()));
        }
        let mut notes = memory.notes.remove(village).unwrap_or_default();
        open.player.swap_notes(&mut notes);
        let done = self
            .play_village(&mut open.player, account, config, memory, others)
            .await;
        open.player.swap_notes(&mut notes);
        memory.notes.insert(village.clone(), notes);
        done
    }

    async fn play_village(
        &self,
        player: &mut Player,
        account: &Account,
        config: &Config,
        memory: &mut Memory,
        others: bool,
    ) -> Result<Round, Failure> {
        player.chores(config).await?;
        let today = self.shared.history.today(&account.id);
        let Some((limit, why)) = player.limit(config, today).await? else {
            memory.limited.remove(&account.id);
            if !player.is_busy() {
                if !config.attacks() {
                    return Ok(Round::Nothing("attacks are off".into()));
                }
                player.attack(config).await?;
            }
            return Ok(Round::Played);
        };
        let news = match limit.action {
            Action::DontAttack => format!("Not attacking, {why}"),
            Action::Break { minutes } => format!("Away for {minutes} minutes, {why}"),
            Action::Tomorrow => format!("Away until tomorrow, {why}"),
            Action::Stop => why.clone(),
        };
        let last = memory.limited.insert(account.id.clone(), news.clone());
        if last.as_ref() != Some(&news) {
            self.shared.limit(&self.serial, news);
        }
        let time = match limit.action {
            Action::DontAttack if player.is_busy() => return Ok(Round::Played),
            Action::DontAttack => return Ok(Round::Nothing(why)),
            Action::Break { minutes } => {
                let time = Duration::from_secs(u64::from(minutes) * 60);
                Some(if others { time.max(SHORTEST) } else { time })
            }
            Action::Tomorrow => Some(until_midnight()),
            Action::Stop => None,
        };
        memory.away.send(&account.id, limit, &why, time);
        Ok(Round::Played)
    }

    /// Waits before going on, and tells why and until when.
    async fn wait(&self, why: String, time: Duration) {
        let problem = if time > Duration::from_secs(60) {
            format!("{why}, waiting until {}", clock(time))
        } else {
            why
        };
        self.log(problem.clone());
        self.shared.change(&self.serial, |entry| {
            entry.bot.state = State::Waiting;
            entry.bot.doing = None;
            entry.bot.problem = Some(problem);
        });
        tokio::time::sleep(time).await;
    }

    /// Closes the game, and waits a minute or until someone plays again.
    async fn rest(
        &self,
        open: Option<&mut Open>,
        settings: &Settings,
        why: &str,
        time: Duration,
    ) -> Result<(), Failure> {
        let until = now() + time.as_millis() as u64;
        let rested = self.shared.change(&self.serial, |entry| {
            entry.bot.doing = None;
            entry.bot.account = None;
            entry.bot.problem = None;
            entry.bot.until = Some(until);
            std::mem::replace(&mut entry.bot.state, State::Resting) == State::Resting
        });
        if !rested {
            self.log(format!("{why} until {}", clock(time)));
            if let Some(open) = open {
                open.close().await?;
            }
        }
        tokio::select! {
            () = tokio::time::sleep(time.min(LOOKS)) => {}
            () = self.news(settings) => {}
        }
        Ok(())
    }
}

/// Every account has settings that are there, so it's never used.
static DEFAULT: LazyLock<Config> = LazyLock::new(Config::default);

/// What came of one round.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Round {
    Played,
    /// The chores are done, and there's nothing to attack for, and why.
    Nothing(String),
}

fn until_midnight() -> Duration {
    let day = 24 * 60 * 60;
    Duration::from_secs(u64::from(
        day - Local::now().num_seconds_from_midnight() % day,
    ))
}

/// What's next on a device.
enum Turn<'a> {
    /// An account, and how it's played.
    Play(&'a Account, &'a Config),
    /// Nothing for some time, and why.
    Rest(&'static str, Duration),
    /// Nothing until the bot is started again.
    Over(String),
}

fn turn<'a>(settings: &'a Settings, setup: &'a Setup, memory: &mut Memory) -> Turn<'a> {
    if let Some(at) = memory.pause {
        let left = at.saturating_duration_since(Instant::now());
        if left > Duration::ZERO {
            return Turn::Rest("Taking a break", left);
        }
        memory.pause = None;
    }
    let usual = &*DEFAULT;
    let config = |account: &Account| settings.config(&account.config).unwrap_or(usual);
    let current = memory.turn.as_ref();
    let current = current.map(|(id, since)| (id.as_str(), since.elapsed()));
    let now = Local::now();
    let days = now.weekday().num_days_from_monday();
    let second = days * 24 * 60 * 60 + now.num_seconds_from_midnight();
    let wait = |account: &Account| memory.away.wait(&account.id, config(account), second);
    let last = |id: &str| memory.last.get(id).copied().unwrap_or(0);
    match next(setup, current, wait, last) {
        Err(why) => Turn::Over(why.into()),
        Ok(Next::Account(account)) => {
            if current.is_none_or(|(id, _)| id != account.id) {
                memory.turn = Some((account.id.clone(), Instant::now()));
            }
            Turn::Play(account, config(account))
        }
        Ok(Next::Nobody(None)) => {
            let why = memory.limited.values().next().cloned();
            Turn::Over(why.unwrap_or("nobody is left to play".into()))
        }
        Ok(Next::Nobody(Some(time))) => {
            (memory.turn, memory.session) = (None, None);
            Turn::Rest("Not playing", time)
        }
    }
}

/// The time of the day after some time.
fn clock(time: Duration) -> String {
    (Local::now() + time).format("%H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::store::open_id;
    use coc_bot::config::{Hours, every_day};

    #[test]
    fn rests_before_anything_is_opened() {
        let now = Local::now().num_seconds_from_midnight() / 60;
        let mut settings = Settings {
            version: 0,
            configs: Vec::new(),
            scripts: Vec::new(),
            devices: BTreeMap::new(),
        };
        settings.add_open("a");
        let setup = settings.setup("a");
        let mut memory = Memory::default();
        let plays = |settings: &Settings, memory: &mut Memory| match turn(settings, &setup, memory)
        {
            Turn::Play(..) => "plays",
            Turn::Rest(why, _) => why,
            _ => "over",
        };
        assert_eq!(plays(&settings, &mut memory), "plays");
        memory.pause = Some(Instant::now() + Duration::from_secs(60));
        assert_eq!(plays(&settings, &mut memory), "Taking a break");
        memory.play(open_id("a"));
        assert_eq!(plays(&settings, &mut memory), "plays");
        settings.configs[0].config.playing = vec![Hours {
            from: (now + 120) % 1440,
            to: (now + 180) % 1440,
            days: every_day(),
        }];
        assert_eq!(plays(&settings, &mut memory), "Not playing");
    }
}
