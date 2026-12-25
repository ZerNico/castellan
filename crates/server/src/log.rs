//! Where everything that's logged goes:
//!
//! - All of it into a file next to pictures of problems, with the device, account and chore.
//! - What a user can understand to the app, by device, and to the console, which Docker keeps.
//!
//! The device, account and chore are the values of the spans something is logged in. Outside of
//! them a device can be named by the event itself: `info!(serial, "...")`.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::{self, Debug, Write as _};
use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use tokio::sync::broadcast;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, Registry};
use utoipa::ToSchema;

use crate::api;
use crate::fleet::now;

/// How many lines the app shows of each device.
const LINES: usize = 300;
/// How large the file gets, in bytes. The one before it stays, too.
const FULL: u64 = 5_000_000;
pub const FILE: &str = "log.txt";
pub const BEFORE: &str = "log-before.txt";
/// The field with a device.
const SERIAL: &str = "serial";

/// How much something matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// The bot can't go on.
    Error,
    /// Something didn't work, and the bot goes on without it.
    Warn,
    /// What the bot does.
    Info,
}

impl Level {
    /// `None` for what's only in the file.
    fn of(level: tracing::Level) -> Option<Self> {
        match level {
            tracing::Level::ERROR => Some(Self::Error),
            tracing::Level::WARN => Some(Self::Warn),
            tracing::Level::INFO => Some(Self::Info),
            _ => None,
        }
    }
}

/// The last lines of each device.
#[derive(Default)]
pub struct Lines(Mutex<BTreeMap<String, VecDeque<api::Line>>>);

impl Lines {
    pub fn of(&self, serial: &str) -> Vec<api::Line> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(serial).into_iter().flatten().cloned().collect()
    }

    fn add(&self, serial: &str, line: api::Line) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let lines = all.entry(serial.into()).or_default();
        if lines.len() == LINES {
            lines.pop_front();
        }
        lines.push_back(line);
    }
}

/// Writes down everything from now on. There's one log in a program, so that only works once.
pub fn start(folder: &Path, events: broadcast::Sender<api::Event>) -> Arc<Lines> {
    let log = Log::new(folder, events);
    let lines = log.lines.clone();
    let _ = Registry::default().with(log).try_init();
    lines
}

struct Log {
    lines: Arc<Lines>,
    events: broadcast::Sender<api::Event>,
    file: Mutex<Rolling>,
}

/// What a span says about where something happens.
#[derive(Default)]
struct Fields {
    serial: Option<String>,
    /// All others.
    rest: Vec<String>,
    message: String,
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            SERIAL => self.serial = Some(value.into()),
            "message" => self.message = value.into(),
            _ => self.rest.push(value.into()),
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.record_str(field, &format!("{value:?}"));
    }
}

impl Log {
    fn new(folder: &Path, events: broadcast::Sender<api::Event>) -> Self {
        let file = Mutex::new(Rolling::new(folder));
        Self {
            lines: Arc::default(),
            events,
            file,
        }
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Log {
    /// Other crates only count if something is wrong.
    fn enabled(&self, metadata: &Metadata<'_>, _: Context<'_, S>) -> bool {
        let ours = ["coc_", "castellan"];
        let ours = ours.iter().any(|name| metadata.target().starts_with(name));
        let most = if ours {
            tracing::Level::DEBUG
        } else {
            tracing::Level::WARN
        };
        *metadata.level() <= most
    }

    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let mut fields = Fields::default();
        attributes.record(&mut fields);
        if let Some(span) = context.span(id) {
            span.extensions_mut().insert(fields);
        }
    }

    fn on_event(&self, event: &Event<'_>, context: Context<'_, S>) {
        let mut own = Fields::default();
        event.record(&mut own);
        let (mut serial, mut place) = (own.serial, Vec::new());
        for span in context.event_scope(event).into_iter().flatten() {
            if let Some(fields) = span.extensions().get::<Fields>() {
                serial = serial.or_else(|| fields.serial.clone());
                place.extend(fields.rest.iter().rev().cloned());
            }
        }
        place.extend(serial.clone());
        place.reverse();
        place.extend(own.rest);
        let line = Written {
            level: *event.metadata().level(),
            place: &place,
            text: &own.message,
        };
        // Nothing depends on it.
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = file.write(&line.to_string());
        drop(file);
        let Some(level) = Level::of(line.level) else {
            return;
        };
        let _ = writeln!(io::stderr(), "{line}");
        if let Some(serial) = serial {
            let line = api::Line {
                at: now(),
                level,
                text: own.message,
            };
            self.lines.add(&serial, line.clone());
            // Nobody may listen.
            let _ = self.events.send(api::Event::Log { serial, line });
        }
    }
}

/// A line of the file.
struct Written<'a> {
    level: tracing::Level,
    place: &'a [String],
    text: &'a str,
}

