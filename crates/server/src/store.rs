//! What's kept over a restart: the config.

use std::io;
use std::path::PathBuf;

use coc_bot::config::Config;
use tokio::sync::watch;

pub struct Store {
    folder: PathBuf,
    config: watch::Sender<Config>,
}

impl Store {
    /// A config that can't be read is an error, so it isn't overwritten.
    pub fn open(folder: PathBuf) -> io::Result<Self> {
        std::fs::create_dir_all(&folder)?;
        let config = match std::fs::read(folder.join("config.json")) {
            Ok(text) => serde_json::from_slice(&text)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Config::default(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            folder,
            config: watch::Sender::new(config),
        })
    }

    pub fn config(&self) -> Config {
        self.config.borrow().clone()
    }

    pub fn watch(&self) -> watch::Receiver<Config> {
        self.config.subscribe()
    }

    pub fn save(&self, config: Config) -> io::Result<()> {
        let mut saved = Ok(());
        // Inside, so two saves at once can't mix.
        self.config.send_modify(|current| {
            let new = self.folder.join("config.json.new");
            saved = serde_json::to_vec_pretty(&config)
                .map_err(io::Error::from)
                .and_then(|text| std::fs::write(&new, text))
                .and_then(|()| std::fs::rename(&new, self.folder.join("config.json")));
            if saved.is_ok() {
                *current = config;
            }
        });
        saved
    }
}
