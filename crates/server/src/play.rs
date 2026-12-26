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
use coc_bot::live::Live;
use coc_bot::notes::Notes;
use coc_bot::player::Player;
use coc_bot::screen::home::GAME;
use coc_bot::screen::recovery::{self, Recovery};
use coc_device::{Device, Error, Server as Adb};
use coc_game::Frame;
use coc_vision::screens::name::{self, Match};
use tracing::{Instrument, error, info, info_span, warn};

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
/// How often to try to switch to an account.
const SWITCHES: usize = 2;
/// The same while it waits for something to do.
const GLANCES: Duration = Duration::from_secs(2);
/// How often to look whether the user wants a pause.
const PAUSED: Duration = Duration::from_millis(500);
/// How long ago an upgrade may have been done to visit for it, in milliseconds.
const VISITS: u64 = 10 * 60 * 1000;
/// How often in a row an account may not work before it's another one's turn, and for how long.
const FAILS: u32 = 3;
/// After how many rounds with problems in a row the game is started again.
const RESTARTS: u32 = 2;
const FAILED: Duration = Duration::from_secs(30 * 60);
/// The shortest a limit sends an account away while others play. Switching takes a while.
const SHORTEST: Duration = Duration::from_secs(30 * 60);

/// How much memory has to be free, in parts of all, and how long the game is open at least
/// before it's closed for that.
const SCARCE: f64 = 0.06;
const FRESH: Duration = Duration::from_secs(20 * 60);
/// How long until it looks again whether the game was updated.
const OUTDATED: Duration = Duration::from_secs(60 * 60);

pub struct Game {
    pub adb: Adb,
    pub serial: String,
    pub folders: Folders,
    /// The user's own commands to start emulators.
    pub own: PathBuf,
    pub library: Arc<Library>,
    pub store: Arc<Store>,
    pub shared: Arc<Shared>,
    /// Whether it goes on after the server was restarted, not because the user started it.
    pub resumed: bool,
}

/// What's still true after an error.
#[derive(Default)]
struct Memory {
    /// Whose turn it is and since when.
    turn: Option<(String, Instant)>,
    /// When everyone played last, in milliseconds since 1970.
    last: HashMap<String, u64>,
    /// Whether that account was really tried since the last error. A device that's gone isn't its
    /// fault.
    tried: bool,
    /// How often in a row someone couldn't be played.
    failed: Option<(String, u32)>,
    /// How many rounds ended with a problem since the last good one.
    problems: u32,
    /// Whose village the game opened last, as far as that's known.
    whose: Option<String>,
    /// Whether the game may be open.
    opened: bool,
    /// Whether the user knows that the game needs an update.
    outdated: bool,
    /// Who plays now because the user wants it, whatever limits say, and since when.
    chosen: Option<(String, Instant)>,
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
    if game.resumed {
        for (village, waits) in game.store.waits(now()) {
            memory.notes.entry(village).or_default().wait(&waits);
        }
    }
    loop {
        let problem = match game.play(&mut memory).await {
            Ok(Over(problem)) => {
                error!("Stopping: {problem}");
                shared.change(serial, |entry| entry.bot.problem = Some(problem));
                return;
            }
            Err(problem) => problem.to_string(),
        };
        warn!("Problem: {problem}");
        let setup = game.store.settings().setup(serial);
        let others = setup.accounts.iter().filter(|account| account.on).count() > 1;
        if let Some(id) = memory.fail(others) {
            let account = setup.accounts.iter().find(|account| account.id == id);
            let who = account.map_or_else(String::new, |account| game.called(account));
            game.shared
                .trouble(serial, format!("Can't play {who}: {problem}"));
        }
        shared.change(serial, |entry| {
            entry.bot.state = State::Waiting;
            entry.bot.doing = None;
            entry.bot.account = None;
            entry.bot.problem = Some(problem);
        });
        tokio::time::sleep(RETRY).await;
        reviver.revive(&setup).await;
        memory.problems += 1;
        // Going on didn't help, so the game itself may be the problem.
        if memory.problems.is_multiple_of(RESTARTS)
            && let Ok(device) = Device::open(game.adb.clone(), serial).await
            && device.stop(GAME).await.is_ok()
        {
            info!("Starting the game again, {RESTARTS} rounds failed in a row");
        }
    }
}

