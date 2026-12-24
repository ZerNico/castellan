//! Looks once a day whether there's a newer version, unless that's switched off. It only asks
//! GitHub for the latest release and sends nothing else.

use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

const LATEST: &str = "https://api.github.com/repos/byzeni/castellan/releases/latest";
const OWN: &str = env!("CARGO_PKG_VERSION");
const AGAIN: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Version {
    /// This one, like `0.2.0`.
    pub own: String,
    /// The latest, if it's newer.
    #[schema(required)]
    pub newer: Option<Release>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Release {
    #[serde(rename(deserialize = "tag_name"))]
    pub version: String,
    /// Where it's described and can be downloaded.
    #[serde(rename(deserialize = "html_url"))]
    pub url: String,
}

#[derive(Default)]
pub struct Updates(Mutex<Option<Release>>);

impl Updates {
    pub fn version(&self) -> Version {
        let latest = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Version {
            own: OWN.into(),
            newer: latest.filter(|latest| is_newer(&latest.version, OWN)),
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
                *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(latest);
            }
            tokio::time::sleep(AGAIN).await;
        }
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
        *updates.0.lock().unwrap() = serde_json::from_str(answer).ok();
        assert_eq!(updates.version().newer.unwrap().version, "v99.0.0");
    }
}
