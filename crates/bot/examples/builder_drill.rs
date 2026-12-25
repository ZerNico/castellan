//! Plays battles in the Builder Base with an army that changes every time, to record them:
//!
//!     CASTELLAN_RECORD=FOLDER builder_drill SERIAL BATTLES [SEED]
//!
//! Every other army has only one kind of troop, which shows best what it does. Heroes take turns.
//! Nothing is collected or upgraded. The last army stays in the game.

use std::path::PathBuf;

use coc_bot::config::{Builder, BuilderArmy, Upgrades};
use coc_bot::known::{Folders, choices};
use coc_bot::player::Player;
use coc_device::Server;

const PLACES: usize = 8;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("builder_drill SERIAL BATTLES [SEED]")?;
    let battles: usize = args.get(1).ok_or("how many battles?")?.parse()?;
    let first: usize = args.get(2).map_or(Ok(0), |seed| seed.parse())?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    tracing_subscriber::fmt().with_target(false).init();
    let choices = choices(&data.join("assets"))?;
    let names = |units: &[coc_bot::known::Unit]| -> Vec<String> {
        units.iter().map(|unit| unit.name.clone()).collect()
    };
    let (heroes, troops) = (
        names(&choices.builder_heroes),
        names(&choices.builder_troops),
    );
    let folders = Folders::within(&data);
    let mut player = Player::open(Server::new(None), serial, &folders, Box::new(|_| {})).await?;
    for i in first..first + battles {
        let kinds = if i % 2 == 0 { 1 } else { 3 };
        // Steps that share nothing with how many there are bring everyone together in the end.
        let troops = (0..PLACES).map(|place| {
            let kind = (place * kinds / PLACES) * 5;
            troops[(i / 2 + kind) % troops.len()].clone()
        });
        let settings = Builder {
            on: true,
            collect: false,
            boost: false,
            star_bonus: false,
            battles: 1,
            upgrades: Upgrades::default(),
            army: Some(BuilderArmy {
                hero: heroes[(i / 4) % heroes.len()].clone(),
                troops: troops.collect(),
            }),
            ..Builder::default()
        };
        println!("{i}: {:?}", settings.army);
        if let Err(e) = player.visit_builder_base(&settings, &|| true).await {
            println!("{i} went wrong: {e}");
        }
    }
    Ok(())
}
