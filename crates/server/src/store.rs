//! What's kept over a restart: configs, devices with their accounts, and the
//! accounts' pictures.

use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use coc_bot::config::{Breaks, Config};
use coc_game::Frame;
use coc_script::Village;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast;
use tracing::warn;
use utoipa::ToSchema;

use crate::api::Event;
use crate::older;
use crate::play::second_of_week;

const TURNS: &str = "turns.json";
const WAITS: &str = "chores.json";

/// Which kind of settings this version saves. Older ones have none, see `older`.
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Of this file, see `VERSION`.
    pub version: u32,
    pub configs: Vec<Named>,
    /// Attack scripts, for all configs.
    #[serde(default)]
    pub scripts: Vec<Script>,
    /// By serial, those the user added.
    pub devices: BTreeMap<String, Setup>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Named {
    pub id: String,
    /// Several accounts can share one with a name. Without, it's one account's own, and goes with
    /// it.
    #[schema(required)]
    pub name: Option<String>,
    pub config: Config,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub id: String,
    pub name: String,
    /// Where it plays.
    pub village: Village,
    /// In TypeScript.
    pub text: String,
}

/// A device: its accounts, and what counts for all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Setup {
    /// What the user calls the device. `None` shows its model.
    #[schema(required)]
    pub name: Option<String>,
    /// Either those the game can switch between, or only the one that's open. Without any, or if
    /// none is on, it isn't played: any village could be open.
    pub accounts: Vec<Account>,
    #[serde(flatten)]
    pub options: Options,
}

/// What counts for all accounts on a device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Options {
    /// How long each account plays before it's another one's turn.
    #[schema(minimum = 5, maximum = 1440)]
    pub minutes: u32,
    /// Breaks now and then, with the game closed.
    #[schema(required)]
    pub breaks: Option<Breaks>,
    /// Hours after which the game is closed and opened again. `None` never does.
    #[schema(required, minimum = 1, maximum = 48)]
    pub restart: Option<u32>,
    /// Whether the bot starts the device's emulator if it's off or hangs, as far as this
    /// computer can.
    pub start_emulator: bool,
    /// Whether the emulator's window is hidden while it runs.
    pub hide_emulator: bool,
    /// Whether the bot updates the game in the Play Store once it has to be.
    pub update_game: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub id: String,
    /// What the user calls it.
    #[serde(default)]
    #[schema(required)]
    pub name: Option<String>,
    /// Whether the bot plays it.
    pub on: bool,
    /// Whether it's just the village that's open. The game can't switch to those without
    /// Supercell ID.
    #[serde(default)]
    pub open: bool,
    /// How long it plays, if not as long as the device says.
    #[serde(default)]
    #[schema(required, minimum = 5, maximum = 1440)]
    pub minutes: Option<u32>,
    pub config: String,
    /// The id of one on another device that looks the same. Only one of them can play.
    #[serde(default)]
    #[schema(required)]
    pub twin: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            minutes: 60,
            breaks: None,
            restart: None,
            start_emulator: true,
            hide_emulator: false,
            update_game: false,
        }
    }
}

/// The id of the village that's open on a device.
pub fn open_id(serial: &str) -> String {
    format!("open {serial}")
}

/// Which config an account should have.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Use {
    /// One of its own, which starts as a copy.
    Own,
    /// One that has a name.
    Shared { id: String },
    /// Its own gets a name, so others can use it, too.
    Share { name: String },
}

impl Settings {
    /// A config by its id. Every account has one that's there.
    pub fn config(&self, id: &str) -> Option<&Config> {
        let mut configs = self.configs.iter();
        configs
            .find(|named| named.id == id)
            .map(|named| &named.config)
    }

    /// Whether it's within an account's playing times.
    pub fn plays_now(&self, id: &str) -> bool {
        let account = self.accounts().find(|account| account.id == id);
        let config = account.and_then(|account| self.config(&account.config));
        config.is_some_and(|config| config.starts_in(second_of_week()) == 0)
    }

    pub fn accounts(&self) -> impl Iterator<Item = &Account> {
        self.devices.values().flat_map(|setup| &setup.accounts)
    }

    pub fn account_mut(&mut self, id: &str) -> Option<&mut Account> {
        let mut all = self
            .devices
            .values_mut()
            .flat_map(|setup| &mut setup.accounts);
        all.find(|account| account.id == id)
    }

