//! Downloads game files from the asset server and keeps them in a local cache.
//!
//! Cached files are named by their SHA-1, so an unchanged file is never
//! downloaded twice, not even for a new game version.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use ureq::Agent;

use crate::flat::u32_at;
use crate::{Notify, Progress, Result, err, index};

const SERVER: &str = "https://game-assets.clashofclans.com";
const CONNECTIONS: usize = 6;
const ATTEMPTS: u32 = 6;
#[derive(Deserialize)]
struct Fingerprint {
    version: String,
    files: Vec<Listed>,
}

#[derive(Deserialize)]
struct Listed {
    file: String,
    sha: String,
}

/// The files of a game version by name. Cached as one small file.
#[derive(Serialize, Deserialize)]
struct Listing {
    version: String,
    files: BTreeMap<String, Remote>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Remote {
    path: String,
    sha: String,
}

pub struct Store<'a> {
    agent: Agent,
    base: String,
    cache: PathBuf,
    listing: Listing,
    notify: Notify<'a>,
    downloaded: AtomicU64,
    /// Hashes of the files read so far.
    used: Mutex<HashSet<String>>,
}

enum Failure {
    /// Worth another try.
    Retry(String),
    Final(String),
}

impl<'a> Store<'a> {
    /// Loads the file list of a game version.
    pub fn open(cache: &Path, sha: &str, notify: Notify<'a>) -> Result<Store<'a>> {
        if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(err("a game version is 40 hex digits"));
        }
        fs::create_dir_all(cache.join("files"))?;
        let config = Agent::config_builder()
            .user_agent("Mozilla/5.0")
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(300)))
            .build();
        let mut store = Store {
            agent: config.into(),
            base: format!("{SERVER}/{sha}"),
            cache: cache.to_path_buf(),
            listing: Listing {
                version: String::new(),
                files: BTreeMap::new(),
            },
            notify,
            downloaded: AtomicU64::new(0),
            used: Mutex::default(),
        };
        let path = cache.join(format!("{sha}.json"));
        if let Some(listing) = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        {
            store.listing = listing;
        } else {
            store.list()?;
            write_whole(&path, &serde_json::to_vec(&store.listing)?)?;
        }
        Ok(store)
    }

    /// Builds the file list from the server's, and finds the real names of the
    /// attachments that hold `.sc` and `.sctx` files.
    fn list(&mut self) -> Result<()> {
        let server: Fingerprint = serde_json::from_slice(&self.request("fingerprint.json")?)?;
        self.listing.version = server.version;
        let files = &mut self.listing.files;
        for f in server.files {
            files.insert(
                f.file.clone(),
                Remote {
                    path: f.file,
                    sha: f.sha,
                },
            );
        }
        for (name, id) in index::attachments(&self.read("data/assetdata.scindex")?)? {
            if let Some(f) = self
                .listing
                .files
                .get(&format!("base-attachments/{id}.scattachment"))
                .cloned()
            {
                self.listing.files.insert(name, f);
            }
        }
        Ok(())
    }

    pub fn version(&self) -> &str {
        &self.listing.version
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.listing.files.keys().map(String::as_str)
    }

    /// The SHA-1 the server lists for a file.
    pub fn sha(&self, name: &str) -> Option<&str> {
        self.listing.files.get(name).map(|f| f.sha.as_str())
    }

    /// Bytes downloaded so far in this run.
    pub fn downloaded(&self) -> u64 {
        self.downloaded.load(Ordering::Relaxed)
    }

    fn remote(&self, name: &str) -> Result<&Remote> {
        self.listing
            .files
            .get(name)
            .ok_or_else(|| err(format!("the game has no file {name}")))
    }

    fn cached(&self, f: &Remote) -> PathBuf {
        self.cache.join("files").join(&f.sha)
    }

    /// Downloads the files that aren't cached yet.
    pub fn fetch(&self, names: &[String]) -> Result<()> {
        let mut files = names
            .iter()
            .map(|n| self.remote(n))
            .collect::<Result<Vec<_>>>()?;
        files.sort_by(|a, b| a.sha.cmp(&b.sha));
        files.dedup_by(|a, b| a.sha == b.sha);
        files.retain(|f| !self.cached(f).exists());
        let done = AtomicUsize::new(0);
        parallel(&files, |f| {
            self.download(f)?;
            let done = done.fetch_add(1, Ordering::Relaxed) + 1;
            (self.notify)(Progress::Downloaded {
                files: done,
                of: files.len(),
                bytes: self.downloaded(),
            });
            Ok(())
        })
    }

    /// A file's content, without its wrapper. Downloads it if needed.
    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        let f = self.remote(name)?;
        let path = self.cached(f);
        if !path.exists() {
            self.download(f)?;
        }
        let mut data = fs::read(&path)?;
        if sha1(&data) != f.sha {
            fs::remove_file(&path)?;
            self.download(f)?;
            data = fs::read(&path)?;
        }
        self.used.lock().expect("no panics").insert(f.sha.clone());
        if f.path.ends_with(".scattachment") {
            let start = content_start(&data, name).map_err(|e| err(format!("{name}: {e}")))?;
            data.drain(..start);
        }
        Ok(data)
    }

    /// Deletes the downloads that were read since the start.
    pub fn remove_used(&self) -> Result<()> {
        for sha in self.used.lock().expect("no panics").drain() {
            fs::remove_file(self.cache.join("files").join(sha))?;
        }
        Ok(())
    }

    fn download(&self, f: &Remote) -> Result<()> {
        let part = self.cached(f).with_extension("part");
        retry(&f.path, || {
            self.append(f, &part)?;
            let data = fs::read(&part).map_err(retryable)?;
            if sha1(&data) != f.sha {
                fs::remove_file(&part).map_err(retryable)?;
                return Err(Failure::Retry("wrong hash".into()));
            }
            fs::rename(&part, self.cached(f)).map_err(retryable)
        })
    }

    /// Downloads what's missing at the end of `part`.
    fn append(&self, f: &Remote, part: &Path) -> std::result::Result<(), Failure> {
        let have = fs::metadata(part).map_or(0, |m| m.len());
        let mut request = self.agent.get(format!("{}/{}", self.base, f.path));
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let response = request.call().map_err(retryable)?;
        let status = response.status().as_u16();
        if status == 416 {
            // Already complete, or longer than the real file. The hash check decides.
            return Ok(());
        }
        check(status)?;
        // A server that ignores the range sends the whole file again.
        let resume = status == 206;
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(resume)
            .truncate(!resume)
            .open(part)
            .map_err(retryable)?;
        let n = io::copy(&mut response.into_body().into_reader(), &mut file).map_err(retryable)?;
        self.downloaded.fetch_add(n, Ordering::Relaxed);
        Ok(())
    }

    /// A file that isn't in the file list, so there's no hash to check.
    fn request(&self, path: &str) -> Result<Vec<u8>> {
        retry(path, || {
            let response = self
                .agent
                .get(format!("{}/{path}", self.base))
                .call()
                .map_err(retryable)?;
            check(response.status().as_u16())?;
            let mut data = Vec::new();
            response
                .into_body()
                .into_reader()
                .read_to_end(&mut data)
                .map_err(retryable)?;
            self.downloaded
                .fetch_add(data.len() as u64, Ordering::Relaxed);
            Ok(data)
        })
    }
}

