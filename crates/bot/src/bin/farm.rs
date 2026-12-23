//! Plays on a device from the command line:
//!
//!     farm SERIAL [ATTACKS] [CONFIG FILE]
//!
//! With `here` for ATTACKS it attacks the base that's in view, like one of the goblins'.
//!
//! Does the chores before every attack and after the last one. Needs everything
//! under `data/` (or `$CASTELLAN_DATA`). Scripts are named by their files in the config.

use std::path::PathBuf;

use coc_bot::{
    config::Config,
    known::Folders,
    player::{Player, Visits},
    report::Event,
};
use coc_device::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("farm SERIAL [ATTACKS] [CONFIG FILE]")?;
    let here = args.get(1).is_some_and(|v| v == "here");
    let attacks = args
        .get(1)
        .filter(|_| !here)
        .map_or(Ok(1), |v| v.parse::<u32>())?;
    let config: Config = match args.get(2) {
        Some(file) => serde_json::from_slice(&std::fs::read(file)?)?,
        None => Config::default(),
    };
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let folders = Folders::within(&data);
    let report = Box::new(|event| match event {
        Event::Log(line) => println!("{line}"),
        Event::Screen(_) | Event::Units(_) => {}
        other => println!("{other:?}"),
    });
    let mut player = Player::open(Server::new(None), serial, &folders, report).await?;
    let rules = config.farming.rules.iter().map(|rule| &rule.script);
    let named = rules.chain([&config.builder.script]).flatten();
    let scripts = named.map(|file| Ok((file.clone(), std::fs::read_to_string(file)?)));
    player.set_scripts(scripts.collect::<std::io::Result<_>>()?);
    if here {
        return player.attack_in_view(&config).await;
    }
    let mut visits = Visits::new();
    for _ in 0..attacks {
        player.chores(&config).await?;
        player.builder(&config, "", &mut visits).await?;
        player.attack(&config).await?;
    }
    player.chores(&config).await?;
    player.builder(&config, "", &mut visits).await
}
