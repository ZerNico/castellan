//! A small selection, like an app would make at its first start: one still
//! image per Town Hall level and the logic tables, without keeping downloads.
//!
//! `cargo run --release -p coc-assets --example town_halls -- OUT`

use std::time::Instant;

use coc_assets::{Clips, Config, Game, Part, Pose, Rect, Result, Selection, Set};

fn main() -> Result<()> {
    let out = std::env::args().nth(1).ok_or("usage: town_halls OUT")?;
    let start = Instant::now();
    let config = Config {
        keep_downloads: false,
        ..Config::new(out)
    };
    let game = Game::open(&config, &|_| {})?;

    let levels = game.table("logic/buildings.csv")?;
    let levels: Vec<_> = levels.iter().filter(|r| r["Name"] == "Town Hall").collect();
    let clips = levels.iter().map(|r| r["ExportName"].clone()).collect();
    let selection = Selection {
        tables: game
            .files()
            .filter(|f| f.starts_with("logic/") && f.ends_with(".csv"))
            .map(String::from)
            .collect(),
        sets: vec![Set {
            dir: "town_halls".into(),
            parts: vec![Part {
                sc: levels[0]["SWF"].clone(),
                clips: Clips::Named(clips),
                area: Rect {
                    x0: -500,
                    y0: -500,
                    x1: 500,
                    y1: 500,
                },
            }],
            pose: Pose::default(),
            only_posed: false,
            frames: 1,
            scale: 1,
        }],
        ..Selection::default()
    };
    let report = game.export(&selection)?;
    println!(
        "{:.1} MB in {:.1?}",
        report.downloaded as f64 / 1e6,
        start.elapsed()
    );
    Ok(())
}