fn retryable(e: impl std::fmt::Display) -> Failure {
    Failure::Retry(e.to_string())
}

fn check(status: u16) -> std::result::Result<(), Failure> {
    match status {
        200 | 206 => Ok(()),
        408 | 429 | 500.. => Err(Failure::Retry(format!("status {status}"))),
        _ => Err(Failure::Final(format!("status {status}"))),
    }
}

/// Tries a few times, waiting 1, 2, 4... seconds in between.
fn retry<T>(what: &str, mut f: impl FnMut() -> std::result::Result<T, Failure>) -> Result<T> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match f() {
            Ok(v) => return Ok(v),
            Err(Failure::Retry(_)) if attempt < ATTEMPTS => {
                thread::sleep(Duration::from_secs(1 << (attempt - 1)))
            }
            Err(Failure::Retry(e) | Failure::Final(e)) => return Err(err(format!("{what}: {e}"))),
        }
    }
}

/// Runs `f` on every item over a few connections. Stops at the first error.
fn parallel<T: Sync>(items: &[T], f: impl Fn(&T) -> Result<()> + Sync) -> Result<()> {
    crate::workers(CONNECTIONS, items, f)
}

/// Writes to a temporary name first, so nobody ever sees half a file.
pub fn write_whole(path: &Path, data: &[u8]) -> Result<()> {
    let part = path.with_extension("part");
    let mut file = fs::File::create(&part)?;
    file.write_all(data)?;
    Ok(fs::rename(part, path)?)
}

fn sha1(data: &[u8]) -> String {
    Sha1::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Where the wrapped file starts in an attachment: after a version, the header's
/// size, and a name like `source_assets:/sc/buildings.sc`, which must be the expected one.
fn content_start(b: &[u8], expected: &str) -> Result<usize> {
    let (start, len) = (u32_at(b, 4)? as usize, u32_at(b, 8)? as usize);
    let name = len
        .checked_add(12)
        .and_then(|end| b.get(12..end))
        .ok_or_else(|| err("wrapper cut off"))?;
    let name = String::from_utf8_lossy(name);
    if !name
        .to_lowercase()
        .ends_with(&format!(":/{}", expected.to_lowercase()))
        || start > b.len()
    {
        return Err(err(format!("the attachment holds {name}")));
    }
    Ok(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_wrapper_names() {
        let mut b = Vec::new();
        for n in [1u32, 48, 24] {
            b.extend(n.to_le_bytes());
        }
        b.extend(b"source_assets:/sc/Art.sc");
        b.resize(60, 0);
        assert_eq!(content_start(&b, "sc/art.sc").unwrap(), 48);
        assert!(content_start(&b, "sc/other.sc").is_err());
        assert!(content_start(&b[..30], "sc/art.sc").is_err());
    }

    #[test]
    fn hashes_like_the_server() {
        assert_eq!(sha1(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
