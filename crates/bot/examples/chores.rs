//! Does once what a config wants between attacks, in the village that's open. A `{}` is the
//! config everything starts with:
//!
//!     chores SERIAL CONFIG.json

use std::path::PathBuf;
use std::time::Instant;

use coc_bot::known::Folders;
use coc_bot::live::{Live, Scripts};
use coc_bot::player::Player;
use coc_device::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [serial, config] = &args[..] else {
        return Err("chores SERIAL CONFIG.json".into());
    };
    let config = serde_json::from_slice(&std::fs::read(config)?)?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let folders = Folders::within(&data);
    let start = Instant::now();
    tracing_subscriber::fmt()
        .with_env_filter("coc_bot=debug")
        .with_target(false)
        .init();
    let report = Box::new(|_| {});
    let mut player = Player::open(Server::new(None), serial, &folders, report).await?;
    player
        .chores(&Live::always(config, Scripts::new()), false)
        .await?;
    println!("{:5.1} done", start.elapsed().as_secs_f64());
    Ok(())
}
