//! What's in the game: its names, prices and pictures. The installed game says which version of
//! them it brings, and once that's newer than what's here, they're downloaded. New ones are
//! prepared and tried in a folder of their own, so if anything about them is odd the old ones
//! stay.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use coc_assets::playing;
use coc_bot::attack::follow::Walk;
use coc_bot::known::Ability;
use coc_bot::known::facts::AllFacts;
use coc_bot::known::{self, Choices, Folders, Known, Names};
use coc_bot::screen::home::GAME;
use coc_device::Device;
use coc_script::Village;
use tokio::sync::broadcast;

use crate::Error;
use crate::api::Event;
use crate::updates::is_newer;

/// Any size does to try whether everything can be read.
const HEIGHT: usize = 720;

/// What the web page and scripts get to know.
pub struct Content {
    pub choices: Choices,
    /// What scripts can name, at home and in the Builder Base.
    pub names: [Names; 2],
    /// Where the game's tables are.
    pub tables: PathBuf,
    /// What scripts get to know about buildings.
    pub facts: AllFacts,
    /// How units get around, and how much they matter.
    pub walks: HashMap<String, Walk>,
    /// How many tiles every spell reaches around its middle.
    pub spells: HashMap<String, f64>,
    /// What tapping the troops of the Builder Base does.
    pub abilities: HashMap<String, Ability>,
    /// Pictures of units, buildings and resources by their names.
    pub icons: HashMap<String, PathBuf>,
}

impl Content {
    fn load(assets: &Path) -> Result<Self, Error> {
        Ok(Self {
            choices: known::choices(assets)?,
            names: [
                known::names(assets, Village::Home)?,
                known::names(assets, Village::Builder)?,
            ],
            icons: known::icons(assets)?,
            tables: assets.join("tables/logic"),
            facts: known::building_facts(assets)?,
            walks: known::walks(assets)?,
            spells: known::spells(assets)?,
            abilities: known::abilities(assets)?,
        })
    }
}

/// When a version that didn't work is tried again. It may only have been the connection.
const AGAIN: Duration = Duration::from_secs(60 * 60);

pub struct Library {
    folders: Folders,
    now: RwLock<Arc<Content>>,
    /// Several bots can find out at once.
    busy: tokio::sync::Mutex<()>,
    /// A version that didn't work and when, so it isn't downloaded over and over.
    odd: Mutex<Option<(String, Instant)>>,
    events: broadcast::Sender<Event>,
}

impl Library {
    pub fn open(folders: Folders, events: broadcast::Sender<Event>) -> Result<Self, Error> {
        let content = Content::load(&folders.assets)?;
        Ok(Self {
            folders,
            now: RwLock::new(Arc::new(content)),
            busy: tokio::sync::Mutex::default(),
            odd: Mutex::default(),
            events,
        })
    }

    /// Another one after an update.
    pub fn content(&self) -> Arc<Content> {
        self.now.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Catches up with the game on a device. The new version, if there was something to do.
    pub async fn follow(self: Arc<Self>, device: Device) -> Result<Option<String>, Error> {
        let Some((version, sha)) = device.content(GAME).await? else {
            return Ok(None);
        };
        let _busy = self.busy.lock().await;
        let own = self.clone();
        let work = move || {
            let assets = &own.folders.assets;
            let has = playing::version(assets);
            // A folder made for training has more than this could renew.
            if !has.is_some_and(|has| is_newer(&version, &has)) {
                return Ok(None);
            }
            let mut odd = own.odd.lock().unwrap_or_else(|e| e.into_inner());
            let recent = |(of, at): &(String, Instant)| *of == sha && at.elapsed() < AGAIN;
            if odd.as_ref().is_some_and(recent) {
                return Ok(None);
            }
            if let Err(e) = own.renew(&sha) {
                *odd = Some((sha, Instant::now()));
                return Err(e);
            }
            Ok::<_, Error>(Some(version))
        };
        tokio::task::spawn_blocking(work).await?
    }

    fn renew(&self, sha: &str) -> Result<(), Error> {
        let done = self.swap(sha);
        // What's left if it didn't work.
        let next = beside(&self.folders.assets, "next");
        if next.exists() {
            fs::remove_dir_all(next)?;
        }
        done
    }

    fn swap(&self, sha: &str) -> Result<(), Error> {
        let assets = &self.folders.assets;
        let (next, old) = (beside(assets, "next"), beside(assets, "old"));
        for left in [&next, &old] {
            if left.exists() {
                fs::remove_dir_all(left)?;
            }
        }
        copy(assets, &next)?;
        playing::prepare_version(&next, sha, &|_| {})?;
        let tried = Folders {
            assets: next.clone(),
            ..self.folders.clone()
        };
        Known::load(&tried, HEIGHT)?;
        Content::load(&next)?;
        fs::rename(assets, &old)?;
        if let Err(e) = fs::rename(&next, assets) {
            fs::rename(&old, assets)?;
            return Err(e.into());
        }
        *self.now.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(Content::load(assets)?);
        fs::remove_dir_all(old)?;
        let _ = self.events.send(Event::Reload);
        Ok(())
    }
}

/// A folder next to another one.
fn beside(folder: &Path, what: &str) -> PathBuf {
    let mut name = folder.file_name().unwrap_or_default().to_os_string();
    name.push(format!("-{what}"));
    folder.with_file_name(name)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
