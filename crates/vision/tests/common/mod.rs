//! Screenshots aren't in git, so tests on them are skipped without `data/`.

// Not every test needs all of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use coc_game::Frame;

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A checked list of answers, if it's there.
pub fn answers(name: &str) -> Option<Vec<serde_json::Value>> {
    let path = root().join("data/testset").join(name);
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("skipped: no {}", path.display());
        return None;
    };
    Some(serde_json::from_str(&text).unwrap())
}

pub fn read(path: &Path) -> Frame {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    let channels = info.color_type.samples();
    let pixels = data.chunks_exact(channels).flat_map(|p| [p[0], p[1], p[2]]);
    Frame::new(info.width as usize, info.height as usize, pixels.collect())
}
