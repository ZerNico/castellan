//! Downloads Clash of Clans' files from its asset server and exports sprites
//! and data tables from them. See `docs/assets.md`.
//!
//! Open a game version with [`Game::open`], describe what you want as a
//! [`Selection`], and pass it to [`Game::export`]. Only the files the selection
//! needs are downloaded, and running it again only does what changed.

mod export;
mod flat;
mod index;
pub mod models;
pub mod playing;
mod render;
mod sc;
mod store;
pub mod tables;
mod texture;
pub mod training;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use export::{Art, Options};
pub use export::{Entry, Text};
pub use render::{Pose, Rect};
pub use sc::Align;
use store::{Store, write_whole};
pub use tables::Row;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

/// The game version this was made with, and its folder on the asset server.
pub const DEFAULT_VERSION: &str = "19.32.26";
pub const DEFAULT_SHA: &str = "283803f6c6aa8a9cccce5f59590720401357a1cc";

/// Changing how sprites are drawn needs a new number, so old exports are redone.
const RENDERER: u32 = 3;

/// Sets with a canvas this large are drawn a few at a time. Each can need 1 GB.
const LARGE: usize = 16_000_000;
const LARGE_AT_ONCE: usize = 3;

pub struct Config {
    /// The game version: the folder name on the asset server.
    pub sha: String,
    pub out: PathBuf,
    /// Where downloads go.
    pub cache: PathBuf,
    /// Without this, downloads are deleted once they're exported.
    pub keep_downloads: bool,
    /// Redo exports that are up to date.
    pub force: bool,
    /// Threads for drawing.
    pub jobs: usize,
}

impl Config {
    /// Everything in one folder, downloads kept, half the cores.
    pub fn new(out: impl Into<PathBuf>) -> Config {
        let out = out.into();
        let cores = thread::available_parallelism().map_or(2, usize::from);
        Config {
            sha: DEFAULT_SHA.into(),
            cache: out.join("cache"),
            out,
            keep_downloads: true,
            force: false,
            jobs: cores.div_ceil(2),
        }
    }
}

/// What to export.
#[derive(Clone, Debug, Default)]
pub struct Selection {
    /// Data tables, like `logic/buildings.csv`. They go to `tables/` as plain CSV.
    pub tables: Vec<String>,
    /// Files to copy: game path and output path. Textures become PNG files.
    pub files: Vec<(String, String)>,
    pub sets: Vec<Set>,
}

/// A folder of sprites with a manifest.
#[derive(Clone, Debug)]
pub struct Set {
    /// Output folder, also the set's name.
    pub dir: String,
    pub parts: Vec<Part>,
    pub pose: Pose,
    /// Leave out clips the pose doesn't change.
    pub only_posed: bool,
    /// Most frames per clip, evenly spread over its timeline. 1 makes stills.
    pub frames: usize,
    /// Image pixels per unit of the clips. 2 keeps detail that the game's
    /// textures have beyond their usual size.
    pub scale: u16,
}

/// What a set takes from one `.sc` file.
#[derive(Clone, Debug)]
pub struct Part {
    pub sc: String,
    pub clips: Clips,
    /// Nothing outside this area around the clip's origin is drawn.
    pub area: Rect,
}

#[derive(Clone, Debug)]
pub enum Clips {
    All,
    Named(Vec<String>),
    /// One clip under a new name.
    Renamed {
        from: String,
        to: String,
    },
}

/// `manifest.json` in a set's folder.
#[derive(Serialize, Deserialize)]
pub struct Manifest {
    /// How the set was made, to tell whether it's up to date.
    made: String,
    /// SHA-1 of every game file the set was made from.
    pub sources: BTreeMap<String, String>,
    pub exports: Vec<Entry>,
    /// Clips that aren't in the game's files.
    pub missing: Vec<String>,
}

pub enum Progress<'a> {
    /// The trained models, in bytes.
    Models { bytes: u64, of: u64 },
    /// `bytes` counts everything downloaded since the game was opened.
    Downloaded { files: usize, of: usize, bytes: u64 },
    Exported {
        set: &'a str,
        manifest: &'a Manifest,
    },
}

type Notify<'a> = &'a (dyn Fn(Progress) + Sync);

#[derive(Debug)]
pub struct Report {
    pub downloaded: u64,
    /// Sets that were exported, and those that already were.
    pub exported: usize,
    pub current: usize,
}

/// One version of the game.
pub struct Game<'a> {
    config: &'a Config,
    store: Store<'a>,
    notify: Notify<'a>,
    pool: rayon::ThreadPool,
}

