//! Settings that older versions saved or shared, brought up to date before they're read.

use coc_bot::config::Config;
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

pub fn update(mut settings: Value) -> Value {
    let configs = settings.get_mut("configs").and_then(Value::as_array_mut);
    for named in configs.into_iter().flatten() {
        if let Some(config) = named.get_mut("config") {
            update_config(config);
        }
    }
    settings
}

/// A config that someone shared, for serde.
pub fn config<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Config>, D::Error> {
    let Some(mut config) = Option::<Value>::deserialize(from)? else {
        return Ok(None);
    };
    update_config(&mut config);
    serde_json::from_value(config).map_err(D::Error::custom)
}

fn update_config(config: &mut Value) {
    pause_when_full(config);
    walls(config);
    army(config);
}

/// It was only the place of a saved one until 0.3.
fn army(config: &mut Value) {
    let Some(army) = config.pointer_mut("/farming/army") else {
        return;
    };
    if army.is_null() {
        *army = json!({ "kind": "current" });
    } else if army.is_number() {
        *army = json!({ "kind": "recipe", "place": army });
    }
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
    use coc_bot::config::Army;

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
    fn shared_ones_can_be_older_too() {
        #[derive(Deserialize)]
        struct New {
            #[serde(deserialize_with = "config")]
            config: Option<Config>,
        }
        let read = |config: Value| {
            serde_json::from_value::<New>(json!({ "config": config })).map(|new| new.config)
        };
        let old = json!({ "farming": { "pause_when_full": false }, "upgrades": { "walls": true } });
        let new = read(old).unwrap().unwrap();
        assert!(new.limits.is_empty() && new.upgrades.walls.on);
        assert!(read(Value::Null).unwrap().is_none());
        assert!(read(json!({ "typo": 1 })).is_err());
    }

    #[test]
    fn a_saved_army_stays_chosen() {
        let army = |old: Value| {
            let mut config = json!({ "farming": { "army": old } });
            update_config(&mut config);
            let config: Config = serde_json::from_value(config).unwrap();
            config.farming.army
        };
        assert_eq!(army(Value::Null), Army::Current);
        assert_eq!(army(json!(3)), Army::Recipe { place: 3 });
        let link = json!({ "kind": "link", "code": "u1x0" });
        assert_eq!(
            army(link),
            Army::Link {
                code: "u1x0".into()
            }
        );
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
