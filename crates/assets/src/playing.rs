//! What the bot needs to play: tables, the font, and the pictures it compares.
//! Much less than training.

use std::path::Path;

use crate::training::OVERLAYS;
use crate::{Clips, Config, Game, Part, Pose, Progress, Rect, Result, Selection, Set};

/// Counts up when the bot needs something new.
const NEEDS: u32 = 2;
/// Says which needs a folder was made for.
const MARK: &str = "playing.txt";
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
    made == NEEDS.to_string() || assets.join("sceneries").is_dir()
}

/// Downloads what's missing and draws the pictures.
pub fn prepare(assets: &Path, notify: &(dyn Fn(Progress) + Sync)) -> Result<()> {
    let config = Config {
        keep_downloads: false,
        ..Config::new(assets)
    };
    let game = Game::open(&config, notify)?;
    game.export(&selection(&game)?)?;
    std::fs::write(assets.join(MARK), NEEDS.to_string())?;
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
    // Buildings whose level or fill the bot reads.
    let mut looks = Vec::new();
    let mut last = String::new();
    for row in game.table("logic/buildings.csv")? {
        if let Some(name) = row.get("Name").filter(|name| !name.is_empty()) {
            last.clone_from(name);
        }
        if ["Town Hall", "Elixir Collector"].contains(&last.as_str())
            && let Some(export) = row.get("ExportName")
        {
            looks.push(export.clone());
        }
    }
    let mut icons = Vec::new();
    for table in ["characters", "spells", "heroes"] {
        for row in game.table(&format!("logic/{table}.csv"))? {
            if let Some(icon) = row.get("IconExportName")
                && !icon.is_empty()
                && !icons.contains(icon)
            {
                icons.push(icon.clone());
            }
        }
    }
    let overlays = OVERLAYS.map(String::from).to_vec();
    let mut sets = vec![
        set("overlays", "sc/ui.sc", named(overlays), 4, 1),
        set("hud/icons", "sc/ui.sc", named(icons), 1, 2),
        set("buildings", "sc/buildings.sc", named(looks.clone()), 8, 1),
    ];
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
