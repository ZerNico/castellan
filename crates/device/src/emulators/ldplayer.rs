//! LDPlayer 9 and later. adb can be off in an instance's settings.

use serde_json::Value;

use super::{Brand, DPI, Found, HEIGHT, List, Step, Stop, WIDTH, words};

pub const BRAND: Brand = Brand {
    name: "LDPlayer",
    programs: &["ldconsole.exe", "dnconsole.exe"],
    within: &[""],
    usual: &[
        "LDPlayer/LDPlayer14",
        "LDPlayer/LDPlayer9",
        "leidian/LDPlayer9",
    ],
    adb: "adb.exe",
    list: List::Asks(&["list2"], parse),
    start: |key| words(&format!("launch --index {key}")),
    stop: Stop::Runs(|key| words(&format!("quit --index {key}"))),
    // The program writes the same file, so it goes first.
    set_up: &[
        Step::Runs(|key| {
            words(&format!(
                "modify --index {key} --resolution {WIDTH},{HEIGHT},{DPI}"
            ))
        }),
        Step::Edits(
            |_, program, key| {
                let file = format!("vms/config/leidian{key}.config");
                Some(program.parent()?.join(file)).filter(|file| file.is_file())
            },
            |text, _, _| with_adb(text),
        ),
    ],
};

/// 1 is for this computer only.
fn with_adb(text: &str) -> Option<String> {
    let mut settings: Value = serde_json::from_str(text).ok()?;
    let all = settings.as_object_mut()?;
    all.insert("basicSettings.adbDebug".into(), 1.into());
    serde_json::to_string_pretty(&settings).ok()
}

/// Stands for the desktop.
const NONE: u16 = 9999;

/// Index, title, two windows, whether Android runs, process, and more in newer versions.
fn parse(text: &str) -> Vec<Found> {
    let line = |line: &str| {
        let cells: Vec<&str> = line.trim().split(',').collect();
        let [index, title, _, _, _, process, ..] = cells[..] else {
            return None;
        };
        let number: u16 = index.parse().ok().filter(|index| *index < NONE)?;
        Some(Found {
            key: index.into(),
            title: title.into(),
            ports: vec![5555 + 2 * number],
            running: process.parse::<i64>().is_ok_and(|process| process > 0),
            machine: None,
        })
    };
    text.lines().filter_map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let text = "0,LDPlayer,0,0,0,-1,-1,960,540,160\r\n\
                    2,Farm 2,1312,2100,1,8120,9004,1280,720,240\r\n99999,,0,0,0,0,0,0,0,0\r\n";
        let all = parse(text);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].running, &all[0].ports[..]), (false, &[5555][..]));
        assert_eq!((all[1].running, &all[1].ports[..]), (true, &[5559][..]));
        assert_eq!(all[1].title, "Farm 2");
        assert!(parse("not a list").is_empty());
    }

    #[test]
    fn switches_adb_on() {
        let old = r#"{ "basicSettings.fps": 60, "basicSettings.adbDebug": 0, "name": "Ä" }"#;
        let new: Value = serde_json::from_str(&with_adb(old).unwrap()).unwrap();
        assert_eq!(new["basicSettings.adbDebug"], 1);
        assert_eq!(
            (&new["basicSettings.fps"], &new["name"]),
            (&60.into(), &"Ä".into())
        );
        assert!(with_adb("").is_none());
    }
}
