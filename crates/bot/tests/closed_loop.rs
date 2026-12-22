//! The bot against the simulator, on every screen size.

use coc_bot::run::{SCREENS, explore, tap_all};

#[test]
fn taps_every_building_on_every_screen() {
    for (name, w, h) in SCREENS {
        for seed in 1..=8 {
            let t = tap_all(name, w, h, seed);
            let s = &t.summary;
            let per_goal = s.gestures as f64 / s.goals as f64;
            println!("{name} seed {seed}: {per_goal:.2} gestures per building, {s:?}");
            assert_eq!(s.done, s.goals, "{name} seed {seed}: {s:?}");
            assert_eq!(s.taps_wrong, 0, "{name} seed {seed}: {s:?}");
            assert_eq!(s.hud_taps, 0, "{name} seed {seed}: {s:?}");
            assert!(
                per_goal < 3.0,
                "{name} seed {seed}: {per_goal:.2} gestures per building"
            );
        }
    }
}

#[test]
fn maps_the_village_from_the_town_hall() {
    for (name, w, h) in SCREENS {
        for seed in 1..=4 {
            let (t, map) = explore(name, w, h, seed);
            assert_eq!(
                t.summary.done, t.summary.goals,
                "{name} seed {seed}: {:?}",
                t.summary
            );
            for b in &t.buildings {
                let found = map
                    .iter()
                    .filter(|k| k.kind == b.kind && (k.center - b.center()).len() < 1e-9)
                    .count();
                assert_eq!(found, 1, "{name} seed {seed}: {b:?} mapped {found} times");
            }
            assert_eq!(
                map.len(),
                t.buildings.len(),
                "{name} seed {seed}: extra buildings on the map"
            );
        }
    }
}
