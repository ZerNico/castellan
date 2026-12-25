//! Goes to another account's village, without playing it:
//!
//!     switch SERIAL PLACE_IN_THE_LIST...

use std::path::PathBuf;
use std::time::Instant;

use coc_bot::known::Folders;
use coc_bot::player::Player;
use coc_device::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let serial = args.first().ok_or("switch SERIAL PLACE_IN_THE_LIST...")?;
    let data = PathBuf::from(std::env::var("CASTELLAN_DATA").unwrap_or("data".into()));
    let folders = Folders::within(&data);
    let report = Box::new(|event| println!("{event:?}"));
    let mut player = Player::open(Server::new(None), serial, &folders, report).await?;
    let accounts = player.accounts().await?;
    println!("{} accounts", accounts.len());
    for place in &args[1..] {
        let start = Instant::now();
        let account = accounts.get(place.parse::<usize>()?);
        if !player
            .switch_to(account.ok_or("no such account")?, &mut false)
            .await?
        {
            return Err("it isn't signed in any more".into());
        }
        println!(
            "at account {place} after {:.1} s",
            start.elapsed().as_secs_f64()
        );
    }
    Ok(())
}
