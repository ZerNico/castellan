//! Selects a building in the village that's open, taps some of its buttons one after the
//! other, and saves what the screen shows then:
//!
//!     select SERIAL CLASS NAME PICTURE.png [BUTTON...]

use std::path::PathBuf;
use std::time::Duration;

use coc_bot::known::Folders;
use coc_bot::player::Player;
use coc_device::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [serial, class, name, picture, buttons @ ..] = &args[..] else {
        return Err("select SERIAL CLASS NAME PICTURE.png [BUTTON...]".into());
    };
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let folders = Folders::within(&data);
    tracing_subscriber::fmt()
        .with_env_filter("coc_bot=debug")
        .with_target(false)
        .init();
    let report = Box::new(|_| {});
    let mut player = Player::open(Server::new(None), serial, &folders, report).await?;
    let screen = player.screen();
    println!("selected: {}", screen.select(class, name).await?);
    for button in buttons {
        screen.choose_button(button).await?;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    let frame = screen.device.frame().await?;
    let file = std::io::BufWriter::new(std::fs::File::create(picture)?);
    let mut png = png::Encoder::new(file, frame.width as u32, frame.height as u32);
    png.set_color(png::ColorType::Rgb);
    png.write_header()?.write_image_data(&frame.pixels)?;
    Ok(())
}
