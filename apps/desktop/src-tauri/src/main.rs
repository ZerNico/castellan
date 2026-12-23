//! The desktop app: the server runs inside, and the window shows its page like a
//! browser would. The window has no rights of its own.

// No console window next to the app on Windows, in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::error::Error;

use coc_bot::known::Folders;
use coc_device::Server as Adb;
use coc_server::Config;
use tauri::window::Color;
use tauri::{App, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tokio::net::TcpListener;

/// The same as without a window, so a browser on this computer can open it, too.
/// If something else is there it's any free one.
const PORT: u16 = 7450;

fn main() {
    tauri::Builder::default()
        .setup(open)
        .run(tauri::generate_context!())
        .expect("the app can't start");
}

fn open(app: &mut App) -> Result<(), Box<dyn Error>> {
    let data = app.path().app_data_dir()?;
    let config = Config {
        adb: Adb::new(coc_device::program()),
        own: data.join("app"),
        folders: Folders {
            assets: data.join("assets"),
            bundle: app.path().resource_dir()?.join("bundle"),
        },
        password: None,
    };
    // Bound before the window opens, so it can't show something else.
    let listener = tauri::async_runtime::block_on(async {
        match TcpListener::bind(("127.0.0.1", PORT)).await {
            Ok(listener) => Ok(listener),
            Err(_) => TcpListener::bind(("127.0.0.1", 0)).await,
        }
    })?;
    let url: Url = format!("http://{}", listener.local_addr()?).parse()?;
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = coc_server::first::serve(listener, config).await {
            eprintln!("the server stopped: {e}");
            handle.exit(1);
        }
    });
    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
        .title("Castellan")
        .inner_size(1180.0, 800.0)
        .min_inner_size(380.0, 560.0)
        .background_color(Color(241, 234, 221, 255))
        .build()?;
    Ok(())
}