impl Memory {
    /// Gives the turn to an account, because the user wants it. Also during a break.
    fn play(&mut self, id: String) {
        self.away.forget(&id);
        self.limited.remove(&id);
        (self.pause, self.session) = (None, None);
        self.chosen = Some((id.clone(), Instant::now()));
        self.turn = Some((id, Instant::now()));
    }

    /// After something went wrong. If that's always with the same account, others can play. Who is
    /// put away for that.
    fn fail(&mut self, others: bool) -> Option<String> {
        if !std::mem::take(&mut self.tried) || !others {
            return None;
        }
        let (id, _) = self.turn.as_ref()?;
        let before = self.failed.take().filter(|(last, _)| last == id);
        let times = before.map_or(1, |(_, times)| times + 1);
        if times >= FAILS {
            self.away.skip(id, "It failed several times", Some(FAILED));
            return Some(id.clone());
        }
        self.failed = Some((id.clone(), times));
        None
    }

    /// Whether an account plays because the user wants it, for one turn.
    fn is_chosen(&mut self, account: &Account, options: &Options) -> bool {
        let minutes = account.minutes.unwrap_or(options.minutes);
        let turn = Duration::from_secs(u64::from(minutes) * 60);
        self.chosen
            .take_if(|(id, since)| *id != account.id || since.elapsed() > turn);
        self.chosen.is_some()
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
            warn!("{e}");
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
        let library = self.library.clone();
        let follows = async move {
            match library.follow(device).await {
                Ok(None) => {}
                Ok(Some(version)) => {
                    info!("Got the data of version {version}");
                }
                Err(e) => warn!("Can't get the new version's data: {e}"),
            }
        };
        tokio::spawn(follows.in_current_span());
    }

