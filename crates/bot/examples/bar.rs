//! Reads the army on the bar and selects some units, without placing any:
//!
//!     bar SERIAL [UNIT NUMBERS]

use std::path::PathBuf;
use std::time::Instant;

use coc_bot::attack::bar::Bar;
use coc_bot::known::{Folders, Known};
use coc_bot::screen::Screen;
use coc_device::{Device, Server};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("bar SERIAL [UNIT NUMBERS]")?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let folders = Folders::within(&data);
    let profile = folders.touch_profile()?;
    let device = Device::open(Server::new(None), serial).await?;
    let height = device.frame().await?.height;
    let mut screen = Screen::new(
        device,
        Known::load(&folders, height)?,
        profile,
        1,
        Box::new(|_| {}),
    )
    .await?;
    let start = Instant::now();
    let mut bar = Bar::read(&mut screen).await?;
    for (i, slot) in bar.slots.iter().enumerate() {
        println!("{i}: {slot:?}");
    }
    println!("read in {} ms", start.elapsed().as_millis());
    for number in &args[1..] {
        let slot = bar
            .slots
            .get(number.parse::<usize>()?)
            .cloned()
            .ok_or("no such unit")?;
        bar.pick(&mut screen, &slot).await?;
        println!("selected {number} after {} ms", start.elapsed().as_millis());
    }
    Ok(())
}
