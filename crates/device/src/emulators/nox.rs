//! NoxPlayer. adb is always on.

use super::{Brand, Found, List, words};

pub const BRAND: Brand = Brand {
    name: "Nox",
    program: "NoxConsole.exe",
    within: &["", "bin"],
    usual: &["Program Files/Nox", "Program Files (x86)/Nox"],
    list: List::Asks(&["list"], parse),
    start: |key| words(&format!("launch -index:{key}")),
    stop: Some(|key| words(&format!("quit -index:{key}"))),
};

/// Name, title, three windows, process. The index is the line.
fn parse(text: &str) -> Vec<Found> {
    let lines = text
        .lines()
        .map(|line| line.trim().split(',').collect::<Vec<_>>());
    let lines = lines.filter(|cells| cells.len() >= 6);
    let line = |(index, cells): (usize, Vec<&str>)| {
        // The second one's port isn't next to the first one's.
        let port = if index == 0 {
            62001
        } else {
            62024 + index as u16
        };
        let process = cells.last().and_then(|process| process.parse::<i64>().ok());
        Found {
            key: index.to_string(),
            title: cells[1].into(),
            ports: vec![port],
            running: Some(process.is_some_and(|process| process > 0)),
        }
    };
    lines.take(100).enumerate().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let all = parse("nox,NoxPlayer,2032678,1704928,3567547,7456\r\nNox_1,Farm,0,0,0,-1\r\n");
        assert_eq!(
            (all[0].running, &all[0].ports[..]),
            (Some(true), &[62001][..])
        );
        assert_eq!(
            (all[1].running, &all[1].ports[..]),
            (Some(false), &[62025][..])
        );
        assert_eq!((&*all[1].key, &*all[1].title), ("1", "Farm"));
    }
}
