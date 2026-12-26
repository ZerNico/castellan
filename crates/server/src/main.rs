//! Runs the server without a window.
//!
//! - `CASTELLAN_BIND`: address to listen on, `127.0.0.1:7450` by default. With
//!   `0.0.0.0:7450` other devices can use it.
//! - `CASTELLAN_PASSWORD`: to log in with. Has to be there if others can reach it.
//! - `CASTELLAN_DATA`: the game's files and the models, downloaded on the first start, `data` by default.
//! - `CASTELLAN_SETTINGS`: where settings are saved, `app` in `CASTELLAN_DATA` by default.
//! - `CASTELLAN_UPDATES`: `off` never looks for a newer version.
//!
//! `castellan-server openapi` prints the API's description instead, and `castellan-server
//! health` says whether one runs, for Docker.

use std::path::PathBuf;

use coc_device::Server as Adb;
use coc_server::{Config, folders};
use tokio::net::{TcpListener, TcpStream};

const BIND: &str = "127.0.0.1:7450";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if std::env::args().nth(1).as_deref() == Some("openapi") {
        println!("{}", coc_server::api::description());
        return Ok(());
    }
    let env = |name, or: &str| std::env::var(name).unwrap_or(or.into());
    if std::env::args().nth(1).as_deref() == Some("health") {
        let bind = env("CASTELLAN_BIND", BIND);
        let port = bind.rsplit(':').next().unwrap_or_default();
        TcpStream::connect(format!("127.0.0.1:{port}")).await?;
        return Ok(());
    }
    let data = PathBuf::from(env("CASTELLAN_DATA", "data"));
    let listener = TcpListener::bind(env("CASTELLAN_BIND", BIND)).await?;
    let address = listener.local_addr()?;
    let password = std::env::var("CASTELLAN_PASSWORD")
        .ok()
        .filter(|p| !p.is_empty());
    if !address.ip().is_loopback() && password.is_none() {
        return Err(format!("set CASTELLAN_PASSWORD, others can reach {address}").into());
    }
    let own = std::env::var_os("CASTELLAN_SETTINGS").map_or(data.join("app"), PathBuf::from);
    let config = Config {
        adb: Adb::new(coc_device::program()),
        folders: folders(&data, &own),
        own,
        password,
        fetch: None,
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