impl fmt::Display for Written<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let time = chrono::Local::now().format("%m-%d %H:%M:%S%.3f");
        write!(f, "{time} {:5} ", self.level)?;
        if !self.place.is_empty() {
            write!(f, "{}: ", self.place.join(", "))?;
        }
        // One line each, whatever a script prints.
        self.text.split('\n').enumerate().try_for_each(|(i, part)| {
            let gap = if i > 0 { " / " } else { "" };
            f.write_str(gap)?;
            f.write_str(part)
        })
    }
}

/// A file that starts again once it's full.
struct Rolling {
    folder: PathBuf,
    /// Once something was written, with its size.
    open: Option<(File, u64)>,
}

impl Rolling {
    fn new(folder: &Path) -> Self {
        let folder = folder.into();
        Self { folder, open: None }
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        let path = self.folder.join(FILE);
        if self.open.as_ref().is_some_and(|(_, size)| *size > FULL) {
            self.open = None;
            std::fs::rename(&path, self.folder.join(BEFORE))?;
        }
        let (file, size) = match &mut self.open {
            Some(open) => open,
            closed => {
                std::fs::create_dir_all(&self.folder)?;
                let file = File::options().create(true).append(true).open(path)?;
                let size = file.metadata()?.len();
                closed.insert((file, size))
            }
        };
        let mut whole = String::with_capacity(line.len() + 1);
        let _ = writeln!(whole, "{line}");
        *size += whole.len() as u64;
        file.write_all(whole.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use tracing::{debug, info, info_span, warn};

    use super::*;

    #[test]
    fn the_file_has_everything_and_the_app_what_matters() {
        let folder = std::env::temp_dir().join(format!("castellan-log-{}", std::process::id()));
        let events = broadcast::Sender::new(16);
        let mut listener = events.subscribe();
        let log = Log::new(&folder, events);
        let lines = log.lines.clone();
        tracing::subscriber::with_default(Registry::default().with(log), || {
            let device = info_span!("device", serial = "one").entered();
            let account = info_span!("account", name = "Main").entered();
            let chore = info_span!("chore", chore = %"Helpers").entered();
            debug!("Tap 1, 2");
            warn!("Can't {} it", "find");
            drop((chore, account, device));
            info!(serial = "two", "Connected\nagain");
            info!("Listening");
        });
        let shown = |serial| -> Vec<_> {
            let lines = lines.of(serial).into_iter();
            lines.map(|line| (line.level, line.text)).collect()
        };
        assert_eq!(shown("one"), [(Level::Warn, "Can't find it".into())]);
        assert_eq!(shown("two"), [(Level::Info, "Connected\nagain".into())]);
        assert!(matches!(
            listener.try_recv(),
            Ok(api::Event::Log { serial, .. }) if serial == "one"
        ));
        let text = std::fs::read_to_string(folder.join(FILE)).unwrap();
        // Without the time.
        let text: Vec<&str> = text.lines().map(|line| &line[19..]).collect();
        let all = [
            "DEBUG one, Main, Helpers: Tap 1, 2",
            "WARN  one, Main, Helpers: Can't find it",
            "INFO  two: Connected / again",
            "INFO  Listening",
        ];
        assert_eq!(text, all);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_full_file_starts_again() {
        let folder = std::env::temp_dir().join(format!("castellan-full-{}", std::process::id()));
        let mut file = Rolling::new(&folder);
        file.write("first").unwrap();
        file.open.as_mut().unwrap().1 = FULL + 1;
        file.write("second").unwrap();
        let read = |name| std::fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(
            (read(BEFORE), read(FILE)),
            ("first\n".into(), "second\n".into())
        );
        std::fs::remove_dir_all(folder).unwrap();
    }
}