    /// A new config of someone's own. Its id.
    fn own(&mut self, config: Config) -> String {
        let id = id();
        self.configs.push(Named {
            id: id.clone(),
            name: None,
            config,
        });
        id
    }

    /// Adds the village that's open on a device, with default settings.
    pub fn add_open(&mut self, serial: &str) {
        if !self.setup(serial).accounts.is_empty() {
            return;
        }
        // The one from here can be on another device by now.
        let id = Some(open_id(serial)).filter(|id| self.account_mut(id).is_none());
        let account = Account {
            id: id.unwrap_or_else(self::id),
            name: None,
            on: true,
            open: true,
            minutes: None,
            config: self.own(Config::default()),
            twin: None,
        };
        let setup = self.devices.entry(serial.into()).or_default();
        setup.accounts.push(account);
    }

    /// `false` if there's no such account or config.
    pub fn use_config(&mut self, account: &str, which: Use) -> bool {
        let Some(now) = self
            .account_mut(account)
            .map(|account| account.config.clone())
        else {
            return false;
        };
        let Some(at) = self.configs.iter().position(|named| named.id == now) else {
            return false;
        };
        let next = match which {
            Use::Own if self.configs[at].name.is_none() => return true,
            Use::Own => self.own(self.configs[at].config.clone()),
            Use::Shared { id } => {
                let shared = |named: &Named| named.id == id && named.name.is_some();
                if !self.configs.iter().any(shared) {
                    return false;
                }
                id
            }
            Use::Share { name } => {
                let config = self.configs[at].config.clone();
                let id = self.own(config);
                if let Some(named) = self.configs.last_mut() {
                    named.name = Some(name);
                }
                id
            }
        };
        if let Some(account) = self.account_mut(account) {
            account.config = next;
        }
        self.tidy();
        true
    }

    /// Makes an account go on where another one was found, with its id, name and settings. `false`
    /// if one isn't there, or both are on the same device.
    pub fn take_over(&mut self, found: &str, from: &str) -> bool {
        let place = |id: &str| {
            self.devices.iter().find_map(|(serial, setup)| {
                let at = setup.accounts.iter().position(|one| one.id == id)?;
                Some((serial.clone(), at))
            })
        };
        let (Some((here, at)), Some((there, old))) = (place(found), place(from)) else {
            return false;
        };
        if here == there {
            return false;
        }
        let Some(before) = self.devices.get_mut(&there) else {
            return false;
        };
        let old = before.accounts.remove(old);
        if let Some(setup) = self.devices.get_mut(&here) {
            let found = &mut setup.accounts[at];
            *found = Account {
                name: old.name.or(found.name.take()),
                on: old.on || found.on,
                // How it's opened depends on the device.
                open: found.open,
                twin: None,
                ..old
            };
        }
        self.tidy();
        true
    }

    /// Drops those of someone's own that nobody has any more.
    pub fn tidy(&mut self) {
        let there: Vec<String> = self.accounts().map(|one| one.id.clone()).collect();
        let all = self.devices.values_mut();
        for account in all.flat_map(|setup| &mut setup.accounts) {
            account.twin.take_if(|twin| !there.contains(twin));
        }
        let used: Vec<String> = self.accounts().map(|one| one.config.clone()).collect();
        self.configs
            .retain(|named| named.name.is_some() || used.contains(&named.id));
    }

    /// Whose settings have a script, as the user knows them.
    pub fn who_plays_with(&self, script: &str) -> Vec<String> {
        let has = |config: &Config| {
            let mut rules = config.farming.rules.iter();
            rules.any(|rule| rule.script.as_deref() == Some(script))
                || config.farming.ranked_script.as_deref() == Some(script)
                || config.builder.script.as_deref() == Some(script)
        };
        let owner = |id: &str| {
            let (serial, setup, at) = self.devices.iter().find_map(|(serial, setup)| {
                let mut accounts = setup.accounts.iter();
                let at = accounts.position(|account| account.config == id)?;
                Some((serial, setup, at))
            })?;
            let device = setup.name.as_ref().unwrap_or(serial);
            let own = setup.accounts[at].name.clone();
            Some(own.unwrap_or_else(|| match setup.accounts.len() {
                1 => device.clone(),
                _ => format!("account {} on {device}", at + 1),
            }))
        };
        let using = self.configs.iter().filter(|named| has(&named.config));
        using
            .filter_map(|named| named.name.clone().or_else(|| owner(&named.id)))
            .collect()
    }

