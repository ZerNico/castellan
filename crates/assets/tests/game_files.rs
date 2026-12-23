//! Exports a few real sprites. Needs the files `coc-assets setup` downloads,
//! and does nothing without them.

use std::fs;
use std::path::Path;

use coc_assets::{Clips, Config, Game, Manifest, Part, Pose, Rect, Selection, Set};

#[test]
fn exports_ground_patches() {
    let data = std::env::var_os("CASTELLAN_DATA").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
        Into::into,
    );
    let assets = data.join("assets");
    let Ok(manifest) = fs::read(assets.join("building_bases/manifest.json")) else {
        return;
    };
    let manifest: Manifest = serde_json::from_slice(&manifest).unwrap();
    let cached = |sha: &String| assets.join("cache/files").join(sha).exists();
    if !manifest.sources.values().all(cached) {
        return;
    }

    let out = std::env::temp_dir().join(format!("coc-assets-test-{}", std::process::id()));
    let config = Config {
        cache: assets.join("cache"),
        ..Config::new(&out)
    };
    let game = Game::open(&config, &|_| {}).unwrap();
    let selection = Selection {
        sets: vec![Set {
            dir: "bases".into(),
            parts: vec![Part {
                sc: "sc/building_bases.sc".into(),
                clips: Clips::Named(vec!["base_3x3".into(), "no_such_clip".into()]),
                area: Rect {
                    x0: -300,
                    y0: -300,
                    x1: 300,
                    y1: 300,
                },
            }],
            pose: Pose::default(),
            only_posed: false,
            frames: 1,
            scale: 1,
        }],
        ..Selection::default()
    };
    assert_eq!(game.export(&selection).unwrap().exported, 1);
    // Nothing changed, so the second run has nothing to do.
    assert_eq!(game.export(&selection).unwrap().current, 1);

    let made: Manifest =
        serde_json::from_slice(&fs::read(out.join("bases/manifest.json")).unwrap()).unwrap();
    fs::remove_dir_all(&out).unwrap();
    assert_eq!(made.missing, ["no_such_clip"]);
    let [base] = &made.exports[..] else {
        panic!("one export expected")
    };
    // A 3 by 3 patch covers at least 3 tiles of 55 by 41 pixels, around the clip's top corner.
    assert!(
        (160..=200).contains(&base.width) && (120..=150).contains(&base.height),
        "{}x{}",
        base.width,
        base.height
    );
    assert_eq!(base.frames, 1);
}
