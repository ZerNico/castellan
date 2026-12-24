//! Sets an army without an attack, from one of the game's links or a saved one by its place:
//!
//!     army SERIAL CODE|PLACE
//!
//! CODE is what follows after `army=`, like `h0-1u10x0-5x1s2x2`.

use std::path::PathBuf;

use coc_bot::config::Army;
use coc_bot::known::Folders;
use coc_bot::player::Player;
use coc_bot::report::Event;
use coc_device::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [serial, code] = &args[..] else {
        return Err("army SERIAL CODE|PLACE".into());
    };
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let report = Box::new(|event| {
        if let Event::Log(line) = event {
            println!("{line}");
        }
    });
    let folders = Folders::within(&data);
    let mut player = Player::open(Server::new(None), serial, &folders, report).await?;
    let screen = player.screen();
    let army = match code.parse() {
        Ok(place) => Army::Recipe { place },
        Err(_) => Army::Link { code: code.clone() },
    };
    Ok(screen.set_army(&army).await?)
}
