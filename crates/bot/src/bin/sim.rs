//! Runs the bot against the simulator on every test screen and writes the
//! runs to `data/sim/trace.js` for `crates/bot/viewer.html`.

use coc_bot::run::{SCREENS, explore, tap_all};

fn main() {
    let seed: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let mut traces = Vec::new();
    for (name, w, h) in SCREENS {
        let t = tap_all(&format!("Tap all, {name}"), w, h, seed);
        println!("{}: {:?}", t.name, t.summary);
        traces.push(t);
    }
    for (name, w, h) in [SCREENS[1], SCREENS[3], SCREENS[4]] {
        let (t, map) = explore(&format!("Map from town hall, {name}"), w, h, seed);
        println!(
            "{}: {:?}, mapped {} of {}",
            t.name,
            t.summary,
            map.len(),
            t.buildings.len()
        );
        traces.push(t);
    }
    std::fs::create_dir_all("data/sim").unwrap();
    let json = serde_json::to_string(&traces).unwrap();
    std::fs::write("data/sim/trace.js", format!("window.TRACES = {json};\n")).unwrap();
    println!("wrote data/sim/trace.js");
}
