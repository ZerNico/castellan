//! Looks once a day whether there's a newer version, unless that's switched off. It only asks
//! GitHub for the latest release and sends nothing else. The desktop app can install it, once the
//! user wants that and the bots are done with what they do.

use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use utoipa::ToSchema;

use crate::fleet::Fleet;

const LATEST: &str = "https://api.github.com/repos/byzeni/castellan/releases/latest";
const OWN: &str = env!("CARGO_PKG_VERSION");
const AGAIN: Duration = Duration::from_secs(24 * 60 * 60);

/// Gets the latest version and says how many percent it has.
pub type Fetch = Box<dyn Fn(Said) -> Fetched + Send + Sync>;
pub type Said = Box<dyn Fn(u8) + Send + Sync>;
pub type Fetched = Pin<Box<dyn Future<Output = Result<Install, String>> + Send>>;
/// Installs it and starts the app again, so it only returns if that didn't work.
pub type Install = Box<dyn FnOnce() -> String + Send>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Version {
    /// This one, like `0.2.0`.
    pub own: String,
    /// The latest, if it's newer.
    #[schema(required)]
    pub newer: Option<Release>,
    pub way: Way,
    /// How far it is, while it's installed.
    #[schema(required)]
    pub step: Option<Updating>,
    /// Why it couldn't be installed the last time.
    #[schema(required)]
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Release {
    #[serde(rename(deserialize = "tag_name"))]
    pub version: String,
    /// Where it's described and can be downloaded.
    #[serde(rename(deserialize = "html_url"))]
    pub url: String,
}

/// How a newer version gets here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// It can install it itself.
    Install,
    /// Docker gets a newer image.
    Docker,
    /// The user does it.
    Download,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Updating {
    Downloading {
        /// In percent.
        done: u8,
    },
    /// Waits until no bot is in the middle of something.
    Finishing,
    Installing,
}

#[derive(Default)]
pub struct Updates {
    fetch: Option<Fetch>,
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    latest: Option<Release>,
    step: Option<Updating>,
    problem: Option<String>,
}

impl Updates {
    pub fn new(fetch: Option<Fetch>) -> Self {
        Self {
            fetch,
            now: Mutex::default(),
        }
    }

    pub fn version(&self) -> Version {
        let way = if self.fetch.is_some() {
            Way::Install
        } else if std::env::var_os("CASTELLAN_DOCKER").is_some() {
            Way::Docker
        } else {
            Way::Download
        };
        let now = self.lock();
        Version {
            own: OWN.into(),
            newer: now.newer(),
            way,
            step: now.step,
            problem: now.problem.clone(),
        }
    }

    /// Asks for as long as the server runs. Nothing depends on it, so if it doesn't work
    /// nobody has to know.
    pub async fn follow(&self) {
        if std::env::var("CASTELLAN_UPDATES").is_ok_and(|wanted| wanted == "off") {
            return;
        }
        loop {
            if let Ok(Some(latest)) = tokio::task::spawn_blocking(latest).await {
                self.lock().latest = Some(latest);
            }
            tokio::time::sleep(AGAIN).await;
        }
    }

    /// Starts to install the newer version. `false` if there's none, it can't, or it already does.
    pub fn install(self: &Arc<Self>, fleet: &Arc<Fleet>) -> bool {
        {
            let mut now = self.lock();
            if self.fetch.is_none() || now.newer().is_none() || now.step.is_some() {
                return false;
            }
            now.step = Some(Updating::Downloading { done: 0 });
            now.problem = None;
        }
        let (own, fleet) = (self.clone(), fleet.clone());
        tokio::spawn(async move {
            let problem = own.run(&fleet).await;
            warn!("Not updated: {problem}");
            fleet.go_on();
            let mut now = own.lock();
            (now.step, now.problem) = (None, Some(problem));
        });
        true
    }

    /// Only returns if it didn't work, and why.
    async fn run(self: &Arc<Self>, fleet: &Fleet) -> String {
        let Some(fetch) = &self.fetch else {
            return "This one can't be updated by itself".into();
        };
        let own = self.clone();
        let said = move |done| own.lock().step = Some(Updating::Downloading { done });
        // The bots play on meanwhile.
        let install = match fetch(Box::new(said)).await {
            Ok(install) => install,
            Err(problem) => return problem,
        };
        self.lock().step = Some(Updating::Finishing);
        if let Err(problem) = fleet.finish().await {
            return problem.into();
        }
        self.lock().step = Some(Updating::Installing);
        info!("Installing the newer version");
        let installed = tokio::task::spawn_blocking(install).await;
        installed.unwrap_or_else(|crashed| crashed.to_string())
    }

    fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Now {
    fn newer(&self) -> Option<Release> {
        let latest = self.latest.clone();
        latest.filter(|latest| is_newer(&latest.version, OWN))
    }
}

fn latest() -> Option<Release> {
    let config = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10)));
    let agent = ureq::Agent::new_with_config(config.build());
    let request = agent.get(LATEST).header("user-agent", "castellan");
    let text = request.call().ok()?.body_mut().read_to_string().ok()?;
    serde_json::from_str(&text).ok()
}

/// Compares versions like `v0.10.1`. What isn't one is never newer.
pub fn is_newer(version: &str, than: &str) -> bool {
    let parts = |version: &str| {
        let parts = version.trim_start_matches('v').split('.');
        parts.map(str::parse).collect::<Result<Vec<u32>, _>>().ok()
    };
    parts(version).zip(parts(than)).is_some_and(|(a, b)| a > b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_whats_newer() {
        assert!(is_newer("v0.10.0", "0.9.3") && is_newer("1.0.0", "0.9.3"));
        assert!(!is_newer("v0.9.3", "0.9.3") && !is_newer("v0.9.2", "0.9.3"));
        assert!(!is_newer("nightly", "0.9.3"));
        let updates = Updates::default();
        assert_eq!(updates.version().newer, None);
        let answer = r#"{ "tag_name": "v99.0.0", "html_url": "https://a.b", "id": 1 }"#;
        updates.lock().latest = serde_json::from_str(answer).ok();
        assert_eq!(updates.version().newer.unwrap().version, "v99.0.0");
    }
}