    pub fn setup(&self, serial: &str) -> Setup {
        self.devices.get(serial).cloned().unwrap_or_default()
    }

    /// What's wrong, if it can't be used.
    fn problem(&self) -> Option<&'static str> {
        let named = |name: &str| !name.trim().is_empty();
        let configs = || self.configs.iter().map(|named| &named.config);
        let script_known = |id: &Option<String>, village: Village| {
            let mut scripts = self.scripts.iter();
            id.as_ref()
                .is_none_or(|id| scripts.any(|s| s.id == *id && s.village == village))
        };
        let scripts_known = |config: &Config| {
            let mut rules = config.farming.rules.iter();
            rules.all(|rule| script_known(&rule.script, Village::Home))
                && script_known(&config.farming.ranked_script, Village::Home)
                && script_known(&config.builder.script, Village::Builder)
        };
        let fine = |minutes: u32| (5..=1440).contains(&minutes);
        let lengths = self.devices.values().map(|setup| setup.options.minutes);
        let lengths = lengths.chain(self.accounts().filter_map(|account| account.minutes));
        let options = || self.devices.values().map(|setup| &setup.options);
        let checks = [
            (
                self.configs
                    .iter()
                    .filter_map(|one| one.name.as_ref())
                    .all(|name| named(name)),
                "Shared settings need a name",
            ),
            (
                self.scripts.iter().all(|script| named(&script.name)),
                "A script needs a name",
            ),
            (
                configs().all(scripts_known),
                "This script is still used, or it isn't there",
            ),
            (
                self.accounts()
                    .all(|account| self.config(&account.config).is_some()),
                "These settings are still used",
            ),
            (
                lengths.into_iter().all(fine),
                "Accounts play for 5 minutes to a day",
            ),
            (
                options().all(|one| one.breaks.is_none_or(|breaks| breaks.is_fine())),
                "A break takes at least a minute, and there's a minute between two",
            ),
            (
                options().all(|one| one.restart.is_none_or(|hours| (1..=48).contains(&hours))),
                "The game restarts every 1 to 48 hours",
            ),
        ];
        let wrong = checks.into_iter().find(|(fine, _)| !fine);
        wrong
            .map(|(_, problem)| problem)
            .or_else(|| configs().find_map(Config::problem))
    }
}

pub struct Store {
    folder: PathBuf,
    events: broadcast::Sender<Event>,
    settings: Mutex<Settings>,
}

#[derive(Debug)]
pub enum Refused {
    /// Why it can't be like that, for the user.
    Wrong(String),
    Lost(io::Error),
}

impl From<io::Error> for Refused {
    fn from(e: io::Error) -> Self {
        Self::Lost(e)
    }
}

/// All settings and accounts in one file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    /// The version that made it.
    pub castellan: String,
    /// See `Settings`. It can be from an older version.
    #[schema(value_type = Object)]
    pub settings: Value,
    /// The accounts' cards in the game's list as PNG, in hex, by their ids.
    pub pictures: BTreeMap<String, String>,
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u32>> = text.chars().map(|c| c.to_digit(16)).collect();
    let digits = digits.filter(|digits| digits.len() % 2 == 0)?;
    Some(
        digits
            .chunks(2)
            .map(|two| (two[0] * 16 + two[1]) as u8)
            .collect(),
    )
}

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            warn!("Can't remove {}: {e}", self.0.display());
        }
    }
}

