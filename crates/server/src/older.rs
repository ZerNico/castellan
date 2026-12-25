//! Settings that older versions saved or shared, brought up to date before they're read.

use coc_bot::config::{Config, WARDEN};
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};

use crate::store::{VERSION, open_id};

/// `playing` are the devices that were playing.
pub fn update(mut settings: Value, playing: &[String]) -> Value {
    if settings.get("version").is_none() && settings.is_object() {
        accounts(&mut settings, playing);
        settings["version"] = json!(VERSION);
    }
    let configs = settings.get_mut("configs").and_then(Value::as_array_mut);
    for named in configs.into_iter().flatten() {
        if let Some(config) = named.get_mut("config") {
            update_config(config);
        }
    }
    settings
}

/// Devices had a config until 0.3, and accounts only if they wanted another one. Every account
/// keeps what it used.
fn accounts(settings: &mut Value, playing: &[String]) {
    let configs = settings["configs"].as_array().cloned().unwrap_or_default();
    let first = configs
        .first()
        .map_or(Value::Null, |named| named["id"].clone());
    let devices = settings.get_mut("devices");
    let Some(devices) = devices.and_then(Value::as_object_mut) else {
        return;
    };
    for serial in playing {
        devices.entry(serial).or_insert_with(|| json!({}));
    }
    let mut used: Vec<Value> = Vec::new();
    for (serial, device) in devices {
        let Some(device) = device.as_object_mut() else {
            continue;
        };
        let own = device.remove("config").filter(|config| !config.is_null());
        let own = own.unwrap_or_else(|| first.clone());
        let had = configs.iter().find(|named| named["id"] == own);
        let had = |path: &str| had.and_then(|named| named["config"].pointer(path)).cloned();
        // These two always counted for the whole device.
        for (name, path) in [("breaks", "/breaks"), ("restart", "/recovery/restart")] {
            if let Some(value) = had(path) {
                device.entry(name).or_insert(value);
            }
        }
        let accounts = device.entry("accounts").or_insert_with(|| json!([]));
        let Some(accounts) = accounts.as_array_mut() else {
            continue;
        };
        if accounts.is_empty() {
            accounts.push(json!({ "id": open_id(serial), "on": true, "open": true }));
        }
        for account in accounts {
            if !account["config"].is_string() {
                account["config"] = own.clone();
            }
            used.push(account["config"].clone());
        }
    }
    // Walls were part of upgrading buildings, and only did something with them.
    for named in settings["configs"].as_array_mut().into_iter().flatten() {
        for upgrades in ["/config/upgrades", "/config/builder/upgrades"] {
            if let Some(upgrades) = named.pointer_mut(upgrades)
                && !had_walls(upgrades)
                && let Some(walls) = upgrades.get_mut("walls")
            {
                match walls {
                    Value::Object(walls) => walls.insert("on".into(), json!(false)),
                    walls => Some(std::mem::replace(walls, json!(false))),
                };
            }
        }
    }
    // A config that only one account has is its own now, unless the user gave it a name.
    let usual = |named: &Value| named["name"] == "Default";
    let configs = settings.get_mut("configs");
    if let Some(configs) = configs.and_then(Value::as_array_mut) {
        configs.retain(|named| used.contains(&named["id"]) || !usual(named) || is_changed(named));
        for named in configs.iter_mut().filter(|named| usual(named)) {
            if used.iter().filter(|id| **id == named["id"]).count() == 1 {
                named["name"] = Value::Null;
            }
        }
    }
}

fn is_changed(named: &Value) -> bool {
    let mut config = named["config"].clone();
    update_config(&mut config);
    serde_json::from_value::<Config>(config).map_or(true, |config| config != Config::default())
}

