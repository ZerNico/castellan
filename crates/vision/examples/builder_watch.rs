//! Reads the damage and the cards of a Builder Base battle from every picture of a video:
//!
//!     ffmpeg -i battle.h264 -fps_mode passthrough -f rawvideo -pix_fmt rgb24 - | builder_watch FONTS WIDTH HEIGHT [CARD...]
//!
//! Prints one line of JSON per picture: the damage, and `[x, state, hero, health, usable, charges]`
//! for each card, with how many units it still has. The first ones also have the levels on the cards. `training/builder.py` uses it.
//! FONTS is the folder with the game's fonts, CARD the middle of each card in pixels if it's known.

use std::io::Read;

use coc_game::Frame;
use coc_vision::screens::builder::{self, Card, State};
use coc_vision::text::lettering::{Lettering, Shape, UNITS, gray};
use serde_json::json;

type Corner = (i64, i64);

/// Numbers on a card: their size, their line, and how far their middle is from the card's.
/// The selected card is a bit higher.
const LEVEL: (f64, f64, f64) = (14.6, 617.3, -24.2);
const COUNT: (f64, f64, f64) = (14.25, 540.4, 20.8);
const HIGHER: f64 = 7.0;
const HIGHEST: u32 = 45;
const MOST: u32 = 12;
/// In how many pictures the levels are read.
const FIRST: usize = 5;

/// Which number up to `most` fits best there.
fn read(
    fit_at: impl Fn(&Shape, Corner, Corner) -> f32,
    lettering: &Lettering,
    unit: f64,
    middle: f64,
    (size, line, aside): (f64, f64, f64),
    texts: impl Iterator<Item = (u32, String)>,
) -> Option<u32> {
    let fits = texts.filter_map(|(value, text)| {
        let wide = lettering.width(&text) * size * unit;
        let shape = lettering.draw(&text, 0.0, 0.0, size * unit, unit);
        let x = middle + aside * unit - wide / 2.0;
        let from = ((x - 4.0) as i64, ((line - HIGHER) * unit) as i64);
        let to = ((x + 4.0) as i64, ((line + 1.5) * unit) as i64);
        let fit = fit_at(&shape, from, to);
        // A part of a longer one fits, too.
        (fit > 0.72).then_some((fit + 0.03 * text.len() as f32, value))
    });
    fits.max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, value)| value)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [fonts, width, height, middles @ ..] = &args[..] else {
        panic!("builder_watch FONTS WIDTH HEIGHT [CARD...]")
    };
    let font =
        |name| Lettering::new(std::fs::read(format!("{fonts}/{name}.ttf")).unwrap()).unwrap();
    let (lettering, small) = (font("Supercell-Magic"), font("CCBackBeat-Light"));
    let (width, height) = (width.parse().unwrap(), height.parse().unwrap());
    let middles: Vec<f64> = middles.iter().map(|x| x.parse().unwrap()).collect();
    let mut pixels = vec![0; width * height * 3];
    let mut input = std::io::stdin().lock();
    let mut n = 0;
    while input.read_exact(&mut pixels).is_ok() {
        let frame = Frame::new(width, height, pixels.clone());
        assert!(frame.height as f64 > UNITS / 2.0, "too small to read");
        let cards = if middles.is_empty() {
            builder::cards(&frame)
        } else {
            builder::cards_at(&frame, &middles)
        };
        let told: Vec<_> = cards
            .iter()
            .map(|card| {
                let state = match card.state {
                    State::Ready => "ready",
                    State::Fighting => "fighting",
                    State::Gone => "gone",
                };
                let health = (card.health * 100.0).round();
                json!([
                    card.at.0,
                    state,
                    card.hero,
                    health,
                    card.usable,
                    card.charges
                ])
            })
            .collect();
        let mut line = json!({"damage": builder::damage(&frame, &lettering), "cards": told});
        let (gray, unit) = (gray(&frame), height as f64 / UNITS);
        let fit_at = |shape: &Shape, from, to| shape.best(&gray, from, to).0;
        let count = |card: &Card| {
            let texts = (0..=MOST).map(|n| (n, format!("{n}x")));
            read(fit_at, &lettering, unit, card.at.0, COUNT, texts)
        };
        line["counts"] = cards.iter().map(count).collect();
        if n < FIRST {
            let level = |card: &Card| {
                let texts = (1..=HIGHEST).map(|n| (n, n.to_string()));
                read(fit_at, &small, unit, card.at.0, LEVEL, texts)
            };
            line["levels"] = cards.iter().map(level).collect();
        }
        println!("{line}");
        n += 1;
    }
}
