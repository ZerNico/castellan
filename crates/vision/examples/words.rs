//! Prints the words found on frames: words FONT FRAME.png...

#[path = "../tests/common/mod.rs"]
mod common;

use coc_vision::{Lettering, Words};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lettering = Lettering::new(std::fs::read(&args[0]).unwrap()).unwrap();
    for path in &args[1..] {
        let frame = common::read(path.as_ref());
        let words = Words::new(&lettering, frame.height);
        let start = std::time::Instant::now();
        let found = words.find(&frame);
        println!("{path} {} ms {found:?}", start.elapsed().as_millis());
    }
}
