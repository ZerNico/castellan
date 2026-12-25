//! Plays battles in the Builder Base with an army that changes every time, to record them:
//!
//!     CASTELLAN_RECORD=FOLDER builder_drill SERIAL BATTLES [SEED] [PLANS.json]
//!
//! Every other army has only one kind of troop, which shows best what it does. Heroes take turns.
//! With plans they take turns instead: `[{"hero": "...", "troops": ["..."], "script": "FILE"}]`,
//! where the script can be left out. Nothing is collected or upgraded. The last army stays in the
//! game.

use std::collections::HashMap;
use std::path::PathBuf;

use coc_bot::config::{Builder, BuilderArmy, Upgrades};
use coc_bot::known::{Folders, choices};
use coc_bot::player::Player;
use coc_device::Server;
use serde::Deserialize;

const PLACES: usize = 8;

#[derive(Deserialize)]
struct Plan {
    #[serde(flatten)]
    army: Army,
    script: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Army {
    hero: String,
    troops: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("builder_drill SERIAL BATTLES [SEED]")?;
    let battles: usize = args.get(1).ok_or("how many battles?")?.parse()?;
    let first: usize = args.get(2).map_or(Ok(0), |seed| seed.parse())?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    tracing_subscriber::fmt().with_target(false).init();
    let plans: Vec<Plan> = match args.get(3) {
        Some(file) => serde_json::from_slice(&std::fs::read(file)?)?,
        None => Vec::new(),
    };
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
    let mut scripts = HashMap::new();
    for script in plans.iter().filter_map(|plan| plan.script.as_ref()) {
        scripts.insert(
            script.display().to_string(),
            std::fs::read_to_string(script)?,
        );
    }
    player.set_scripts(scripts);
    for i in first..first + battles {
        let plan = (!plans.is_empty()).then(|| &plans[i % plans.len()]);
        let kinds = if i % 2 == 0 { 1 } else { 3 };
        // Steps that share nothing with how many there are bring everyone together in the end.
        let troops = (0..PLACES).map(|place| {
            let kind = (place * kinds / PLACES) * 5;
            troops[(i / 2 + kind) % troops.len()].clone()
        });
        let army = plan.map_or_else(
            || BuilderArmy {
                hero: heroes[(i / 4) % heroes.len()].clone(),
                troops: troops.collect(),
            },
            |plan| BuilderArmy {
                hero: plan.army.hero.clone(),
                troops: plan.army.troops.clone(),
            },
        );
        let script = plan.and_then(|plan| plan.script.as_ref());
        let script = script.map(|file| file.display().to_string());
        let settings = Builder {
            on: true,
            collect: false,
            boost: false,
            star_bonus: false,
            battles: 1,
            upgrades: Upgrades::default(),
            army: Some(army),
            script,
            ..Builder::default()
        };
        println!("{i}: {:?} {:?}", settings.script, settings.army);
        if let Err(e) = player.visit_builder_base(&settings, &|| true).await {
            println!("{i} went wrong: {e}");
        }
    }
    Ok(())
}