impl Store {
    /// Settings that can't be read are an error, so they aren't overwritten.
    pub fn open(folder: PathBuf, events: broadcast::Sender<Event>) -> io::Result<Self> {
        std::fs::create_dir_all(folder.join("accounts"))?;
        let settings = match std::fs::read(folder.join("settings.json")) {
            Ok(text) => {
                let wrong = |e| io::Error::other(format!("settings.json: {e}"));
                let old: Value = serde_json::from_slice(&text).map_err(wrong)?;
                // Devices without an entry could be played before 0.3.
                let playing = std::fs::read(folder.join("playing.json")).unwrap_or_default();
                let playing: Vec<String> = serde_json::from_slice(&playing).unwrap_or_default();
                let new = older::update(old.clone(), &playing);
                if new != old {
                    // Older versions can't read it any more.
                    let copy = folder.join("settings-before-0.3.json");
                    if !copy.exists() {
                        write(&copy, &text)?;
                    }
                }
                serde_json::from_value(new).map_err(wrong)?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Settings {
                version: VERSION,
                configs: Vec::new(),
                scripts: Vec::new(),
                devices: BTreeMap::new(),
            },
            Err(e) => return Err(e),
        };
        if let Some(problem) = settings.problem() {
            return Err(io::Error::other(format!("settings.json: {problem}")));
        }
        let store = Self {
            folder,
            events,
            settings: Mutex::new(settings),
        };
        store.save(&store.settings())?;
        Ok(store)
    }

    pub fn settings(&self) -> Settings {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        self.settings.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Changes the settings and saves them, or leaves them as they are.
    pub fn change<T>(
        &self,
        change: impl FnOnce(&mut Settings) -> Result<T, Refused>,
    ) -> Result<T, Refused> {
        // Locked until it's saved, so it's one change at a time.
        let mut current = self.lock();
        let mut settings = current.clone();
        let out = change(&mut settings)?;
        if let Some(problem) = settings.problem() {
            return Err(Refused::Wrong(problem.into()));
        }
        self.save(&settings)?;
        *current = settings;
        // Nobody may listen.
        let _ = self.events.send(Event::Settings);
        Ok(out)
    }

    fn save(&self, settings: &Settings) -> io::Result<()> {
        let text = serde_json::to_vec_pretty(settings)?;
        write(&self.folder.join("settings.json"), &text)
    }

    pub fn picture_file(&self, account: &str) -> PathBuf {
        self.account_file(account, ".png")
    }

    /// Ids of open villages have an address in them, which can't be in every file's name.
    fn account_file(&self, account: &str, end: &str) -> PathBuf {
        let name = account.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        self.folder.join("accounts").join(name + end)
    }

    /// How the village's name looked when it was sure whose it was.
    pub fn name(&self, account: &str) -> Option<Frame> {
        read_picture(&self.account_file(account, "-name.png")).ok()
    }

    pub fn save_name(&self, account: &str, name: &Frame) -> io::Result<()> {
        write(&self.account_file(account, "-name.png"), &png(name)?)
    }

    /// Whichever village is open next is the right one then.
    pub fn forget_name(&self, account: &str) -> io::Result<()> {
        match std::fs::remove_file(self.account_file(account, "-name.png")) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Notices accounts that are on another device, too.
    fn find_twins(&self, settings: &Settings, serial: &str, accounts: &mut [Account]) {
        let picture = |account: &Account| read_picture(&self.picture_file(&account.id)).ok();
        let others = settings
            .devices
            .iter()
            .filter(|(other, _)| *other != serial);
        let others = others.flat_map(|(_, setup)| &setup.accounts);
        let others = others.filter_map(|other| Some((&other.id, picture(other)?)));
        let others: Vec<_> = others.collect();
        for account in accounts {
            let own = picture(account);
            let same = |other: &&(&String, Frame)| {
                let own = own.as_ref();
                own.is_some_and(|own| coc_vision::screens::accounts::similar(own, &other.1))
            };
            account.twin = others.iter().find(same).map(|(id, _)| (*id).clone());
        }
    }

    /// Everything that's needed to go on with another computer.
    pub fn backup(&self) -> Backup {
        let settings = self.settings();
        let read = |file: PathBuf| std::fs::read(file).ok().map(|data| hex(&data));
        let pictures = settings.accounts().filter_map(|account| {
            let picture = read(self.picture_file(&account.id))?;
            Some((account.id.clone(), picture))
        });
        Backup {
            castellan: env!("CARGO_PKG_VERSION").into(),
            pictures: pictures.collect(),
            settings: serde_json::to_value(&settings).unwrap_or_default(),
        }
    }

    /// Replaces all settings and accounts.
    pub fn restore(&self, backup: Backup) -> Result<(), Refused> {
        let wrong = || Refused::Wrong("This isn't a backup".into());
        let new = older::update(backup.settings, &[]);
        let new: Settings = serde_json::from_value(new).map_err(|_| wrong())?;
        let mut pictures = Vec::new();
        for account in new.accounts() {
            let picture = backup.pictures.get(&account.id);
            // Without it an account couldn't be found in the game.
            if picture.is_none() && !account.open {
                return Err(wrong());
            }
            if let Some(picture) = picture {
                let data = unhex(picture).ok_or_else(wrong)?;
                read_png(&data[..]).map_err(|_| wrong())?;
                pictures.push((account.id.clone(), data));
            }
        }
        self.change(|settings| {
            // Names look different on other screens.
            for account in new.accounts() {
                self.forget_name(&account.id)?;
            }
            for (id, data) in &pictures {
                write(&self.picture_file(id), data)?;
            }
            *settings = new;
            Ok(())
        })
    }

    /// See `Settings::take_over`. The history belongs to the id, so it comes along.
    pub fn take_over(&self, found: &str, from: &str) -> Result<bool, Refused> {
        self.change(|settings| {
            if !settings.take_over(found, from) {
                return Ok(false);
            }
            // How it looks here counts from now on.
            self.forget_name(from)?;
            self.forget_name(found)?;
            let (here, there) = (self.picture_file(found), self.picture_file(from));
            match std::fs::rename(here, there) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(true),
            }
        })
    }

    /// Adds the accounts that aren't known yet, switched off and with default settings.
    pub fn add_accounts(&self, serial: &str, pictures: &[Frame]) -> Result<(), Refused> {
        self.change(|settings| {
            let mut accounts = settings.setup(serial).accounts;
            // A single one is the village that was open until now, so it goes on being that one.
            let open = accounts.iter().position(|account| account.open);
            let open = open.map(|at| accounts.remove(at));
            if let (Some(open), [picture]) = (&open, pictures) {
                write(&self.picture_file(&open.id), &png(picture)?)?;
                accounts.push(Account {
                    open: false,
                    ..open.clone()
                });
            } else if let Some(open) = &open {
                // Which of them it was isn't known. Its settings stay, if there are any.
                let own = settings
                    .configs
                    .iter_mut()
                    .find(|named| named.id == open.config);
                if let Some(own) = own.filter(|own| own.config != Config::default()) {
                    own.name.get_or_insert_with(|| "Before".into());
                }
            }
            let known: Vec<Frame> = accounts
                .iter()
                .filter_map(|account| read_picture(&self.picture_file(&account.id)).ok())
                .collect();
            for picture in pictures {
                let same = |known| coc_vision::screens::accounts::same(known, picture);
                if known.iter().any(same) {
                    continue;
                }
                let account = Account {
                    id: id(),
                    name: None,
                    on: false,
                    open: false,
                    minutes: None,
                    config: settings.own(Config::default()),
                    twin: None,
                };
                write(&self.picture_file(&account.id), &png(picture)?)?;
                accounts.push(account);
            }
            self.find_twins(settings, serial, &mut accounts);
            settings.devices.entry(serial.into()).or_default().accounts = accounts;
            settings.tidy();
            Ok(())
        })
    }

    /// When each account played last, in milliseconds since 1970. If that can't be read, all
    /// have waited as long.
    pub fn turns(&self) -> HashMap<String, u64> {
        let text = std::fs::read(self.folder.join(TURNS)).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    pub fn save_turn(&self, account: &str, at: u64) -> io::Result<()> {
        // Devices can do it at the same time.
        let _own = self.lock();
        let mut all = self.turns();
        all.insert(account.into(), at);
        write(&self.folder.join(TURNS), &serde_json::to_vec(&all)?)
    }

    /// How many milliseconds chores of each account still wait, for `Notes::wait`.
    pub fn waits(&self, now: u64) -> HashMap<String, BTreeMap<String, u64>> {
        let mut all = self.waiting();
        for waits in all.values_mut() {
            waits.retain(|_, until| *until > now);
            waits.values_mut().for_each(|until| *until -= now);
        }
        all
    }

    /// By accounts and chores, in milliseconds since 1970. Without it all are due.
    fn waiting(&self) -> HashMap<String, BTreeMap<String, u64>> {
        let text = std::fs::read(self.folder.join(WAITS)).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    pub fn save_waits(
        &self,
        account: &str,
        waits: &BTreeMap<String, u64>,
        now: u64,
    ) -> io::Result<()> {
        let _own = self.lock();
        let mut all = self.waiting();
        let until = waits
            .iter()
            .map(|(chore, time)| (chore.clone(), now + time));
        all.insert(account.into(), until.collect());
        write(&self.folder.join(WAITS), &serde_json::to_vec(&all)?)
    }

    /// An empty folder for something large, which is gone once it's dropped.
    pub fn scratch(&self) -> io::Result<Scratch> {
        let folder = self.folder.join(format!("scratch-{}", id()));
        std::fs::create_dir(&folder)?;
        Ok(Scratch(folder))
    }

    /// The key that signs sessions, made on the first start.
    pub fn key(&self) -> io::Result<[u8; 32]> {
        let file = self.folder.join("secret.key");
        if let Ok(key) = std::fs::read(&file)
            && let Ok(key) = key.try_into()
        {
            return Ok(key);
        }
        let mut key = [0; 32];
        getrandom::fill(&mut key).map_err(io::Error::other)?;
        write_secret(&file, &key)?;
        Ok(key)
    }
}

/// Like `write`, but only the user can read it, right from the start.
pub fn write_secret(file: &Path, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let new = file.with_extension("new");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut out = options.mode(0o600).open(&new)?;
        // It may be there from before, with other permissions.
        out.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        out.write_all(data)?;
    }
    #[cfg(not(unix))]
    options.open(&new)?.write_all(data)?;
    std::fs::rename(&new, file)
}

/// Never leaves half a file.
pub fn write(file: &Path, data: &[u8]) -> io::Result<()> {
    let new = file.with_extension("new");
    std::fs::write(&new, data)?;
    std::fs::rename(&new, file)
}

pub fn id() -> String {
    let mut id = [0; 6];
    getrandom::fill(&mut id).expect("the system has random numbers");
    id.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn png(picture: &Frame) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut png = png::Encoder::new(&mut out, picture.width as u32, picture.height as u32);
    png.set_color(png::ColorType::Rgb);
    let mut writer = png.write_header().map_err(io::Error::other)?;
    writer
        .write_image_data(&picture.pixels)
        .map_err(io::Error::other)?;
    writer.finish().map_err(io::Error::other)?;
    Ok(out)
}

pub fn read_picture(file: &Path) -> io::Result<Frame> {
    read_png(io::BufReader::new(std::fs::File::open(file)?))
}

fn read_png(from: impl io::Read) -> io::Result<Frame> {
    let mut data = Vec::new();
    io::Read::read_to_end(&mut { from }, &mut data)?;
    let mut reader = png::Decoder::new(io::Cursor::new(data))
        .read_info()
        .map_err(io::Error::other)?;
    let size = reader.output_buffer_size();
    let mut pixels = vec![0; size.ok_or_else(|| io::Error::other("a huge picture"))?];
    let info = reader.next_frame(&mut pixels).map_err(io::Error::other)?;
    if info.color_type != png::ColorType::Rgb {
        return Err(io::Error::other("a picture that isn't RGB"));
    }
    Ok(Frame::new(
        info.width as usize,
        info.height as usize,
        pixels,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("coc-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn settings_survive_a_restart() {
        let folder = folder("restart");
        let store = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        store
            .change(|settings| {
                settings.add_open("a");
                settings.configs[0].config.farming.on = false;
                Ok(())
            })
            .unwrap();
        store.save_turn("x", 5).unwrap();
        let key = store.key().unwrap();
        let again = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        assert_eq!(again.settings(), store.settings());
        assert_eq!(again.key().unwrap(), key);
        assert_eq!(again.turns()["x"], 5);
        // There was nothing to carry over.
        assert!(!folder.join("settings-before-0.3.json").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn old_settings_are_kept_as_a_copy() {
        let folder = folder("older");
        std::fs::create_dir_all(&folder).unwrap();
        let old = r#"{ "configs": [{ "id": "one", "name": "Default", "config": {} }],
            "devices": { "a": { "accounts": [] } } }"#;
        std::fs::write(folder.join("settings.json"), old).unwrap();
        std::fs::write(folder.join("playing.json"), r#"["b"]"#).unwrap();
        let store = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        let ids: Vec<_> = store
            .settings()
            .accounts()
            .map(|one| one.id.clone())
            .collect();
        assert_eq!(ids, ["open a", "open b"]);
        let copy = folder.join("settings-before-0.3.json");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), old);
        Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        assert_eq!(std::fs::read_to_string(copy).unwrap(), old);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn accounts_share_settings_or_have_their_own() {
        let mut settings = Settings {
            version: VERSION,
            configs: Vec::new(),
            scripts: Vec::new(),
            devices: BTreeMap::new(),
        };
        for serial in ["a", "b"] {
            settings.add_open(serial);
        }
        let of =
            |settings: &Settings, serial: &str| settings.setup(serial).accounts[0].config.clone();
        let (a, b) = (open_id("a"), open_id("b"));
        assert_ne!(of(&settings, "a"), of(&settings, "b"));
        // One gets a name, and the other joins. Its own is gone then.
        settings.configs[0].config.farming.on = false;
        assert!(settings.use_config(
            &a,
            Use::Share {
                name: "Farm".into()
            }
        ));
        let farm = of(&settings, "a");
        assert!(settings.use_config(&b, Use::Shared { id: farm.clone() }));
        assert_eq!(
            (of(&settings, "b"), settings.configs.len()),
            (farm.clone(), 1)
        );
        // Its own starts as a copy.
        assert!(settings.use_config(&b, Use::Own));
        let own = of(&settings, "b");
        assert!(!settings.config(&own).unwrap().farming.on);
        assert!(settings.use_config(&b, Use::Own) && of(&settings, "b") == own);
        // Nobody can take someone's own, or one that isn't there.
        assert!(!settings.use_config(&a, Use::Shared { id: own }));
        assert!(!settings.use_config("x", Use::Own));
        // A shared one stays without anyone.
        settings.devices.clear();
        settings.tidy();
        assert_eq!(settings.configs.len(), 1);
        assert_eq!(settings.configs[0].id, farm);
        assert_eq!(settings.problem(), None);
    }

    #[test]
    fn says_who_plays_with_a_script() {
        let mut settings = Settings {
            version: VERSION,
            configs: Vec::new(),
            scripts: Vec::new(),
            devices: BTreeMap::new(),
        };
        for serial in ["a", "b"] {
            settings.add_open(serial);
        }
        settings.configs[0].config.builder.script = Some("s".into());
        assert_eq!(settings.who_plays_with("s"), ["a"]);
        settings.account_mut(&open_id("a")).unwrap().name = Some("Main".into());
        assert_eq!(settings.who_plays_with("s"), ["Main"]);
        settings.use_config(
            &open_id("a"),
            Use::Share {
                name: "Farm".into(),
            },
        );
        assert_eq!(settings.who_plays_with("s"), ["Farm"]);
        assert!(settings.who_plays_with("x").is_empty());
    }

    #[test]
    fn an_account_moves_to_another_device() {
        let folder = folder("moves");
        let store = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        let card = |size: usize| {
            let pixel = |i: usize| {
                if (20..60).contains(&(i % 200)) {
                    0
                } else {
                    255
                }
            };
            let pixels = (0..200 * 93).flat_map(|i| [pixel(i); 3]).collect();
            let small = Frame::new(200, 93, pixels);
            let to = (200 * size, 93 * size);
            let large = coc_vision::pixels::resize::shrink(&small, (200, 93), to);
            Frame::new(to.0, to.1, large)
        };
        let add = |serial: &str| {
            let done = store.change(|settings| {
                settings.add_open(serial);
                Ok(())
            });
            done.unwrap();
        };
        let only = |serial: &str| store.settings().setup(serial).accounts.remove(0);
        add("a");
        store.add_accounts("a", &[card(1)]).unwrap();
        let old = only("a");
        store
            .change(|settings| {
                settings.account_mut(&old.id).unwrap().name = Some("Main".into());
                settings.configs[0].config.farming.on = false;
                Ok(())
            })
            .unwrap();
        // The other screen is twice as large.
        add("b");
        store.add_accounts("b", &[card(2)]).unwrap();
        let found = only("b");
        assert_eq!(found.twin.as_ref(), Some(&old.id));
        assert!(!store.take_over(&found.id, &found.id).unwrap());
        assert!(!store.take_over(&found.id, "x").unwrap());
        assert!(store.take_over(&found.id, &old.id).unwrap());
        let moved = only("b");
        assert_eq!((&moved.id, &moved.config), (&old.id, &old.config));
        assert_eq!((moved.name.as_deref(), &moved.twin), (Some("Main"), &None));
        let settings = store.settings();
        assert!(settings.setup("a").accounts.is_empty());
        assert_eq!(settings.configs.len(), 1);
        assert!(!settings.configs[0].config.farming.on);
        let picture = read_picture(&store.picture_file(&moved.id)).unwrap();
        assert_eq!(picture.width, 400);
        assert!(!store.picture_file(&found.id).exists());
        // Whatever is open on the first one now is someone else.
        add("a");
        assert_ne!(only("a").id, moved.id);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_backup_brings_everything_back() {
        let (one, two) = (folder("backup"), folder("restored"));
        let open = |folder: &PathBuf| Store::open(folder.clone(), broadcast::Sender::new(8));
        let store = open(&one).unwrap();
        let picture = Frame::new(200, 93, vec![200; 200 * 93 * 3]);
        store.add_accounts("a", &[picture]).unwrap();
        let backup = serde_json::to_string(&store.backup()).unwrap();
        let other = open(&two).unwrap();
        other
            .restore(serde_json::from_str(&backup).unwrap())
            .unwrap();
        assert_eq!(other.settings(), store.settings());
        let id = &store.settings().setup("a").accounts[0].id;
        let same = |store: &Store| std::fs::read(store.picture_file(id)).unwrap();
        assert_eq!(same(&other), same(&store));
        // Something else changes nothing.
        let mut broken: Backup = serde_json::from_str(&backup).unwrap();
        broken.pictures.insert(id.clone(), "00".into());
        assert!(matches!(store.restore(broken), Err(Refused::Wrong(_))));
        let mut without: Backup = serde_json::from_str(&backup).unwrap();
        without.pictures.clear();
        assert!(matches!(store.restore(without), Err(Refused::Wrong(_))));
        assert_eq!(unhex("0g"), None);
        for folder in [one, two] {
            std::fs::remove_dir_all(folder).unwrap();
        }
    }

    #[test]
    fn used_settings_cant_go() {
        let folder = folder("used");
        let store = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        store
            .change(|settings| {
                settings.add_open("a");
                Ok(())
            })
            .unwrap();
        let before = store.settings();
        let removed = store.change(|settings| {
            settings.configs.clear();
            Ok(())
        });
        assert!(matches!(removed, Err(Refused::Wrong(_))));
        assert_eq!(store.settings(), before);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn accounts_are_added_once_and_off() {
        let folder = folder("accounts");
        let store = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        // Two cards with a different dark part.
        let card = |from: usize| {
            let pixel = |i: usize| {
                if (from..from + 40).contains(&(i % 200)) {
                    0
                } else {
                    255
                }
            };
            let pixels = (0..200 * 93).flat_map(|i| [pixel(i); 3]);
            Frame::new(200, 93, pixels.collect())
        };
        store.add_accounts("a", &[card(10)]).unwrap();
        let first = store.settings().setup("a").accounts;
        store.add_accounts("a", &[card(100), card(10)]).unwrap();
        let accounts = store.settings().setup("a").accounts;
        assert_eq!((accounts.len(), &accounts[0]), (2, &first[0]));
        assert!(accounts.iter().all(|account| !account.on && !account.open));
        // The open village goes on as the only account there is.
        let open = |serial: &str| {
            store
                .change(|settings| {
                    settings.add_open(serial);
                    settings.configs.last_mut().unwrap().config.farming.on = false;
                    Ok(())
                })
                .unwrap();
        };
        open("b");
        store.add_accounts("b", &[card(10)]).unwrap();
        let settings = store.settings();
        let [account] = &settings.setup("b").accounts[..] else {
            panic!("more than one")
        };
        assert!(account.on && !account.open && account.id == open_id("b"));
        // With several it isn't clear which one it was. Its settings stay.
        open("c");
        store.add_accounts("c", &[card(10), card(100)]).unwrap();
        let settings = store.settings();
        assert_eq!(settings.setup("c").accounts.len(), 2);
        let before = settings.configs.iter().find(|one| one.name.is_some());
        assert!(!before.unwrap().config.farming.on);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
