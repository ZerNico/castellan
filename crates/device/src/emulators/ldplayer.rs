//! LDPlayer 9 and later. adb has to be switched on in an instance's settings.

use super::{Brand, Found, List, words};

pub const BRAND: Brand = Brand {
    name: "LDPlayer",
    program: "ldconsole.exe",
    within: &[""],
    usual: &["LDPlayer/LDPlayer14", "LDPlayer/LDPlayer9"],
    list: List::Asks(&["list2"], parse),
    start: |key| words(&format!("launch --index {key}")),
    stop: Some(|key| words(&format!("quit --index {key}"))),
};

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
            running: Some(process.parse::<i64>().is_ok_and(|process| process > 0)),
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
        assert_eq!(
            (all[0].running, &all[0].ports[..]),
            (Some(false), &[5555][..])
        );
        assert_eq!(
            (all[1].running, &all[1].ports[..]),
            (Some(true), &[5559][..])
        );
        assert_eq!(all[1].title, "Farm 2");
        assert!(parse("not a list").is_empty());
    }
}
