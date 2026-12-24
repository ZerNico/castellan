//! Selects a building in the village that's open, taps some of its buttons one after the
//! other, and saves what the screen shows then:
//!
//!     select SERIAL CLASS NAME PICTURE.png [BUTTON...]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use coc_bot::known::Folders;
use coc_bot::player::Player;
use coc_bot::report::Event;
use coc_device::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [serial, class, name, picture, buttons @ ..] = &args[..] else {
        return Err("select SERIAL CLASS NAME PICTURE.png [BUTTON...]".into());
    };
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let folders = Folders::within(&data);
    let start = Instant::now();
    let report = Box::new(move |event| {
        if let Event::Log(line) = event {
            println!("{:5.1} {line}", start.elapsed().as_secs_f64());
        }
    });
    let mut player = Player::open(Server::new(None), serial, &folders, report).await?;
    let screen = player.screen();
    println!("selected: {}", screen.select(class, name).await?);
    for button in buttons {
        println!("{button}: {}", screen.choose_button(button).await?);
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    let frame = screen.device.frame().await?;
    let file = std::io::BufWriter::new(std::fs::File::create(picture)?);
    let mut png = png::Encoder::new(file, frame.width as u32, frame.height as u32);
    png.set_color(png::ColorType::Rgb);
    png.write_header()?.write_image_data(&frame.pixels)?;
    Ok(())
}