impl<'a> Game<'a> {
    /// Loads the game's file list. `notify` is called from several threads.
    pub fn open(config: &'a Config, notify: Notify<'a>) -> Result<Game<'a>> {
        let store = Store::open(&config.cache, &config.sha, notify)?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(config.jobs)
            .build()?;
        Ok(Game {
            config,
            store,
            notify,
            pool,
        })
    }

    /// Like `19.32.26`.
    pub fn version(&self) -> &str {
        self.store.version()
    }

    /// Paths of all files.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.store.names()
    }

    /// A data table as plain CSV text.
    pub fn text(&self, path: &str) -> Result<Vec<u8>> {
        tables::decode(&self.store.read(path)?).map_err(|e| err(format!("{path}: {e}")))
    }

    /// The rows of a data table, to pick what to export. Rows without a name
    /// repeat the blank values of the row above.
    pub fn table(&self, path: &str) -> Result<Vec<Row>> {
        tables::rows(&self.text(path)?).map_err(|e| err(format!("{path}: {e}")))
    }

    /// The names of the clips in a `.sc` file, and what each one is made of.
    pub fn clips(&self, path: &str) -> Result<Vec<(String, String)>> {
        self.store.fetch(&[path.to_string()])?;
        let sc = sc::Sc::parse(&self.store.read(path)?)?;
        let tree = |(name, id): &(String, u16)| (name.clone(), sc.tree(*id));
        Ok(sc.exports.iter().map(tree).collect())
    }

    pub fn export(&self, selection: &Selection) -> Result<Report> {
        self.copy(selection)?;
        let (current, sets): (Vec<&Set>, Vec<&Set>) = selection
            .sets
            .iter()
            .partition(|s| !self.config.force && self.is_current(s));
        self.fetch(&sets)?;

        let (large, small): (Vec<&Set>, Vec<&Set>) = sets
            .iter()
            .partition(|s| s.parts.iter().any(|p| p.is_large()));
        let mut arts = Arts::new();
        for set in &small {
            arts.retain(|path, _| set.parts.iter().any(|p| p.sc == *path));
            self.export_set(set, &mut arts)?;
        }
        drop(arts);
        workers(LARGE_AT_ONCE, &large, |set| {
            self.export_set(set, &mut Arts::new())
        })?;

        if !self.config.keep_downloads {
            self.store.remove_used()?;
        }
        Ok(Report {
            downloaded: self.store.downloaded(),
            exported: sets.len(),
            current: current.len(),
        })
    }

    /// Writes the tables and plain files that changed. `files.json` remembers their hashes.
    fn copy(&self, selection: &Selection) -> Result<()> {
        let out = &self.config.out;
        let tables = selection
            .tables
            .iter()
            .map(|t| (t, format!("tables/{t}"), true));
        let files = selection
            .files
            .iter()
            .map(|(from, to)| (from, to.clone(), false));
        let known = out.join("files.json");
        let mut done: BTreeMap<String, String> = fs::read(&known)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let changed = |(from, to, _): &(&String, String, bool)| {
            let same = done.get(to).map(String::as_str) == self.store.sha(from);
            self.config.force || !same || !out.join(to).exists()
        };
        let todo: Vec<_> = tables.chain(files).filter(changed).collect();
        self.store
            .fetch(&todo.iter().map(|t| t.0.clone()).collect::<Vec<_>>())?;
        for (from, to, is_table) in todo {
            let mut data = self.store.read(from)?;
            if is_table {
                data = tables::decode(&data).map_err(|e| err(format!("{from}: {e}")))?;
            }
            if from.ends_with(".sctx") {
                data = texture::decode(&data)
                    .and_then(|t| export::png(&t))
                    .map_err(|e| err(format!("{from}: {e}")))?;
            }
            let path = out.join(&to);
            fs::create_dir_all(path.parent().unwrap_or(out))?;
            write_whole(&path, &data)?;
            done.insert(to, self.store.sha(from).unwrap_or_default().to_string());
        }
        fs::create_dir_all(out)?;
        write_whole(&known, &serde_json::to_vec_pretty(&done)?)
    }

    fn is_current(&self, set: &Set) -> bool {
        read_manifest(&self.config.out.join(&set.dir)).is_some_and(|m| {
            m.made == set.made()
                && m.sources
                    .iter()
                    .all(|(name, sha)| self.store.sha(name) == Some(sha))
        })
    }

    /// Downloads the `.sc` files of the sets, then only the texture files their clips use.
    fn fetch(&self, sets: &[&Set]) -> Result<()> {
        let mut parts: BTreeMap<&str, Vec<(&Set, &Part)>> = BTreeMap::new();
        for set in sets {
            for part in &set.parts {
                parts.entry(&part.sc).or_default().push((set, part));
            }
        }
        self.store
            .fetch(&parts.keys().map(|p| p.to_string()).collect::<Vec<_>>())?;
        let needed = |(path, uses): (&&str, &Vec<(&Set, &Part)>)| -> Result<Vec<String>> {
            let art = Art::open(path, &self.store)?;
            let used = uses
                .iter()
                .flat_map(|(set, part)| set.textures(part, &art))
                .collect::<HashSet<_>>();
            Ok(used
                .into_iter()
                .filter_map(|t| art.texture_file(t))
                .collect())
        };
        let textures = self
            .pool
            .install(|| parts.par_iter().map(needed).collect::<Result<Vec<_>>>())?;
        self.store.fetch(&textures.concat())
    }

    fn export_set<'s>(&'s self, set: &Set, arts: &mut Arts<'s>) -> Result<()> {
        let dir = self.config.out.join(&set.dir);
        fs::create_dir_all(&dir)?;
        // Without its manifest, an interrupted export is redone.
        if let Some(old) = read_manifest(&dir) {
            fs::remove_file(dir.join("manifest.json"))?;
            for file in old.exports.iter().map(|e| &e.file).collect::<HashSet<_>>() {
                _ = fs::remove_file(dir.join(file));
            }
        }
        let mut manifest = Manifest {
            made: set.made(),
            sources: BTreeMap::new(),
            exports: Vec::new(),
            missing: Vec::new(),
        };
        for part in &set.parts {
            let context = |e| err(format!("{}: {e}", part.sc));
            let art = match arts.get(&part.sc) {
                Some(art) => art.clone(),
                None => {
                    let art = Arc::new(Art::open(&part.sc, &self.store)?);
                    arts.insert(part.sc.clone(), art.clone());
                    art
                }
            };
            let (clips, missing) = set.clips(part, &art);
            let options = Options {
                frames: set.frames,
                area: part.area,
                pose: &set.pose,
                scale: set.scale,
            };
            let exports = self
                .pool
                .install(|| export::export(&art, &clips, &options, &dir))
                .map_err(context)?;
            manifest.exports.extend(exports);
            manifest.missing.extend(missing);
            let textures = self.pool.install(|| set.textures(part, &art));
            let files = textures
                .into_iter()
                .filter_map(|t| art.texture_file(t))
                .chain([part.sc.clone()]);
            for name in files {
                let sha = self.store.sha(&name).unwrap_or_default().to_string();
                manifest.sources.insert(name, sha);
            }
        }
        write_whole(
            &dir.join("manifest.json"),
            &serde_json::to_vec_pretty(&manifest)?,
        )?;
        (self.notify)(Progress::Exported {
            set: &set.dir,
            manifest: &manifest,
        });
        Ok(())
    }
}

