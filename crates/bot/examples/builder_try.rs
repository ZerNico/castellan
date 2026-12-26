//! Tries scripts for the Builder Base in the simulator, with all plans of a file like for
//! `builder_drill`, against all made-up bases:
//!
//!     builder_try PLANS.json

use std::path::PathBuf;

use coc_battle::GameData;
use coc_bot::config::BuilderArmy;
use coc_bot::known;
use coc_bot::trial::builder::{Tables, run, targets};
use serde_json::Value;

type Failure = Box<dyn std::error::Error + Send + Sync>;

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let file = std::env::args().nth(1).ok_or("builder_try PLANS.json")?;
    let plans: Vec<Value> = serde_json::from_slice(&std::fs::read(file)?)?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let assets = data.join("assets");
    let game = GameData::load(&assets.join("tables/logic"))?;
    let (facts, abilities) = (known::building_facts(&assets)?, known::abilities(&assets)?);
    let walks = known::walks(&assets)?;
    let tables = Tables {
        facts: &facts,
        walks: &walks,
        abilities: &abilities,
    };
    for plan in plans {
        let army: BuilderArmy = serde_json::from_value(
            serde_json::json!({"hero": plan["hero"], "troops": plan["troops"]}),
        )?;
        let script = match plan["script"].as_str() {
            Some(file) => std::fs::read_to_string(file)?,
            None => String::new(),
        };
        let mut line = String::new();
        for base in targets(&game) {
            let hall = base.builder_hall;
            match run(&game, tables, &script, hall, &army).await {
                Ok(trial) => {
                    let problem = trial.problem.map(|p| format!(" ({p})")).unwrap_or_default();
                    line += &format!("  {hall}: {}% {}*{problem}", trial.percent, trial.stars);
                }
                Err(e) => line += &format!("  {hall}: {e}"),
            }
        }
        println!("{} {}:{line}", plan["script"], plan["troops"][0]);
    }
    Ok(())
}
