//! Opening the detector. What it finds is measured by `training/score.py`.

mod common;

use coc_vision::Detector;

#[test]
fn several_can_be_open() {
    let model = common::root().join("data/models/detector.onnx");
    if !model.exists() {
        eprintln!("skipped: no {}", model.display());
        return;
    }
    // One for each device, and a new one after a bot was stopped.
    let first = Detector::open(&model).unwrap();
    let mut second = Detector::open(&model).unwrap();
    drop(first);
    drop(Detector::open(&model).unwrap());
    let empty = coc_game::Frame::new(64, 64, vec![0; 64 * 64 * 3]);
    assert!(second.find(&empty, 0.5, 1.0).unwrap().is_empty());
}
