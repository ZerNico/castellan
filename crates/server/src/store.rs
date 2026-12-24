//! What's kept over a restart: configs, devices with their accounts, and the
//! accounts' pictures.

use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use coc_bot::config::Config;
use coc_game::Frame;
use coc_script::Village;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use utoipa::ToSchema;

use crate::api::Event;
use crate::older;

const TURNS: &str = "turns.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// There's always one at least.
    pub configs: Vec<Named>,
    /// Attack scripts, for all configs.
    #[serde(default)]
    pub scripts: Vec<Script>,
    /// By serial. Those without an entry are as `Setup::default` says.
    pub devices: BTreeMap<String, Setup>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Named {
    pub id: String,
    pub name: String,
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

/// How a device is played.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Setup {
    /// What the user calls the device. `None` shows its serial.
    #[schema(required)]
    pub name: Option<String>,
    /// The config of accounts that don't have their own. `None` is the first.
    #[schema(required)]
    pub config: Option<String>,
    /// Those signed in on the device. Without any the bot plays the village that's
    /// open. If there are some and none is on, it refuses to play.
    pub accounts: Vec<Account>,
    /// Without accounts, whether it plays the village that's open. Not after the last one was
    /// removed: any other could be open by then.
    pub open: bool,
    /// How long each account plays before it's the next one's turn.
    #[schema(minimum = 5, maximum = 1440)]
    pub minutes: u32,
    /// Whether the bot starts the device's emulator if it's off or hangs, as far as this
    /// computer can.
    pub start_emulator: bool,
    /// Whether the emulator's window is hidden while it runs.
    pub hide_emulator: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub id: String,
    /// Whether the bot plays it.
    pub on: bool,
    #[schema(required)]
    pub config: Option<String>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            name: None,
            config: None,
            accounts: Vec::new(),
            open: true,
            minutes: 60,
            start_emulator: true,
            hide_emulator: false,
        }
    }
}

impl Settings {
    /// A config by its id, or the first one.
    pub fn config(&self, id: Option<&String>) -> &Config {
        let named = self.configs.iter().find(|named| Some(&named.id) == id);
        &named.unwrap_or(&self.configs[0]).config
    }

    pub fn setup(&self, serial: &str) -> Setup {
        self.devices.get(serial).cloned().unwrap_or_default()
    }

    /// What's wrong, if it can't be used.
    fn problem(&self) -> Option<&'static str> {
        let named = |name: &str| !name.trim().is_empty();
        let configs = || self.configs.iter().map(|named| &named.config);
        let known = |id: &Option<String>| {
            let mut configs = self.configs.iter();
            id.as_ref()
                .is_none_or(|id| configs.any(|named| named.id == *id))
        };
        let script_known = |id: &Option<String>, village: Village| {
            let mut scripts = self.scripts.iter();
            id.as_ref()
                .is_none_or(|id| scripts.any(|s| s.id == *id && s.village == village))
        };
        let scripts_known = |config: &Config| {
            let mut rules = config.farming.rules.iter();
            rules.all(|rule| script_known(&rule.script, Village::Home))
                && script_known(&config.builder.script, Village::Builder)
        };
        let setup_ok = |setup: &Setup| {
            known(&setup.config) && setup.accounts.iter().all(|account| known(&account.config))
        };
        let checks = [
            (!self.configs.is_empty(), "There has to be a config"),
            (
                self.configs.iter().all(|config| named(&config.name)),
                "A config needs a name",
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
                self.devices.values().all(setup_ok),
                "This config is still used",
            ),
            (
                self.devices
                    .values()
                    .all(|setup| (5..=1440).contains(&setup.minutes)),
                "Accounts play for 5 minutes to a day",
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

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            eprintln!("can't remove {}: {e}", self.0.display());
        }
    }
}

impl Store {
    /// Settings that can't be read are an error, so they aren't overwritten.
    pub fn open(folder: PathBuf, events: broadcast::Sender<Event>) -> io::Result<Self> {
        std::fs::create_dir_all(folder.join("accounts"))?;
        let settings = match std::fs::read(folder.join("settings.json")) {
            Ok(text) => serde_json::from_slice(&text)
                .and_then(|settings| serde_json::from_value(older::update(settings)))
                .map_err(|e| io::Error::other(format!("settings.json: {e}")))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Settings {
                configs: vec![Named {
                    id: id(),
                    name: "Default".into(),
                    config: Config::default(),
                }],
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
        // The first config keeps its id from the start.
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
        self.folder.join("accounts").join(format!("{account}.png"))
    }

    /// Adds the accounts that aren't known yet, switched off.
    pub fn add_accounts(&self, serial: &str, pictures: &[Frame]) -> Result<(), Refused> {
        self.change(|settings| {
            let setup = settings.devices.entry(serial.into()).or_default();
            let known: Vec<Frame> = setup
                .accounts
                .iter()
                .filter_map(|account| read_picture(&self.picture_file(&account.id)).ok())
                .collect();
            for picture in pictures {
                if known
                    .iter()
                    .any(|known| coc_vision::screens::accounts::same(known, picture))
                {
                    continue;
                }
                let account = Account {
                    id: id(),
                    on: false,
                    config: None,
                };
                write(&self.picture_file(&account.id), &png(picture)?)?;
                setup.accounts.push(account);
                setup.open = false;
            }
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
    let file = io::BufReader::new(std::fs::File::open(file)?);
    let mut reader = png::Decoder::new(file)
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
        let first = store.settings().configs[0].id.clone();
        store
            .change(|settings| {
                settings.configs[0].config.farming.on = false;
                let setup = settings.devices.entry("a".into()).or_default();
                setup.config = Some(first);
                Ok(())
            })
            .unwrap();
        let key = store.key().unwrap();
        let again = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        assert_eq!(again.settings(), store.settings());
        assert_eq!(again.key().unwrap(), key);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_used_config_cant_go() {
        let folder = folder("used");
        let store = Store::open(folder.clone(), broadcast::Sender::new(8)).unwrap();
        let mut second = store.settings().configs[0].clone();
        second.id = "second".into();
        store
            .change(|settings| {
                settings.configs.push(second);
                let setup = settings.devices.entry("a".into()).or_default();
                setup.config = Some("second".into());
                Ok(())
            })
            .unwrap();
        let before = store.settings();
        let removed = store.change(|settings| {
            settings.configs.retain(|named| named.id != "second");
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
        assert!(accounts.iter().all(|account| !account.on));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
