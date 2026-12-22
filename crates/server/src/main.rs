//! Runs the server without a window.
//!
//! - `COC_BIND`: address to listen on, `127.0.0.1:7450` by default. Has to be
//!   this computer, because there's no login yet.
//! - `COC_DATA`: assets, models and the like, `data` by default. Settings are
//!   saved in `app` in there.
//!
//! `coc-server openapi` prints the API's description instead.

use std::path::PathBuf;

use std::future::IntoFuture;

use coc_device::Server as Adb;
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
    if !address.ip().is_loopback() {
        return Err(format!("{address} can be reached by others, and there's no login yet").into());
    }
    let own = data.join("app");
    let router = coc_server::router(Adb::new(None), data, own)?;
    println!("http://{address}");
    // Streams stay open for as long as someone looks, so it doesn't wait for them.
    tokio::select! {
        done = axum::serve(listener, router).into_future() => done?,
        _ = tokio::signal::ctrl_c() => {}
    }
    Ok(())
}