/// Whether walls were upgraded, if that was switched on.
fn had_walls(upgrades: &Value) -> bool {
    let never = upgrades
        .pointer("/buildings/never")
        .and_then(Value::as_array);
    let left_out = never.is_some_and(|never| never.contains(&json!("Wall")));
    upgrades.pointer("/buildings/on") == Some(&json!(true)) && !left_out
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
    abilities(config);
    // They're the device's since 0.3.
    if let Some(config) = config.as_object_mut() {
        config.remove("breaks");
        if let Some(recovery) = config.get_mut("recovery").and_then(Value::as_object_mut) {
            recovery.remove("restart");
        }
    }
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

/// It was one health for all heroes until 0.3.
fn abilities(config: &mut Value) {
    let farming = config.get_mut("farming").and_then(Value::as_object_mut);
    let Some(farming) = farming else { return };
    let Some(health) = farming.remove("ability_health") else {
        return;
    };
    let hero = |name: &str| {
        let ability = json!({ "below": health, "after": null, "protect": name == WARDEN });
        (name.to_string(), ability)
    };
    let names = [
        "Barbarian King",
        "Archer Queen",
        "Minion Prince",
        WARDEN,
        "Royal Champion",
        "Dragon Duke",
    ];
    // Half was usual, and still is.
    let changed = !health.is_null() && health != 50;
    let heroes: Map<String, Value> = names.into_iter().filter(|_| changed).map(hero).collect();
    farming.insert(
        "abilities".into(),
        json!({ "on": !health.is_null(), "heroes": heroes }),
    );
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

    use crate::store::Settings;

    #[test]
    fn a_pause_becomes_a_limit() {
        let limits = |farming: Value| {
            let old = json!({ "configs": [{ "config": { "farming": farming } }] });
            let new = update(old, &[])["configs"][0]["config"].take();
            serde_json::from_value::<Config>(new).unwrap().limits
        };
        let usual = Config::default().limits;
        assert_eq!(limits(json!({ "pause_when_full": true })), usual);
        assert_eq!(limits(json!({ "on": true })), usual);
        assert!(limits(json!({ "pause_when_full": false })).is_empty());
        assert_eq!(update(json!([]), &[]), json!([]));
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
    fn heroes_keep_the_health_they_had() {
        let abilities = |old: Value| {
            let mut config = json!({ "farming": { "ability_health": old } });
            update_config(&mut config);
            let config: Config = serde_json::from_value(config).unwrap();
            config.farming.abilities
        };
        assert_eq!(abilities(json!(50)), Config::default().farming.abilities);
        assert_eq!(abilities(Value::Null).of("Archer Queen"), None);
        let changed = abilities(json!(30));
        let (queen, warden) = (changed.of("Archer Queen"), changed.of(WARDEN));
        assert_eq!(
            queen.map(|one| (one.below, one.protect)),
            Some((Some(30), false))
        );
        assert_eq!(
            warden.map(|one| (one.below, one.protect)),
            Some((Some(30), true))
        );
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
    fn every_account_keeps_its_settings() {
        let config = |minutes: u32| {
            json!({ "breaks": { "play": { "from": minutes, "to": 90 },
            "rest": { "from": 5, "to": 9 } }, "recovery": { "elsewhere": 3, "restart": 6 } })
        };
        let old = json!({
            "configs": [
                { "id": "one", "name": "Default", "config": config(60) },
                { "id": "two", "name": "Farm", "config": config(70) },
                { "id": "three", "name": "Unused", "config": {} },
            ],
            "devices": {
                "a": { "name": "A", "config": "two", "minutes": 30, "accounts": [
                    { "id": "x", "on": true, "config": null },
                    { "id": "y", "on": false, "config": "one" },
                ] },
                "b": { "config": "two", "accounts": [] },
            },
        });
        let new = update(old, &["c".into()]);
        assert_eq!(update(new.clone(), &["c".into()]), new);
        let new: Settings = serde_json::from_value(new).unwrap();
        let of = |serial: &str| new.setup(serial);
        let configs = |serial: &str| -> Vec<String> {
            of(serial)
                .accounts
                .into_iter()
                .map(|one| one.config)
                .collect()
        };
        assert_eq!(configs("a"), ["two", "one"]);
        assert_eq!(
            (configs("b"), configs("c")),
            (vec!["two".into()], vec!["one".into()])
        );
        assert_eq!(of("a").options.minutes, 30);
        assert_eq!(of("a").options.breaks.unwrap().play.from, 70);
        assert_eq!(of("c").options.restart, Some(6));
        let open = &of("b").accounts[0];
        assert!(open.open && open.on && open.id == "open b");
        assert!(!of("a").accounts[0].open && !of("a").accounts[1].on);
        let names: Vec<_> = new.configs.iter().map(|one| one.name.as_deref()).collect();
        // Two accounts have the first one.
        assert_eq!(names, [Some("Default"), Some("Farm"), Some("Unused")]);
        assert_eq!(new.configs[0].config.recovery.elsewhere, 3);
    }

    #[test]
    fn walls_only_go_on_with_buildings() {
        let walls = |buildings: bool, walls: Value| {
            let upgrades = json!({ "buildings": { "on": buildings }, "walls": walls });
            let old = json!({ "configs": [{ "id": "one", "name": "Farm",
                "config": { "upgrades": upgrades } }], "devices": {} });
            let new: Settings = serde_json::from_value(update(old, &[])).unwrap();
            new.configs[0].config.upgrades.walls.on
        };
        assert!(walls(true, json!({ "on": true })) && walls(true, json!(true)));
        assert!(!walls(false, json!({ "on": true })) && !walls(false, json!(true)));
    }

    #[test]
    fn a_single_account_has_its_own() {
        let old = json!({ "configs": [{ "id": "one", "name": "Default", "config": {} }],
            "devices": { "a": { "config": null, "accounts": [] } } });
        let new: Settings = serde_json::from_value(update(old, &[])).unwrap();
        assert_eq!(new.configs[0].name, None);
        assert_eq!(new.setup("a").accounts[0].config, "one");
        // Nobody had played yet. What was set stays.
        let unused = |config: Value| {
            let old = json!({ "configs": [{ "id": "one", "name": "Default", "config": config }],
                "devices": {} });
            let new: Settings = serde_json::from_value(update(old, &[])).unwrap();
            new.configs
                .into_iter()
                .map(|one| one.name)
                .collect::<Vec<_>>()
        };
        assert!(unused(json!({})).is_empty());
        let changed = json!({ "farming": { "on": false } });
        assert_eq!(unused(changed), [Some("Default".into())]);
    }

    #[test]
    fn walls_stay_on() {
        let old = json!({ "configs": [{ "config": {
            "upgrades": { "walls": true }, "builder": { "upgrades": { "walls": false } }
        } }] });
        let new = update(old, &[])["configs"][0]["config"].take();
        let config: Config = serde_json::from_value(new).unwrap();
        assert!(config.upgrades.walls.on && config.upgrades.walls.gold);
        assert!(!config.builder.upgrades.walls.on);
    }
}
