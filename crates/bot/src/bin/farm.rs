//! Plays on a device from the command line:
//!
//!     farm SERIAL [ATTACKS] [CONFIG FILE]
//!
//! Before every attack it collects, and upgrades if the config says so. Needs
//! everything under `data/` (or `$COC_DATA`).

use std::path::PathBuf;

use coc_bot::{config::Config, farm::Farm, home::GAME, known::Known, rng::Rng, screen::Screen};
use coc_device::{Device, Server};
use coc_vision::upgrades::List;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("farm SERIAL [ATTACKS] [CONFIG FILE]")?;
    let attacks = args.get(1).map_or(Ok(1), |v| v.parse::<u32>())?;
    let config: Config = match args.get(2) {
        Some(file) => serde_json::from_slice(&std::fs::read(file)?)?,
        None => Config::default(),
    };
    let data = PathBuf::from(std::env::var("COC_DATA").unwrap_or("data".into()));

    let device = Device::open(Server::new(None), serial).await?;
    let known = Known::load(&data, device.frame().await?.height)?;
    let profile = serde_json::from_slice(&std::fs::read(data.join("touch/profile.json"))?)?;
    if !device.is_running(GAME).await? {
        device.start(GAME).await?;
    }
    let seed = std::time::UNIX_EPOCH.elapsed()?.as_nanos() as u64;
    let screen = Screen::new(device, known, profile, seed).await?;
    let mut farm = Farm {
        screen,
        rng: Rng::new(seed),
        least: config.farming.least_loot,
        order: config.farming.order,
    };
    for attack in 0..=attacks {
        if config.collect.on {
            println!("collected from {}", farm.screen.collect().await?);
        }
        for (list, on) in [
            (List::Buildings, config.upgrades.buildings.on),
            (List::Army, config.upgrades.research.on),
        ] {
            if on {
                let started = farm.screen.upgrade(&config.upgrades, list).await?;
                println!("{list:?}: {} started", started.len());
            }
        }
        if attack == attacks {
            break;
        }
        println!("attack {}", attack + 1);
        match farm.once(15).await? {
            Some(loot) => println!("done, it had {} gold and {} elixir", loot.gold, loot.elixir),
            None => println!("nothing worth attacking"),
        }
    }
    Ok(())
}
