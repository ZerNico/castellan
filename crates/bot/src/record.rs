//! Records attacks for developing: the video, and what was placed where and when.
//! Only if `CASTELLAN_RECORD` names a folder. Every attack gets a folder of its own:
//!
//! - `battle.h264`: Android's video, without times.
//! - `pictures.txt`: when each of its pictures began to arrive, in ms like everything.
//! - `events.jsonl`: the base with its grid, and then everything the bot did.
//!
//! Next to them are pictures it couldn't read. Those are always kept, see `keep_in`.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Instant, SystemTime};

use coc_device::{Device, Unit, Video};
use coc_game::Frame;
use coc_vision::Base;
use serde_json::{Value, json};

/// What every part of the video starts with.
const START: [u8; 4] = [0, 0, 0, 1];

pub struct Recording {
    since: Instant,
    events: File,
    /// Writes the video until it's dropped.
    video: tokio::task::JoinHandle<()>,
}

impl Recording {
    /// `None` if nobody wants one, or if it can't be made: an attack doesn't
    /// depend on it.
    pub async fn start(device: &Device, base: &Base) -> Option<Self> {
        let buildings = base.buildings.iter();
        let buildings: Vec<Value> = buildings
            .map(|b| json!([b.name, b.a, b.b, b.size]))
            .collect();
        let base = json!({
            "grid": [base.grid.x, base.grid.y, base.grid.tile],
            "screen": [base.screen.0, base.screen.1],
            "buildings": buildings,
        });
        Self::of("attack", device, base).await
    }

    /// The same for anything that's seen, in a folder with this name and the time.
    pub async fn of(name: &str, device: &Device, seen: Value) -> Option<Self> {
        let folder = PathBuf::from(std::env::var_os("CASTELLAN_RECORD")?);
        let since = Instant::now();
        let time = SystemTime::UNIX_EPOCH.elapsed().ok()?.as_secs();
        let folder = folder.join(format!("{name}-{time}"));
        std::fs::create_dir_all(&folder).ok()?;
        let video = device.recording().await.ok()?;
        let files = files(&folder).ok()?;
        let mut recording = Self {
            since,
            events: File::create(folder.join("events.jsonl")).ok()?,
            video: tokio::spawn(async move {
                let _ = write(video, files, since).await;
            }),
        };
        recording.note("base", seen);
        Some(recording)
    }

    /// Something the bot did just now.
    pub fn note(&mut self, what: &str, details: Value) {
        let at = self.since.elapsed().as_millis() as u64;
        let _ = writeln!(
            self.events,
            "{}",
            json!({"at": at, "what": what, "is": details})
        );
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.video.abort();
    }
}

/// Where pictures of problems go, and how many of them stay.
static PROBLEMS: OnceLock<PathBuf> = OnceLock::new();
const MOST: usize = 40;

/// Keeps pictures of problems in a folder from now on, also without `CASTELLAN_RECORD`.
pub fn keep_in(folder: PathBuf) {
    let _ = PROBLEMS.set(folder);
}

/// Keeps a picture the bot can't make sense of, named by the time. The oldest ones go.
pub fn keep(what: &str, frame: &Frame) {
    let recorded = std::env::var_os("CASTELLAN_RECORD").map(PathBuf::from);
    let Some(folder) = recorded.as_ref().or(PROBLEMS.get()) else {
        return;
    };
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        std::fs::create_dir_all(folder)?;
        let time = SystemTime::UNIX_EPOCH.elapsed()?.as_secs();
        let file = File::create(folder.join(format!("{what}-{time}.png")))?;
        let mut png = png::Encoder::new(file, frame.width as u32, frame.height as u32);
        png.set_color(png::ColorType::Rgb);
        png.write_header()?.write_image_data(&frame.pixels)?;
        if recorded.is_none() {
            let all = std::fs::read_dir(folder)?.flatten().map(|file| file.path());
            let pictures = all.filter(|path| path.extension().is_some_and(|is| is == "png"));
            let mut pictures: Vec<_> = pictures
                .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
                .collect();
            pictures.sort();
            let extra = pictures.len().saturating_sub(MOST);
            for (_, path) in &pictures[..extra] {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    };
    // Nothing depends on it.
    let _ = write();
}

fn files(folder: &Path) -> io::Result<(BufWriter<File>, File)> {
    let video = BufWriter::new(File::create(folder.join("battle.h264"))?);
    Ok((video, File::create(folder.join("pictures.txt"))?))
}

async fn write(
    mut video: Video,
    (mut file, mut times): (BufWriter<File>, File),
    since: Instant,
) -> Result<(), coc_device::Error> {
    // A picture is only known to be over when the next one starts.
    let mut began = since.elapsed();
    while let Some(unit) = video.next().await? {
        match unit {
            Unit::Settings { sequence, picture } => {
                for part in [sequence, picture] {
                    file.write_all(&START)?;
                    file.write_all(&part)?;
                }
            }
            Unit::Picture { data, .. } => {
                file.write_all(&START)?;
                file.write_all(&data)?;
                writeln!(times, "{}", began.as_millis())?;
            }
        }
        began = since.elapsed();
        // It can be stopped at any time.
        file.flush()?;
    }
    Ok(())
}
