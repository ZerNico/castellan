//! MuMuPlayer Pro for Macs. Its program needs the app to be open, which `open` does. What
//! it prints isn't documented, so anything with an index counts as an instance.

use serde_json::{Value, json};

use super::{Brand, DPI, Found, HEIGHT, List, Step, Stop, WIDTH, words};

pub const BRAND: Brand = Brand {
    name: "MuMuPlayer",
    programs: &["mumutool"],
    within: &[""],
    usual: &[
        "Applications/MuMuPlayer.app/Contents/MacOS",
        "Applications/MuMuPlayer Pro.app/Contents/MacOS",
    ],
    adb: "MuMuEmulator.app/Contents/MacOS/tools/adb",
    list: List::Asks(&["info", "all"], |text| {
        let mut out = Vec::new();
        if let Ok(all) = serde_json::from_str(text) {
            collect(&all, &mut out);
        }
        out
    }),
    start: |key| words(&format!("open {key}")),
    stop: Stop::Runs(|key| words(&format!("close {key}"))),
    set_up: &[Step::Runs(|key| {
        let size = format!("{WIDTH}x{HEIGHT}");
        let settings = json!({ "resolutionWidthHeight": size, "resolutionDPI": DPI });
        let mut line = words(&format!("config {key} --setting"));
        line.push(settings.to_string());
        line
    })],
};

fn collect(value: &Value, out: &mut Vec<Found>) {
    let number = |value: &Value| {
        let text = value.as_str().and_then(|text| text.parse().ok());
        value.as_u64().or(text).and_then(|n| u16::try_from(n).ok())
    };
    match value {
        Value::Array(all) => all.iter().for_each(|one| collect(one, out)),
        Value::Object(about) => {
            let Some(index) = about.get("index").and_then(number).filter(|i| *i < 1000) else {
                return about.values().for_each(|one| collect(one, out));
            };
            let port = about.get("adb_port").and_then(number);
            let text = |key| about.get(key).and_then(Value::as_str);
            out.push(Found {
                key: index.to_string(),
                title: text("name").unwrap_or("MuMu").into(),
                ports: vec![port.unwrap_or(16384u16.saturating_add(32 * index))],
                running: text("state") == Some("running") || port.is_some(),
                machine: None,
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_instances_anywhere() {
        let List::Asks(_, parse) = BRAND.list else {
            panic!("it asks")
        };
        let text = r#"{ "return": { "results": [
            { "index": 0, "name": "Farm", "state": "running", "adb_port": 16400 },
            { "index": "1", "name": "Other", "state": "stopped" } ] } }"#;
        let all = parse(text);
        assert_eq!((all[0].running, all[0].ports[0]), (true, 16400));
        assert_eq!((all[1].running, all[1].ports[0]), (false, 16416));
        assert!(parse("invalidPort").is_empty());
    }
}
