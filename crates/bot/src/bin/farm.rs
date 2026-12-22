//! Farms on a device from the command line:
//!
//!     farm SERIAL [ATTACKS] [LEAST LOOT]
//!
//! Needs everything under `data/` (or `$COC_DATA`).

use std::path::PathBuf;

use coc_bot::{
    farm::{Farm, GAME},
    known::Known,
    rng::Rng,
    screen::Screen,
};
use coc_device::{Device, Server};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("farm SERIAL [ATTACKS] [LEAST LOOT]")?;
    let number = |at: usize, or| args.get(at).map_or(Ok(or), |v| v.parse::<u32>());
    let (attacks, least) = (number(1, 1)?, number(2, 6000)?);
    let data = PathBuf::from(std::env::var("COC_DATA").unwrap_or("data".into()));

    let known = Known::load(&data)?;
    let profile = serde_json::from_slice(&std::fs::read(data.join("touch/profile.json"))?)?;
    let device = Device::open(Server::new(None), serial).await?;
    if !device.is_running(GAME).await? {
        device.start(GAME).await?;
    }
    let seed = std::time::UNIX_EPOCH.elapsed()?.as_nanos() as u64;
    let screen = Screen::new(device, known, profile, seed).await?;
    let mut farm = Farm {
        screen,
        rng: Rng::new(seed),
        least,
    };
    for attack in 1..=attacks {
        println!("attack {attack}");
        match farm.once(15).await? {
            Some(loot) => println!("done, it had {} gold and {} elixir", loot.gold, loot.elixir),
            None => println!("nothing worth attacking"),
        }
    }
    Ok(())
}
