//! What the user wants right now. Settings can change and the bot can be paused at any time, so
//! it looks again wherever it can stop without leaving something half done.

use std::collections::HashMap;

use crate::config::Config;

/// The user's scripts by their ids.
pub type Scripts = HashMap<String, String>;

pub struct Live {
    now: Box<dyn Fn() -> Option<Config> + Send + Sync>,
    scripts: Box<dyn Fn() -> Scripts + Send + Sync>,
}

impl Live {
    /// `now` gives the settings, or `None` if the bot shouldn't go on.
    pub fn new(
        now: impl Fn() -> Option<Config> + Send + Sync + 'static,
        scripts: impl Fn() -> Scripts + Send + Sync + 'static,
    ) -> Self {
        Self {
            now: Box::new(now),
            scripts: Box::new(scripts),
        }
    }

    /// Settings that never change.
    pub fn always(config: Config, scripts: Scripts) -> Self {
        Self::new(move || Some(config.clone()), move || scripts.clone())
    }

    pub fn now(&self) -> Option<Config> {
        (self.now)()
    }

    pub fn scripts(&self) -> Scripts {
        (self.scripts)()
    }
}
