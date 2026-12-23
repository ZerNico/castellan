//! MEmu. adb is on from the start.

use super::{Brand, DPI, Found, HEIGHT, List, Step, Stop, WIDTH, words};

pub const BRAND: Brand = Brand {
    name: "MEmu",
    programs: &["memuc.exe"],
    within: &["", "MEmu"],
    usual: &["Program Files/Microvirt/MEmu", "Microvirt/MEmu"],
    adb: "adb.exe",
    list: List::Asks(&["listvms"], parse),
    start: |key| words(&format!("start -i {key}")),
    stop: Stop::Runs(|key| words(&format!("stop -i {key}"))),
    set_up: &[
        Step::Runs(|key| set(key, "is_customed_resolution", 1)),
        Step::Runs(|key| set(key, "resolution_width", WIDTH)),
        Step::Runs(|key| set(key, "resolution_height", HEIGHT)),
        Step::Runs(|key| set(key, "vbox_dpi", DPI)),
    ],
};

fn set(key: &str, name: &str, value: u32) -> Vec<String> {
    words(&format!("setconfigex -i {key} {name} {value}"))
}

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
            running: runs == "1" || process.is_some_and(|process| process > 0),
            machine: Some(match number {
                0 => "MemuHyperv VMs/MEmu/MEmu.memu".into(),
                n => format!("MemuHyperv VMs/MEmu_{n}/MEmu_{n}.memu"),
            }),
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
        assert_eq!((all[0].running, &all[0].ports[..]), (false, &[21503][..]));
        assert_eq!((all[1].running, &all[1].ports[..]), (true, &[21513][..]));
    }
}
