//! Loads saved armies one after the other, without attacking:
//!
//!     army SERIAL PLACE...
//!
//! Places count from 1. Prints which units each one has.

use std::path::PathBuf;

use coc_bot::{
    known::{Folders, Known},
    screen::Screen,
    view::View,
};
use coc_device::{Device, Server};
use coc_vision::Word;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("army SERIAL PLACE...")?;
    let data = PathBuf::from(std::env::var("COC_DATA").unwrap_or("data".into()));
    let folders = Folders::within(&data);
    let profile = folders.touch_profile()?;
    let device = Device::open(Server::new(None), serial).await?;
    let height = device.frame().await?.height;
    let known = Known::load(&folders, height)?;
    let mut screen = Screen::new(device, known, profile, 1, Box::new(|_| {})).await?;
    screen.home().await?;
    for place in &args[1..] {
        loop {
            let look = screen.look().await?;
            match look.view {
                View::Home => screen.go(&look, Word::Battle).await?,
                View::BattleMenu => screen.go(&look, Word::FindMatch).await?,
                View::Army => break,
                _ => screen.clear(&look).await?,
            }
        }
        let place: usize = place.parse()?;
        let start = std::time::Instant::now();
        let found = screen.load_army(place - 1).await?;
        let view = screen.look().await?.view;
        println!(
            "{place}: {found} after {} ms, now {view:?}",
            start.elapsed().as_millis()
        );
        let frame = screen.device.frame().await?;
        let mut out = format!("P6 {} {} 255\n", frame.width, frame.height).into_bytes();
        out.extend(&frame.pixels);
        std::fs::write(std::env::temp_dir().join(format!("army-{place}.ppm")), out)?;
    }
    screen.home().await?;
    Ok(())
}
