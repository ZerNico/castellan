//! Settings that older versions saved, brought up to date before they're read.

use serde_json::{Value, json};

pub fn update(mut settings: Value) -> Value {
    let configs = settings.get_mut("configs").and_then(Value::as_array_mut);
    for named in configs.into_iter().flatten() {
        if let Some(config) = named.get_mut("config") {
            pause_when_full(config);
            walls(config);
        }
    }
    settings
}

/// It's a limit since 0.2, which is there unless it's taken away.
fn pause_when_full(config: &mut Value) {
    let farming = config.get_mut("farming").and_then(Value::as_object_mut);
    let paused = farming.and_then(|farming| farming.remove("pause_when_full"));
    if paused == Some(json!(false)) {
        config["limits"] = json!([]);
    }
}

/// Walls were only on or off until 0.2.
fn walls(config: &mut Value) {
    for upgrades in ["/upgrades", "/builder/upgrades"] {
        if let Some(walls) = config.pointer_mut(&format!("{upgrades}/walls"))
            && walls.is_boolean()
        {
            *walls = json!({ "on": walls });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coc_bot::config::Config;

    #[test]
    fn a_pause_becomes_a_limit() {
        let limits = |farming: Value| {
            let old = json!({ "configs": [{ "config": { "farming": farming } }] });
            let new = update(old)["configs"][0]["config"].take();
            serde_json::from_value::<Config>(new).unwrap().limits
        };
        let usual = Config::default().limits;
        assert_eq!(limits(json!({ "pause_when_full": true })), usual);
        assert_eq!(limits(json!({ "on": true })), usual);
        assert!(limits(json!({ "pause_when_full": false })).is_empty());
        assert_eq!(update(json!({})), json!({}));
    }

    #[test]
    fn walls_stay_on() {
        let old = json!({ "configs": [{ "config": {
            "upgrades": { "walls": true }, "builder": { "upgrades": { "walls": false } }
        } }] });
        let new = update(old)["configs"][0]["config"].take();
        let config: Config = serde_json::from_value(new).unwrap();
        assert!(config.upgrades.walls.on && config.upgrades.walls.gold);
        assert!(!config.builder.upgrades.walls.on);
    }
}
