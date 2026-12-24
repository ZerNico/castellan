//! Tells what the bot sees on a picture, to find out why it does something, or whether
//! something new is recognized:
//!
//!     see PICTURE.png
//!
//! Everything it can recognize on whole screens is asked here once. Places are in pixels.

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use coc_bot::known;
use coc_bot::screen::view::View;
use coc_game::Frame;
use coc_vision::screens::rewards::Rewards;
use coc_vision::screens::windows::ALL;
use coc_vision::screens::{
    battle, builder, cart, clan_games, daily, donations, shop, speech, supers,
};
use coc_vision::text::words::inset;
use coc_vision::{Lettering, Scene, Words};

type Error = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), Error> {
    let picture = std::env::args().nth(1).ok_or("see PICTURE.png")?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let assets = data.join("assets");
    let font = |name: &str| -> Result<Lettering, Error> {
        Ok(Lettering::new(std::fs::read(
            assets.join("font").join(name),
        )?)?)
    };
    let (letters, signs) = (font("Supercell-Magic.ttf")?, font("CCBackBeat-Light.ttf")?);
    let mut frame = read(Path::new(&picture))?;
    let words = Words::new(&letters, frame.height).find(&frame);
    frame.inset = inset(frame.layout(), &words).unwrap_or(0);
    let scene = Scene::new(&frame, &letters);
    println!("  notch: {} pixels on both sides", frame.inset);
    say("view", Some(View::seen(&frame, &words)));
    for word in &words {
        let front = if word.lit { "" } else { ", behind a window" };
        println!("  word {:?} at {:?}{front}", word.word, word.at);
    }
    for (name, window) in &ALL {
        say(&format!("window {name}"), window.button(&frame, &letters));
    }
    say("introduction", speech::answer(&frame));
    say("daily reward", daily::claim(&frame));

    println!("at home:");
    say("storages", battle::stored(&scene));
    say("how full they are", Some(battle::fills(&frame)));
    say("free gift", shop::gift(&frame, &letters));
    say("loot cart", cart::cart(&frame, &signs));
    say("super troops' sign", supers::sign(&frame, &signs));
    say("in the Builder Base", yes(builder::shown(&frame)));
    say("full gold and elixir there", Some(builder::full(&frame)));
    say(
        "star bonus there",
        yes(builder::has_bonus(&frame, &letters)),
    );

    println!("in a battle:");
    say("loot", battle::loot(&scene));
    say("damage", battle::damage(&scene));
    say("result", battle::outcome(&scene));

    println!("rewards:");
    for rewards in [Rewards::Achievements, Rewards::Season, Rewards::Journey] {
        say(&format!("{rewards:?} news"), rewards.news(&frame, &letters));
        say(&format!("{rewards:?} tab"), rewards.tab(&frame, &letters));
        let claims = rewards.claims(&frame, &letters);
        say(&format!("{rewards:?} claims"), some(claims));
    }

    println!("clan:");
    let requests = donations::requests(&frame, &letters, &signs);
    say("requests", some(requests));
    if donations::is_open(&frame, &letters) {
        let units = known::units(&assets)?;
        say("gifts", Some(donations::gifts(&frame, &units)));
    }
    say("way to the Clan Games", clan_games::entry(&frame, &letters));
    if clan_games::is_open(&frame, &letters) {
        say("running challenge", clan_games::running(&frame));
        let tiles = clan_games::tiles(&frame, &letters);
        say("challenges", some(tiles));
    }
    Ok(())
}

/// Only what's there, so the list stays short.
fn say(what: &str, seen: Option<impl Debug>) {
    if let Some(seen) = seen {
        println!("  {what}: {seen:.2?}");
    }
}

fn yes(is: bool) -> Option<&'static str> {
    is.then_some("yes")
}

fn some<T>(all: Vec<T>) -> Option<Vec<T>> {
    (!all.is_empty()).then_some(all)
}

fn read(path: &Path) -> Result<Frame, Error> {
    let file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut reader = png::Decoder::new(file).read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut data)?;
    let channels = info.color_type.samples();
    let pixels = data.chunks_exact(channels).flat_map(|p| [p[0], p[1], p[2]]);
    Ok(Frame::new(
        info.width as usize,
        info.height as usize,
        pixels.collect(),
    ))
}
