//! MEmu. adb is always on.

use super::{Brand, Found, List, words};

pub const BRAND: Brand = Brand {
    name: "MEmu",
    program: "memuc.exe",
    within: &["", "MEmu"],
    usual: &["Program Files/Microvirt/MEmu", "Microvirt/MEmu"],
    list: List::Asks(&["listvms"], parse),
    start: |key| words(&format!("start -i {key}")),
    stop: Some(|key| words(&format!("stop -i {key}"))),
};

/// Index, title, window, whether it runs, process.
fn parse(text: &str) -> Vec<Found> {
    let line = |line: &str| {
        let cells: Vec<&str> = line.trim().split(',').collect();
        let [index, title, _, runs, ..] = cells[..] else {
            return None;
        };
        let number: u16 = index.parse().ok().filter(|index| *index < 1000)?;
        let process = cells.get(4).and_then(|process| process.parse::<i64>().ok());
        Some(Found {
            key: index.into(),
            title: title.into(),
            ports: vec![21503 + 10 * number],
            running: Some(runs == "1" || process.is_some_and(|process| process > 0)),
        })
    };
    text.lines().filter_map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let all = parse("0,MEmu,0,0,0\r\n1,Farm,264872,1,10144\r\n");
        assert_eq!(
            (all[0].running, &all[0].ports[..]),
            (Some(false), &[21503][..])
        );
        assert_eq!(
            (all[1].running, &all[1].ports[..]),
            (Some(true), &[21513][..])
        );
    }
}
