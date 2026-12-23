//! Runs the server without a window.
//!
//! - `COC_BIND`: address to listen on, `127.0.0.1:7450` by default. With
//!   `0.0.0.0:7450` other devices can use it.
//! - `COC_PASSWORD`: to log in with. Has to be there if others can reach it.
//! - `COC_DATA`: the game's files, downloaded on the first start, `data` by default.
//! - `COC_BUNDLE`: what comes with the bot, `bundle` in `COC_DATA` by default.
//! - `COC_SETTINGS`: where settings are saved, `app` in `COC_DATA` by default.
//!
//! `coc-server openapi` prints the API's description instead.

use std::path::PathBuf;

use coc_bot::known::Folders;
use coc_device::Server as Adb;
use coc_server::Config;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if std::env::args().nth(1).as_deref() == Some("openapi") {
        println!("{}", coc_server::api::description());
        return Ok(());
    }
    let env = |name, or: &str| std::env::var(name).unwrap_or(or.into());
    let data = PathBuf::from(env("COC_DATA", "data"));
    let listener = TcpListener::bind(env("COC_BIND", "127.0.0.1:7450")).await?;
    let address = listener.local_addr()?;
    let password = std::env::var("COC_PASSWORD").ok().filter(|p| !p.is_empty());
    if !address.ip().is_loopback() && password.is_none() {
        return Err(format!("set COC_PASSWORD, others can reach {address}").into());
    }
    let folder = |name, or: PathBuf| std::env::var_os(name).map_or(or, PathBuf::from);
    let config = Config {
        adb: Adb::new(coc_device::program()),
        own: folder("COC_SETTINGS", data.join("app")),
        folders: Folders {
            assets: data.join("assets"),
            bundle: folder("COC_BUNDLE", data.join("bundle")),
        },
        password,
    };
    println!("http://{address}");
    // Streams stay open for as long as someone looks, so it doesn't wait for them.
    tokio::select! {
        done = coc_server::first::serve(listener, config) => done?,
        () = stopped() => {}
    }
    // A download may still run, and would be waited for.
    std::process::exit(0)
}

/// Ctrl-C, or how Docker and the system end a program.
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut end) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = end.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
