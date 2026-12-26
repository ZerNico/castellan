//! The trained models. They aren't in the repo or in the app: they were trained on pictures
//! of the game and are kept apart from the code, on Hugging Face.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::Agent;

use crate::{Progress, Result, err};

/// A commit there, so a version of the bot always gets the models it was made for.
const FROM: &str =
    "https://huggingface.co/castellan-bot/vision/resolve/ad4f3d5984067a2f26b061469b997027fa2bcb26";

pub struct Model {
    name: &'static str,
    /// Of its content, in hex.
    sha: &'static str,
    size: u64,
}

/// Finds buildings, in the home village and in the Builder Base.
pub const HOME: Model = Model {
    name: "home",
    sha: "33b7a0d7de5c16e7a53b4325a2e93953d0e06560b8e55e335931e08d365601af",
    size: 30_285_682,
};
pub const BUILDER: Model = Model {
    name: "builder",
    sha: "313d9e0b6c76509e2133ac2d559b7fbee93ef409b7cf7c4a6d5aad27ab622998",
    size: 30_303_872,
};
/// Finds units in battles.
pub const UNITS: Model = Model {
    name: "units",
    sha: "7f3494366450d87df4bf0c97cf7673e8e7e3915ca33dacd0fa2e0e4740f9b629",
    size: 3_113_492,
};
/// The same in the Builder Base.
pub const BUILDER_UNITS: Model = Model {
    name: "builder_units",
    sha: "7d921a8c065538c0711c894aefc5a5a7acd4d0850778988a31f47c1377e59ac5",
    size: 3_132_141,
};
const ALL: [&Model; 4] = [&HOME, &BUILDER, &UNITS, &BUILDER_UNITS];

impl Model {
    /// Where it is in a folder. A new version gets a new name.
    pub fn file(&self, folder: &Path) -> PathBuf {
        folder.join(format!("{}-{}.onnx", self.name, &self.sha[..8]))
    }

    fn is_there(&self, folder: &Path) -> bool {
        // It was checked when it was downloaded, and only then got its name.
        fs::metadata(self.file(folder)).is_ok_and(|file| file.len() == self.size)
    }
}

pub fn are_ready(folder: &Path) -> bool {
    ALL.iter().all(|model| model.is_there(folder))
}

/// Downloads those that are missing, and removes older ones.
pub fn prepare(folder: &Path, notify: &(dyn Fn(Progress) + Sync)) -> Result<()> {
    fs::create_dir_all(folder)?;
    let missing = || ALL.iter().filter(|model| !model.is_there(folder));
    let of = missing().map(|model| model.size).sum();
    let mut bytes = 0;
    let missing: Vec<_> = missing().collect();
    let agent: Agent = Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .build()
        .into();
    for model in missing {
        let url = format!("{FROM}/{}.onnx", model.name);
        let mut response = agent
            .get(&url)
            .call()
            .map_err(|e| err(format!("can't download the model {}: {e}", model.name)))?;
        let mut from = response.body_mut().as_reader();
        let part = folder.join(format!("{}.part", model.name));
        let mut to = File::create(&part)?;
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 256 * 1024];
        loop {
            let read = from.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            to.write_all(&buffer[..read])?;
            hash.update(&buffer[..read]);
            bytes += read as u64;
            notify(Progress::Models { bytes, of });
        }
        to.sync_all()?;
        let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if hash != model.sha {
            fs::remove_file(&part)?;
            return Err(err(format!(
                "the model {} came damaged, it needs another try",
                model.name
            )));
        }
        fs::rename(&part, model.file(folder))?;
    }
    remove_old(folder)
}

fn remove_old(folder: &Path) -> Result<()> {
    let current = ALL.map(|model| model.file(folder));
    for file in fs::read_dir(folder)? {
        let file = file?.path();
        let name = file.file_name().and_then(|name| name.to_str());
        let ours = name.is_some_and(|name| {
            let (start, version) = name.rsplit_once('-').unwrap_or_default();
            ALL.iter().any(|model| model.name == start) && version.len() == "12345678.onnx".len()
        });
        if ours && !current.contains(&file) {
            fs::remove_file(file)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_current_ones_and_what_isnt_ours() {
        let folder = std::env::temp_dir().join(format!("coc-models-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        assert!(!are_ready(&folder));
        let old = folder.join("home-01234567.onnx");
        let other = folder.join("home-made.txt");
        for file in [&old, &other, &HOME.file(&folder)] {
            fs::write(file, "x").unwrap();
        }
        // A file that's cut off doesn't count.
        assert!(!HOME.is_there(&folder));
        remove_old(&folder).unwrap();
        assert!(!old.exists() && other.exists() && HOME.file(&folder).exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
