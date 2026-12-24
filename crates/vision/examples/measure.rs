//! Finds how large a text is on a picture and where, to teach the bot a new window:
//!
//!     measure FONT PICTURE.png TEXT...
//!
//! Prints the fit, the size, and the text's middle and line, all in units of the game's
//! screen: from the left, from the middle and from the right.

use coc_vision::Lettering;
use coc_vision::text::lettering::{UNITS, gray};

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [font, picture, texts @ ..] = &args[..] else {
        panic!("measure FONT PICTURE.png TEXT...")
    };
    let lettering = Lettering::new(std::fs::read(font).unwrap()).unwrap();
    let frame = common::read(std::path::Path::new(picture));
    let (gray, unit) = (gray(&frame), frame.height as f64 / UNITS);
    let (w, h) = (frame.width as i64, frame.height as i64);
    for text in texts {
        let mut best = (0.0, 0.0, 0.0, 0.0);
        for step in 0..112 {
            let size = 5.0 + 0.25 * f64::from(step);
            let wide = lettering.width(text) * size * unit;
            let shape = lettering.draw(text, 0.0, 0.0, size * unit, unit);
            let from = (0, (size * unit) as i64);
            let all = shape.places(&gray, from, (w - wide as i64, h - 4), 0.6, |u, v| {
                (u + v) % 2 == 0
            });
            for (fit, u, v) in all {
                if fit > best.0 {
                    best = (fit, size, u as f64 + wide / 2.0, v as f64);
                }
            }
        }
        let (fit, size, x, y) = best;
        let middle = w as f64 / 2.0;
        println!(
            "{text:24} fit {fit:.2} size {size:5.2} line {:6.1} middle {:7.1} | {:7.1} | {:7.1}",
            y / unit,
            x / unit,
            (x - middle) / unit,
            (w as f64 - x) / unit
        );
    }
}
