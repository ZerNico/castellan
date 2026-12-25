//! What the user wants right now. Settings can change and the bot can be paused at any time, so
//! it looks again wherever it can stop without leaving something half done.

use crate::config::Config;

pub struct Live(Box<dyn Fn() -> Option<Config> + Send + Sync>);

impl Live {
    /// `now` gives the settings, or `None` if the bot shouldn't go on.
    pub fn new(now: impl Fn() -> Option<Config> + Send + Sync + 'static) -> Self {
        Self(Box::new(now))
    }

    /// Settings that never change.
    pub fn always(config: Config) -> Self {
        Self::new(move || Some(config.clone()))
    }

    pub fn now(&self) -> Option<Config> {
        (self.0)()
    }

    /// Whether the user still wants just this.
    pub fn is_still(&self, config: &Config) -> bool {
        self.now().as_ref() == Some(config)
    }
}