    async fn play(&self, memory: &mut Memory) -> Result<Over, Failure> {
        // Not before someone plays: opening the game ends it on the user's other devices.
        let mut open = None;
        loop {
            self.pause(open.as_mut()).await;
            let settings = self.store.settings();
            if let Some(id) = self.shared.bot(&self.serial).next {
                self.shared
                    .change(&self.serial, |entry| entry.bot.next = None);
                let account = settings.accounts().find(|account| account.id == id);
                let config = account.and_then(|account| settings.config(&account.config));
                if config.is_some_and(|config| config.starts_in(second_of_week()) == 0) {
                    memory.play(id);
                } else {
                    info!("This account can't play at this time");
                }
            }
            self.tell_waits(memory);
            let setup = settings.setup(&self.serial);
            let (account, config) = match turn(&settings, &setup, memory) {
                Turn::Play(account, config) => (account, config),
                Turn::Rest(why, time) => {
                    if self.visit(&mut open, &settings, &setup, memory).await? {
                        continue;
                    }
                    self.rest(open.as_mut(), memory, &settings, why, time)
                        .await?;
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
            memory.opened = true;
            let scripts = settings.scripts.iter();
            let scripts = scripts.map(|s| (s.id.clone(), s.text.clone())).collect();
            open.player.set_scripts(scripts);
            if memory.needs_break(&setup.options, &mut open.player) {
                continue;
            }
            let hours = |hours: u32| Duration::from_secs(u64::from(hours) * 60 * 60);
            let restart = setup.options.restart;
            if restart.is_some_and(|h| open.since.elapsed() > hours(h)) {
                info!("Closing the game and opening it again");
                open.close().await?;
            }
            if open.is_worn().await? {
                warn!("The device runs out of memory, opening the game again");
                open.close().await?;
            }
            let others = setup.accounts.iter().filter(|account| account.on).count() > 1;
            memory.tried = true;
            let problem = match self
                .round(open, account, memory, &setup.options, others)
                .instrument(info_span!("account", name = self.called(account)))
                .await
            {
                Ok(done) => {
                    (memory.failed, memory.tried) = (None, false);
                    memory.problems = 0;
                    memory.outdated = false;
                    self.note_turn(memory);
                    if let Round::Nothing(why) = done {
                        // It makes way, unless nobody else can play either.
                        // Once an upgrade is done there's something to do again.
                        let at = now();
                        let next = self.shared.works.next(&account.id, at);
                        let next = next.map(|next| Duration::from_millis(next - at));
                        memory.away.idle(&account.id, config, &why, next);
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
            info!("The game says: {}", dialog.message);
            // The message stays until it's opened again.
            open.close().await?;
            match recovery::after(dialog) {
                Recovery::Reload => self.wait("Opening the game again".into(), RETRY).await,
                Recovery::Elsewhere => {
                    // Whoever it is can change anything there.
                    memory.notes.clear();
                    let minutes = u64::from(config.recovery.elsewhere);
                    let time = Duration::from_secs(minutes * 60);
                    let why = "Played on another device";
                    self.leave(memory, others, why, time).await;
                }
                Recovery::Break(time) => self.leave(memory, others, &dialog.title, time).await,
                // The others go on. If it's still shown with them, nobody can be played.
                Recovery::Banned(problem) => {
                    let whose = memory.whose.clone();
                    let whose = whose.filter(|id| others && !memory.away.is_in_trouble(id));
                    let Some(id) = whose else {
                        return Ok(Over(problem));
                    };
                    memory.away.skip(&id, &problem, None);
                    self.shared.trouble(&self.serial, problem);
                }
                Recovery::Update => self.update(open, memory, &setup.options).await,
            }
        }
    }

    /// The game wants a newer version. Gets it if the user allows that, and looks again later
    /// otherwise: they may do it themselves.
    async fn update(&self, open: &mut Open, memory: &mut Memory, options: &Options) {
        let mut why = "The game needs an update".to_string();
        if options.update_game {
            match open.player.screen().update_game().await {
                Ok(()) => {
                    memory.outdated = false;
                    self.follow(open.player.screen().device.clone());
                    return;
                }
                Err(e) => why = format!("{why}. {e}"),
            }
        }
        // Once is enough.
        if !std::mem::replace(&mut memory.outdated, true) {
            self.shared.trouble(&self.serial, why);
        }
        self.wait("The game needs an update".into(), OUTDATED).await;
    }

    /// Opens an account's village, or says why that's not possible.
    async fn reach(
        &self,
        open: &mut Open,
        account: &Account,
        whose: &mut Option<String>,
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
            *whose = Some(account.id.clone());
            return Ok(None);
        }
        if is_fresh
            && known
                .as_ref()
                .is_some_and(|name| self.is_unique(account, name))
        {
            let seen = open.player.name().await?;
            if fits(&seen) == Match::Same {
                *whose = Some(account.id.clone());
                return Ok(None);
            }
        }
        let picture = read_picture(&self.store.picture_file(&account.id))?;
        for _ in 0..SWITCHES {
            let mut tapped = false;
            let there = open.player.switch_to(&picture, &mut tapped).await;
            if tapped {
                *whose = Some(account.id.clone());
            }
            if !there? {
                return Ok(Some("Not signed in any more"));
            }
            let seen = open.player.name().await?;
            let is_other = seen
                .as_ref()
                .is_some_and(|seen| self.is_others(account, seen));
            match (fits(&seen), &seen) {
                // A tap can do nothing, and then it's still the other village.
                (Match::Other, _) if is_other => continue,
                // Two can have the same name. Then it doesn't tell anything.
                (Match::Unclear, _) if is_other => {}
                (_, Some(seen)) => self.store.save_name(&account.id, seen)?,
                (_, None) => {}
            }
            info!("Switched to {}", self.called(account));
            return Ok(None);
        }
        Err("The game didn't switch the account".into())
    }

    /// Whether a name is the one of another account on the device.
    fn is_others(&self, account: &Account, seen: &Frame) -> bool {
        let accounts = self.store.settings().setup(&self.serial).accounts;
        let mut others = accounts.iter().filter(|other| other.id != account.id);
        others.any(|other| {
            let other = self.store.name(&other.id);
            other.is_some_and(|other| name::compare(&other, seen) == Match::Same)
        })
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

    /// What the user wants for an account, for as long as it should play.
    fn live(&self, account: &Account) -> Live {
        let (store, shared) = (self.store.clone(), self.shared.clone());
        let (serial, id) = (self.serial.clone(), account.id.clone());
        Live::new(move || {
            if shared.bot(&serial).pausing {
                return None;
            }
            let settings = store.settings();
            let mut accounts = settings.accounts();
            let account = accounts.find(|account| account.id == id && account.on)?;
            settings.config(&account.config).cloned()
        })
    }

    /// Waits for as long as the user wants it to. They may play in the meantime.
    async fn pause(&self, open: Option<&mut Open>) {
        if !self.shared.bot(&self.serial).pausing {
            return;
        }
        info!("Paused");
        self.shared.change(&self.serial, |entry| {
            entry.bot.state = State::Paused;
            entry.bot.doing = None;
            entry.bot.problem = None;
            entry.bot.until = None;
        });
        while self.shared.bot(&self.serial).pausing {
            tokio::time::sleep(PAUSED).await;
        }
        info!("Going on");
        self.shared
            .change(&self.serial, |entry| entry.bot.state = State::Starting);
        if let Some(open) = open {
            // Another village may be open by now.
            open.account = None;
        }
    }

    /// Waits until the user pauses it.
    async fn paused(&self) {
        while !self.shared.bot(&self.serial).pausing {
            tokio::time::sleep(PAUSED).await;
        }
    }

    /// Waits until the user changes something, or wants another account to play or a pause.
    async fn news(&self, settings: &Settings) {
        loop {
            tokio::time::sleep(GLANCES).await;
            let bot = self.shared.bot(&self.serial);
            let wants = bot.next.is_some() || bot.pausing;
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
                && !memory.away.is_in_trouble(&account.id)
                && config.is_some_and(|config| config.visits)
                && self.shared.works.is_done(&account.id, since, now)
        };
        let Some(account) = setup.accounts.iter().find(due) else {
            return Ok(false);
        };
        memory.visited.insert(account.id.clone(), now);
        info!("An upgrade is done, visiting {}", self.called(account));
        let open = match open {
            Some(open) => open,
            closed => closed.insert(self.open().await?),
        };
        memory.opened = true;
        if self
            .reach(open, account, &mut memory.whose)
            .await?
            .is_none()
        {
            open.account = Some(account.id.clone());
            self.shared.change(&self.serial, |entry| {
                entry.bot.account = Some(account.id.clone());
            });
            let mut notes = memory.notes.remove(&account.id).unwrap_or_default();
            open.player.swap_notes(&mut notes);
            let span = info_span!("account", name = self.called(account));
            let done = open
                .player
                .visit(&self.live(account))
                .instrument(span)
                .await;
            open.player.swap_notes(&mut notes);
            memory.notes.insert(account.id.clone(), notes);
            done?;
        }
        open.close().await?;
        memory.opened = false;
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
            warn!("Can't save who played: {e}");
        }
    }

    /// Everything for one village, up to one attack.
    async fn round(
        &self,
        open: &mut Open,
        account: &Account,
        memory: &mut Memory,
        options: &Options,
        others: bool,
    ) -> Result<Round, Failure> {
        let village = &account.id;
        if open.account.as_ref() != Some(village) {
            if let Some(why) = self.reach(open, account, &mut memory.whose).await? {
                memory.away.skip(village, why, Some(GONE));
                let who = self.called(account);
                self.shared.trouble(
                    &self.serial,
                    format!("{who}: {why}, trying again in an hour"),
                );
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
            .play_village(&mut open.player, account, memory, options, others)
            .await;
        open.player.swap_notes(&mut notes);
        if let Err(e) = self.store.save_waits(village, &notes.waits(), now()) {
            warn!("Can't save what waits: {e}");
        }
        memory.notes.insert(village.clone(), notes);
        done
    }

    async fn play_village(
        &self,
        player: &mut Player,
        account: &Account,
        memory: &mut Memory,
        options: &Options,
        others: bool,
    ) -> Result<Round, Failure> {
        let live = self.live(account);
        player.chores(&live, false).await?;
        let Some(config) = live.now() else {
            return Ok(Round::Played);
        };
        let today = self.shared.history.today(&account.id);
        let limit = if memory.is_chosen(account, options) {
            None
        } else {
            player.limit(&config, today).await?
        };
        let Some((limit, why)) = limit else {
            memory.limited.remove(&account.id);
            if !player.is_busy() {
                if !config.attacks() {
                    return Ok(Round::Nothing("attacks are off".into()));
                }
                player.attack(&live).await?;
                tokio::select! {
                    () = player.rest(config.farming.rest) => {}
                    () = self.paused() => {}
                }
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

    /// One village can't be played for some time. The others on the device go on.
    async fn leave(&self, memory: &mut Memory, others: bool, why: &str, time: Duration) {
        match memory.whose.clone().filter(|_| others) {
            Some(id) => {
                info!("{why}, playing the others until {}", clock(time));
                memory.away.skip(&id, why, Some(time));
            }
            None => self.wait(why.into(), time).await,
        }
    }

    /// Waits before going on, and tells why and until when.
    async fn wait(&self, why: String, time: Duration) {
        let problem = if time > Duration::from_secs(60) {
            format!("{why}, waiting until {}", clock(time))
        } else {
            why
        };
        info!("{problem}");
        self.shared.change(&self.serial, |entry| {
            entry.bot.state = State::Waiting;
            entry.bot.doing = None;
            entry.bot.problem = Some(problem);
        });
        let settings = self.store.settings();
        tokio::select! {
            () = tokio::time::sleep(time) => {}
            () = self.news(&settings) => {}
        }
    }

    /// Closes the game, and waits a minute or until someone plays again.
    async fn rest(
        &self,
        open: Option<&mut Open>,
        memory: &mut Memory,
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
            info!("{why} until {}", clock(time));
            if let Some(open) = open {
                open.close().await?;
            } else if memory.opened
                && let Ok(device) = Device::open(self.adb.clone(), &self.serial).await
            {
                // After an error it's still open.
                device.stop(GAME).await?;
            }
            memory.opened = false;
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
    let second = second_of_week();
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

/// The week begins on Monday.
pub fn second_of_week() -> u32 {
    let now = Local::now();
    let days = now.weekday().num_days_from_monday();
    days * 24 * 60 * 60 + now.num_seconds_from_midnight()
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

    #[test]
    fn only_an_account_that_was_tried_is_put_away() {
        let mut memory = Memory {
            turn: Some(("a".into(), Instant::now())),
            ..Memory::default()
        };
        // The device is gone, however often.
        for _ in 0..9 {
            assert_eq!(memory.fail(true), None);
        }
        let mut fail = |others| {
            memory.tried = true;
            memory.fail(others)
        };
        // Nobody else could play.
        assert!((0..9).all(|_| fail(false).is_none()));
        assert!(fail(true).is_none() && fail(true).is_none());
        assert_eq!(fail(true).as_deref(), Some("a"));
        assert!(memory.away.is_in_trouble("a"));
    }

    #[test]
    fn whoever_is_chosen_plays_for_one_turn() {
        let mut settings = Settings {
            version: 0,
            configs: Vec::new(),
            scripts: Vec::new(),
            devices: BTreeMap::new(),
        };
        settings.add_open("a");
        settings.add_open("b");
        let options = Options::default();
        let account = |serial| settings.setup(serial).accounts.remove(0);
        let mut memory = Memory::default();
        assert!(!memory.is_chosen(&account("a"), &options));
        memory.play(open_id("a"));
        assert!(memory.is_chosen(&account("a"), &options));
        // It's over once someone else plays.
        assert!(!memory.is_chosen(&account("b"), &options));
        assert!(!memory.is_chosen(&account("a"), &options));
    }
}
