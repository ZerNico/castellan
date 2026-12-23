//! BlueStacks 5. adb has to be switched on in its settings. It has no command to stop an
//! instance, and ending its process could damage it.

use super::{Brand, Found, List};

pub const BRAND: Brand = Brand {
    name: "BlueStacks",
    program: "HD-Player.exe",
    within: &[""],
    usual: &["Program Files/BlueStacks_nxt"],
    list: List::Reads("ProgramData/BlueStacks_nxt/bluestacks.conf", parse),
    start: |key| vec!["--instance".into(), key.into()],
    stop: None,
};

/// BlueStacks Air has one instance and keeps the same kind of file.
pub const MAC: Brand = Brand {
    program: "BlueStacks",
    usual: &["Applications/BlueStacks.app/Contents/MacOS"],
    list: List::Reads(
        "Users/Shared/Library/Application Support/BlueStacks/bluestacks.conf",
        parse,
    ),
    start: |_| Vec::new(),
    ..BRAND
};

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
                running: None,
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
}
