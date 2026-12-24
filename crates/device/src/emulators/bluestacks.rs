//! BlueStacks 5. adb is off until it's switched on, for all instances at once. There's no
//! command to stop one, so its window is closed.

use std::path::{Path, PathBuf};

use super::find::{Places, registered};
use super::{Brand, DPI, Found, HEIGHT, List, Step, Stop, WIDTH};

pub const BRAND: Brand = Brand {
    name: "BlueStacks",
    programs: &["HD-Player.exe"],
    within: &[""],
    usual: &[
        "Program Files/BlueStacks_nxt",
        "Program Files/BlueStacks_msi5",
    ],
    adb: "HD-Adb.exe",
    list: List::Reads(settings, parse),
    start: |key| vec!["--instance".into(), key.into()],
    stop: Stop::Ends,
    set_up: &[Step::Edits(
        |places, program, _| settings(places, program),
        with_adb_and_size,
    )],
};

/// BlueStacks Air keeps the same kind of file, and has several instances by now, too.
pub const MAC: Brand = Brand {
    programs: &["BlueStacks"],
    usual: &["Applications/BlueStacks.app/Contents/MacOS"],
    adb: "hd-adb",
    list: List::Reads(settings_on_mac, parse),
    set_up: &[Step::Edits(
        |places, program, _| settings_on_mac(places, program),
        with_adb_and_size,
    )],
    ..BRAND
};

/// MSI has an edition of its own.
fn settings(places: &Places, program: &Path) -> Option<PathBuf> {
    let is_msi = program.to_string_lossy().contains("BlueStacks_msi5");
    let edition = if is_msi {
        "BlueStacks_msi5"
    } else {
        "BlueStacks_nxt"
    };
    let folder = registered(&format!("SOFTWARE\\{edition}"), "UserDefinedDir");
    let file = folder.map(|folder| folder.join("bluestacks.conf"));
    file.filter(|file| file.is_file())
        .or_else(|| places.file(&format!("ProgramData/{edition}/bluestacks.conf")))
}

fn settings_on_mac(places: &Places, _: &Path) -> Option<PathBuf> {
    places.file("Users/Shared/Library/Application Support/BlueStacks/bluestacks.conf")
}

/// Changes or adds lines, and leaves everything else as it is.
fn with_adb_and_size(text: &str, key: &str, port: u16) -> Option<String> {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let own = |name: &str| format!("bst.instance.{key}.{name}");
    for (name, value) in [
        ("bst.enable_adb_access".into(), 1),
        (own("adb_port"), port.into()),
        (own("status.adb_port"), port.into()),
        (own("fb_width"), WIDTH),
        (own("fb_height"), HEIGHT),
        (own("dpi"), DPI),
    ] {
        let new = format!("{name}=\"{value}\"");
        let is = |line: &&mut String| line.split('=').next().map(str::trim) == Some(&name);
        match lines.iter_mut().find(is) {
            Some(line) => *line = new,
            None => lines.push(new),
        }
    }
    (!text.is_empty()).then(|| lines.join(end) + end)
}

/// Lines like `bst.instance.Pie64.display_name="Farm"`.
fn parse(text: &str) -> Vec<Found> {
    let values = || {
        text.lines().filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            let (instance, what) = key.trim().strip_prefix("bst.instance.")?.split_once('.')?;
            Some((instance, what, value.trim().trim_matches('"')))
        })
    };
    let mut out: Vec<Found> = Vec::new();
    for (instance, what, value) in values() {
        let known = out.iter().position(|found| found.key == instance);
        let at = known.unwrap_or_else(|| {
            out.push(Found {
                key: instance.into(),
                title: instance.into(),
                ports: Vec::new(),
                running: false,
                machine: None,
            });
            out.len() - 1
        });
        match what {
            "display_name" if !value.is_empty() => out[at].title = value.into(),
            // The one it really got comes first, it differs from the wanted one if that
            // was taken.
            "status.adb_port" => out[at].ports.splice(..0, value.parse()).for_each(drop),
            "adb_port" => out[at].ports.extend(value.parse::<u16>()),
            _ => {}
        }
    }
    for found in &mut out {
        found.ports.dedup();
    }
    out.retain(|found| !found.ports.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_settings() {
        let text = "bst.enable_adb_access=\"1\"\n\
                    bst.instance.Pie64.adb_port=\"5555\"\n\
                    bst.instance.Pie64.display_name=\"BlueStacks App Player\"\n\
                    bst.instance.Pie64.status.adb_port=\"5555\"\n\
                    bst.instance.Pie64_1.adb_port=\"5565\"\n\
                    bst.instance.Pie64_1.status.adb_port=\"5575\"\n\
                    bst.instance.Old.dpi=\"240\"\n";
        let all = parse(text);
        assert_eq!(all.len(), 2);
        assert_eq!((&*all[0].key, &all[0].ports[..]), ("Pie64", &[5555][..]));
        assert_eq!(all[0].title, "BlueStacks App Player");
        assert_eq!(
            (&*all[1].title, &all[1].ports[..]),
            ("Pie64_1", &[5575, 5565][..])
        );
    }

    #[test]
    fn opens_the_chosen_instance_on_a_mac_too() {
        assert_eq!((MAC.start)("Tiramisu64_1"), ["--instance", "Tiramisu64_1"]);
    }

    #[test]
    fn changes_only_its_lines() {
        let old = "bst.a=\"x=y\"\r\nbst.instance.Pie64.dpi=\"160\"\r\n\
                   bst.instance.Pie64_1.dpi=\"160\"\r\nbst.enable_adb_access=\"0\"\r\n";
        let new = with_adb_and_size(old, "Pie64_1", 5575).unwrap();
        let start = "bst.a=\"x=y\"\r\nbst.instance.Pie64.dpi=\"160\"\r\n\
                     bst.instance.Pie64_1.dpi=\"240\"\r\nbst.enable_adb_access=\"1\"\r\n";
        assert!(new.starts_with(start), "{new}");
        assert!(new.contains("bst.instance.Pie64_1.status.adb_port=\"5575\"\r\n"));
        assert!(
            new.ends_with(
                "Pie64_1.fb_width=\"1280\"\r\nbst.instance.Pie64_1.fb_height=\"720\"\r\n"
            )
        );
        assert_eq!(with_adb_and_size(&new, "Pie64_1", 5575).unwrap(), new);
    }
}
