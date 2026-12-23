//! MuMu Player 12 and later. adb is always on.

use serde_json::Value;

use super::{Brand, Found, List, words};

pub const BRAND: Brand = Brand {
    name: "MuMuPlayer",
    program: "MuMuManager.exe",
    within: &["", "nx_main", "shell"],
    usual: &[
        "Program Files/Netease/MuMuPlayer",
        "Program Files/Netease/MuMuPlayerGlobal",
        "Program Files/Netease/MuMuPlayer-12.0",
        "Program Files/Netease/MuMuPlayerGlobal-12.0",
    ],
    list: List::Asks(&["info", "-v", "all"], parse),
    start: |key| words(&format!("control -v {key} launch")),
    stop: Some(|key| words(&format!("control -v {key} shutdown"))),
};

/// One instance, or all of them by their index.
fn parse(text: &str) -> Vec<Found> {
    let Ok(Value::Object(all)) = serde_json::from_str(text) else {
        return Vec::new();
    };
    let one = |index: u16, about: &Value| {
        let port = about["adb_port"].as_u64().and_then(|p| p.try_into().ok());
        // Without running it doesn't tell its port.
        let mut ports = vec![port.unwrap_or(16384u16.saturating_add(32 * index))];
        if index == 0 {
            // Only the first one has these, too.
            ports.extend([5555, 7555]);
        }
        let is = |key: &str| about[key].as_bool().unwrap_or(false);
        Found {
            key: index.to_string(),
            title: about["name"].as_str().unwrap_or("MuMu").into(),
            ports,
            running: Some(is("is_process_started") || is("is_android_started")),
        }
    };
    if all.contains_key("name") {
        let index = &all["index"];
        let number = index.as_u64().map(|index| index.to_string());
        let index = number.or_else(|| index.as_str().map(String::from));
        let index = index.and_then(|index| index.parse().ok()).unwrap_or(0);
        return vec![one(index, &Value::Object(all))];
    }
    let indexed = all.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v)));
    let mut out: Vec<(u16, &Value)> = indexed.filter(|(index, _)| *index < 1000).collect();
    out.sort_by_key(|(index, _)| *index);
    out.into_iter()
        .map(|(index, about)| one(index, about))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_one_or_all() {
        let all = r#"{ "0": { "index": "0", "name": "Main", "is_process_started": true,
                              "is_android_started": true, "adb_port": 16384 },
                       "2": { "index": "2", "name": "Farm", "is_process_started": false } }"#;
        let all = parse(all);
        assert_eq!(
            (all[0].running, &all[0].ports[..]),
            (Some(true), &[16384, 5555, 7555][..])
        );
        assert_eq!(
            (all[1].running, &all[1].ports[..]),
            (Some(false), &[16448][..])
        );
        let one = parse(r#"{ "index": "1", "name": "Alone", "is_android_started": false }"#);
        assert_eq!((&*one[0].key, &one[0].ports[..]), ("1", &[16416][..]));
        assert!(parse("error").is_empty());
    }
}