/// Parsed `.sc` files by path, shared by sets in a row that use the same ones.
type Arts<'a> = HashMap<String, Arc<Art<'a>>>;

impl Part {
    fn is_large(&self) -> bool {
        self.area.width() * self.area.height() > LARGE
    }
}

impl Set {
    fn made(&self) -> String {
        let made = format!(
            "{RENDERER} {:?} {:?} {} {}",
            self.parts, self.pose, self.only_posed, self.frames
        );
        match self.scale {
            1 => made,
            scale => format!("{made} x{scale}"),
        }
    }

    /// The clips a part exports with their new names, and names that don't exist.
    fn clips(&self, part: &Part, art: &Art) -> (Vec<(String, u16)>, Vec<String>) {
        let sc = &art.sc;
        let mut missing = Vec::new();
        let mut find = |name: &String, new: &String| {
            let id = sc.find(name);
            if id.is_none() {
                missing.push(name.clone());
            }
            id.map(|id| (new.clone(), id))
        };
        let mut clips: Vec<_> = match &part.clips {
            Clips::All => sc.exports.clone(),
            Clips::Named(names) => names.iter().filter_map(|n| find(n, n)).collect(),
            Clips::Renamed { from, to } => find(from, to).into_iter().collect(),
        };
        clips.retain(|(_, id)| !self.only_posed || render::is_posed(sc, *id, &self.pose));
        (clips, missing)
    }

    fn textures(&self, part: &Part, art: &Art) -> HashSet<usize> {
        let options = Options {
            frames: self.frames,
            area: part.area,
            pose: &self.pose,
            scale: self.scale,
        };
        self.clips(part, art)
            .0
            .par_iter()
            .flat_map_iter(|(_, id)| art.textures_of(*id, &options))
            .collect()
    }
}

fn read_manifest(dir: &Path) -> Option<Manifest> {
    serde_json::from_slice(&fs::read(dir.join("manifest.json")).ok()?).ok()
}

/// Runs `f` on every item on up to `count` threads. Stops at the first error.
fn workers<T: Sync>(count: usize, items: &[T], f: impl Fn(&T) -> Result<()> + Sync) -> Result<()> {
    let next = AtomicUsize::new(0);
    let failed = Mutex::new(None);
    thread::scope(|s| {
        for _ in 0..count.min(items.len()) {
            s.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(e) = f(item) {
                        next.store(items.len(), Ordering::Relaxed);
                        failed.lock().expect("no panics").get_or_insert(e);
                    }
                }
            });
        }
    });
    failed.into_inner().expect("no panics").map_or(Ok(()), Err)
}

fn err(message: impl Into<String>) -> Error {
    message.into().into()
}

fn unzstd(data: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(data)?.read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workers_do_everything_or_return_the_error() {
        let items: Vec<usize> = (0..100).collect();
        let sum = AtomicUsize::new(0);
        workers(4, &items, |n| {
            sum.fetch_add(*n, Ordering::Relaxed);
            Ok(())
        })
        .unwrap();
        assert_eq!(sum.into_inner(), 4950);
        assert!(
            workers(4, &items, |n| if *n == 50 {
                Err(err("no"))
            } else {
                Ok(())
            })
            .is_err()
        );
    }
}
