//! Commands of the user's own, for what no brand's program can start:
//!
//! ```json
//! [{ "address": "localhost:5555", "start": ["/path/start.sh"], "stop": ["/path/stop.sh"] }]
//! ```
//!
//! The file is only ever read. Whoever can use the web page shouldn't be able to run any
//! program on the computer.

use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

use crate::{Error, Result};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub address: String,
    pub start: Vec<String>,
    #[serde(default)]
    pub stop: Option<Vec<String>>,
}

pub fn read(file: &Path) -> Result<Vec<Own>> {
    let text = match std::fs::read(file) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        text => text?,
    };
    let wrong = |e| Error::Odd(format!("{}: {e}", file.display()));
    serde_json::from_slice(&text).map_err(wrong)
}
