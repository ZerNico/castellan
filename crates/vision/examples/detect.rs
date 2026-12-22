//! Prints what the detector finds as JSON, to compare it with the Python one.
//!
//!     detect MODEL SIDE FRAME.png...

#[path = "../tests/common/mod.rs"]
mod common;

use std::time::Instant;

use coc_vision::Detector;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut detector = Detector::open(args[0].as_ref()).unwrap();
    let side = args[1].parse().unwrap();
    for path in &args[2..] {
        let frame = common::read(path.as_ref());
        let start = Instant::now();
        let found = detector.find(&frame, 0.5, side).unwrap();
        let ms = start.elapsed().as_millis() as u64;
        let found: Vec<_> = found.iter().map(|f| (f.class, f.score, f.area)).collect();
        println!(
            "{}",
            serde_json::json!({ "file": path, "ms": ms, "found": found })
        );
    }
}
