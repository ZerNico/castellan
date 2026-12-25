//! What the bot needs to play: tables, the font, and the pictures it compares.
//! Much less than training.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::training::OVERLAYS;
use crate::{
    Clips, Config, DEFAULT_SHA, DEFAULT_VERSION, Game, Part, Pose, Progress, Rect, Result,
    Selection, Set,
};

/// Counts up when the bot needs something new.
const NEEDS: u32 = 4;
/// Says which needs a folder was made for, and with which version of the game.
const MARK: &str = "playing.txt";
/// Tables whose rows have an icon.
const ICONS: [&str; 6] = [
    "characters",
    "spells",
    "heroes",
    "pets",
    "character_items",
    "resources",
];
/// Where the pictures of buildings and traps are, for choosing them, and the files they're from.
/// The Builder Base has its own.
pub const PICTURES: [(&str, &str); 2] = [
    ("pictures", "sc/buildings.sc"),
    ("pictures2", "sc/buildings2.sc"),
];
/// Plenty for every sprite.
const AREA: Rect = Rect {
    x0: -2000,
    y0: -2000,
    x1: 2000,
    y1: 2000,
};

/// Whether everything is there. A folder made for training has all of it.
pub fn is_ready(assets: &Path) -> bool {
    let made = std::fs::read_to_string(assets.join(MARK)).unwrap_or_default();
    let needs = made.split_whitespace().next();
    needs == Some(NEEDS.to_string().as_str()) || is_for_training(assets)
}

fn is_for_training(assets: &Path) -> bool {
    assets.join("sceneries").is_dir()
}

/// Which version of the game a folder is from, like `19.32.26`. `None` if it was made for
/// training.
pub fn version(assets: &Path) -> Option<String> {
    let made = std::fs::read_to_string(assets.join(MARK)).unwrap_or_default();
    let version = made.split_whitespace().nth(2).unwrap_or(DEFAULT_VERSION);
    (!is_for_training(assets)).then(|| version.into())
}

/// Downloads what's missing and draws the pictures. Stays at the version that's there.
pub fn prepare(assets: &Path, notify: &(dyn Fn(Progress) + Sync)) -> Result<()> {
    let made = std::fs::read_to_string(assets.join(MARK)).unwrap_or_default();
    let mut words = made.split_whitespace().skip(1);
    let number = |version: &str| -> Vec<u32> {
        version
            .split('.')
            .filter_map(|part| part.parse().ok())
            .collect()
    };
    let sha = match (words.next(), words.next()) {
        (Some(sha), Some(version)) if number(version) > number(DEFAULT_VERSION) => sha,
        _ => DEFAULT_SHA,
    };
    prepare_version(assets, sha, notify)
}

/// The same with another version of the game, by its folder on the asset server.
pub fn prepare_version(assets: &Path, sha: &str, notify: &(dyn Fn(Progress) + Sync)) -> Result<()> {
    let config = Config {
        sha: sha.into(),
        keep_downloads: false,
        ..Config::new(assets)
    };
    let game = Game::open(&config, notify)?;
    game.export(&selection(&game)?)?;
    let mark = format!("{NEEDS} {sha} {}", game.version());
    std::fs::write(assets.join(MARK), mark)?;
    Ok(())
}

