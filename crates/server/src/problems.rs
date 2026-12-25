//! What a user can send along when something goes wrong: the log and pictures of problems,
//! without names as far as the bot knows where they are. The user looks at all of it first, and
//! nothing is ever sent from here.

use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use coc_bot::censor::Censor;
use coc_bot::known::Folders;
use serde::{Deserialize, Serialize};
use tracing::warn;
use utoipa::ToSchema;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::log::{BEFORE, FILE};
use crate::store::{Settings, png, read_picture};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How many pictures there are at most, the newest ones.
const PICTURES: usize = 12;
/// How much of the log goes along, in bytes.
const LOG: usize = 1_000_000;

/// What a report would have in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Report {
    pub log: String,
    /// The newest first.
    pub pictures: Vec<Snapshot>,
}

/// A picture the bot kept when something went wrong.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
pub struct Snapshot {
    /// Milliseconds since 1970.
    pub at: u64,
    /// The file's name without its ending.
    pub name: String,
}

/// The pictures a user wants to have in it.
#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct Chosen {
    pub pictures: Vec<String>,
}

/// A file with all of it.
#[derive(ToSchema)]
#[schema(value_type = String, format = Binary)]
#[expect(dead_code, reason = "only describes the answer")]
pub struct Packed(Vec<u8>);

pub struct Problems {
    folder: PathBuf,
    folders: Folders,
    /// Loaded once it's needed.
    censor: Mutex<Option<Censor>>,
}

impl Problems {
    pub fn new(folder: PathBuf, folders: Folders) -> Self {
        let censor = Mutex::default();
        Self {
            folder,
            folders,
            censor,
        }
    }

    pub fn report(&self, settings: &Settings) -> io::Result<Report> {
        let read = |name| std::fs::read(self.folder.join(name)).unwrap_or_default();
        let mut log = read(BEFORE);
        log.extend(read(FILE));
        let all = String::from_utf8_lossy(&log);
        let names = names(settings);
        Ok(Report {
            log: without(end(&all, LOG), &names),
            pictures: self.pictures()?,
        })
    }

    fn pictures(&self) -> io::Result<Vec<Snapshot>> {
        let files = match std::fs::read_dir(&self.folder) {
            // Nothing went wrong yet.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            files => files?,
        };
        let mut all: Vec<Snapshot> = files
            .flatten()
            .filter_map(|file| picture(&file.path()))
            .collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.truncate(PICTURES);
        Ok(all)
    }

    /// A picture without names. `None` if there's no such picture. It takes a moment.
    pub fn picture(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        // Only those that are listed, whatever the name says.
        if !self.pictures()?.iter().any(|picture| picture.name == name) {
            return Ok(None);
        }
        let mut frame = read_picture(&self.folder.join(format!("{name}.png")))?;
        let mut censor = self.censor.lock().unwrap_or_else(PoisonError::into_inner);
        let censor = match &mut *censor {
            Some(censor) => censor,
            closed => closed.insert(Censor::open(&self.folders)?),
        };
        censor.hide(&mut frame)?;
        Ok(Some(png(&frame)?))
    }

    /// Everything in one file.
    pub fn pack(&self, settings: &Settings, chosen: &[String]) -> Result<Vec<u8>, Error> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        let mut add = |name: &str, data: &[u8]| -> Result<(), Error> {
            zip.start_file(name, options)?;
            Ok(zip.write_all(data)?)
        };
        let (system, processor) = (std::env::consts::OS, std::env::consts::ARCH);
        let version = env!("CARGO_PKG_VERSION");
        let about = format!("Castellan {version} on {system}, {processor}\n");
        add("about.txt", about.as_bytes())?;
        add("log.txt", self.report(settings)?.log.as_bytes())?;
        for name in chosen {
            match self.picture(name) {
                Ok(Some(data)) => add(&format!("{name}.png"), &data)?,
                Ok(None) => {}
                // The others are still of use.
                Err(e) => warn!("Can't add the picture {name}: {e}"),
            }
        }
        Ok(zip.finish()?.into_inner())
    }
}

/// Their files are called like `what-1798211455.png`, with the time in seconds.
fn picture(path: &Path) -> Option<Snapshot> {
    if path.extension()? != "png" {
        return None;
    }
    let name = path.file_stem()?.to_str()?;
    let (_, seconds) = name.rsplit_once('-')?;
    let at = seconds.parse::<u64>().ok()? * 1000;
    let name = name.into();
    Some(Snapshot { at, name })
}

/// The last part of a text, from the start of a line.
fn end(text: &str, most: usize) -> &str {
    let Some(from) = text.len().checked_sub(most).filter(|from| *from > 0) else {
        return text;
    };
    let from = text.ceil_char_boundary(from);
    text[from..].split_once('\n').map_or("", |(_, rest)| rest)
}

/// What mustn't be in the log, and what's there instead: what the user calls their accounts, and
/// their name on this computer, which is in many paths.
fn names(settings: &Settings) -> Vec<(String, String)> {
    let accounts = settings.accounts().enumerate();
    let mut names: Vec<_> = accounts
        .filter_map(|(i, account)| Some((account.name.clone()?, format!("Account {}", i + 1))))
        .collect();
    let user = ["USER", "USERNAME"].into_iter();
    let user = user.filter_map(|name| std::env::var(name).ok());
    names.extend(user.map(|name| (name, "user".into())));
    names.retain(|(name, _)| !name.is_empty());
    // A name can be in another one.
    names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    names
}

/// A text with other names, unless they're only a part of a word.
fn without(text: &str, names: &[(String, String)]) -> String {
    names.iter().fold(text.to_string(), |text, (name, other)| {
        let mut out = String::with_capacity(text.len());
        let (mut rest, mut before) = (text.as_str(), None);
        while let Some(at) = rest.find(name.as_str()) {
            let (first, after) = (&rest[..at], &rest[at + name.len()..]);
            let is_letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            let part = is_letter(first.chars().next_back().or(before));
            let part = part || is_letter(after.chars().next());
            out.push_str(first);
            out.push_str(if part { name } else { other });
            before = name.chars().next_back();
            rest = after;
        }
        out + rest
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_has_no_names() {
        let names = [
            ("Max Power".to_string(), "Account 2".to_string()),
            ("Max".to_string(), "Account 1".to_string()),
        ];
        let text = "Max: Switched to Max Power, Maximum 3, (Max)";
        let hidden = "Account 1: Switched to Account 2, Maximum 3, (Account 1)";
        assert_eq!(without(text, &names), hidden);
        // One that's already replaced isn't again, and nothing is lost.
        assert_eq!(without("MaxMax Max", &names), "MaxMax Account 1");
    }

    #[test]
    fn keeps_the_last_whole_lines() {
        assert_eq!(end("one\ntwo\nthree\n", 100), "one\ntwo\nthree\n");
        assert_eq!(end("one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(end("één\ntwee\n", 9), "twee\n");
    }

    #[test]
    fn only_lists_its_own_pictures() {
        let named = |name: &str| picture(Path::new(name));
        let kept = named("/a/rewards(season)-1798213009.png").unwrap();
        assert_eq!(kept.name, "rewards(season)-1798213009");
        assert_eq!(kept.at, 1_798_213_009_000);
        assert_eq!(named("/a/log.txt"), None);
        assert_eq!(named("/a/other.png"), None);

        let folder = std::env::temp_dir().join(format!("castellan-none-{}", std::process::id()));
        let problems = Problems::new(folder.clone(), Folders::within(&folder));
        assert_eq!(problems.pictures().unwrap(), []);
        assert!(problems.picture("../settings").unwrap().is_none());
    }
}