pub fn selection(game: &Game) -> Result<Selection> {
    let named = |names: Vec<String>| Clips::Named(names);
    let set = |dir: &str, sc: &str, clips, frames, scale| Set {
        dir: dir.into(),
        parts: vec![Part {
            sc: sc.into(),
            clips,
            area: AREA,
        }],
        pose: Pose::default(),
        only_posed: false,
        frames,
        scale,
    };
    // Buildings whose level, fill or direction the bot reads.
    let mut looks = Vec::new();
    let mut last = String::new();
    for row in game.table("logic/buildings.csv")? {
        if let Some(name) = row.get("Name").filter(|name| !name.is_empty()) {
            last.clone_from(name);
        }
        if ["Town Hall", "Elixir Collector", "Air Sweeper"].contains(&last.as_str())
            && let Some(export) = row.get("ExportName")
        {
            looks.push(export.clone());
        }
    }
    let mut icons = Vec::new();
    for table in ICONS {
        for row in game.table(&format!("logic/{table}.csv"))? {
            // Some events have files of their own.
            if let Some(icon) = row.get("IconExportName")
                && !icon.is_empty()
                && row.get("IconSWF").is_none_or(|sc| sc == "sc/ui.sc")
                && !icons.contains(icon)
            {
                icons.push(icon.clone());
            }
        }
    }
    let mut looks_of_all = Vec::new();
    for table in ["buildings", "traps"] {
        let rows = game.table(&format!("logic/{table}.csv"))?;
        looks_of_all.extend(looks_of(&rows).into_values());
    }
    let pictures = PICTURES.map(|(dir, sc)| {
        let own = looks_of_all.iter().filter(|(from, _)| from == sc);
        let own = own.map(|(_, export)| export.clone()).collect();
        set(dir, sc, named(own), 1, 1)
    });
    let overlays = OVERLAYS.map(String::from).to_vec();
    let mut sets = vec![
        set("overlays", "sc/ui.sc", named(overlays), 4, 1),
        set("hud/icons", "sc/ui.sc", named(icons), 1, 2),
        set("buildings", "sc/buildings.sc", named(looks.clone()), 8, 1),
    ];
    sets.extend(pictures);
    for fill in [0.3, 0.65, 0.99] {
        sets.push(Set {
            pose: Pose {
                pin: vec![("resource".into(), fill)],
                hide: Vec::new(),
            },
            only_posed: true,
            ..set(
                &format!("states/fill{fill}"),
                "sc/buildings.sc",
                named(looks.clone()),
                8,
                1,
            )
        });
    }
    let tables = game.files().filter(|file| {
        file.starts_with("logic/") && file.ends_with(".csv") || *file == "localization/texts.csv"
    });
    Ok(Selection {
        tables: tables.map(String::from).collect(),
        files: vec![
            (
                "font/Supercell-Magic_5.ttf".into(),
                "font/Supercell-Magic.ttf".into(),
            ),
            (
                "font/CCBackBeat-Light_5.ttf".into(),
                "font/CCBackBeat-Light.ttf".into(),
            ),
        ],
        sets,
    })
}

/// What buildings or traps look like at a level in the middle, by the keys of their names: the
/// file and the picture in it. Those of the home village go before those with the same name in
/// the Builder Base.
pub fn looks_of(rows: &[HashMap<String, String>]) -> BTreeMap<String, (String, String)> {
    let text = |row: &HashMap<String, String>, key: &str| row.get(key).cloned().unwrap_or_default();
    let mut levels: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut last = String::new();
    for row in rows {
        // Mostly only the first level has the name.
        let name = text(row, "Name");
        if !name.is_empty() && name != last {
            levels.push((text(row, "TID"), Vec::new()));
            last = name;
        }
        let export = text(row, "ExportName");
        if let Some((_, all)) = levels.last_mut()
            && !export.is_empty()
        {
            all.push((text(row, "SWF"), export));
        }
    }
    let mut out = BTreeMap::new();
    for (name, all) in levels {
        if let Some(look) = all.get(all.len() / 2) {
            out.entry(name).or_insert_with(|| look.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_says_what_its_from() {
        let folder = std::env::temp_dir().join(format!("coc-playing-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mark = |text: &str| std::fs::write(folder.join(MARK), text).unwrap();
        assert!(!is_ready(&folder));
        mark(&NEEDS.to_string());
        assert!(is_ready(&folder));
        assert_eq!(version(&folder).as_deref(), Some(DEFAULT_VERSION));
        mark(&format!("{NEEDS} abc 20.1.2"));
        assert!(is_ready(&folder));
        assert_eq!(version(&folder).as_deref(), Some("20.1.2"));
        mark("1 abc 20.1.2");
        assert!(!is_ready(&folder));
        std::fs::create_dir(folder.join("sceneries")).unwrap();
        assert!(is_ready(&folder) && version(&folder).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
