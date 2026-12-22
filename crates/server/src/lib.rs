//! The bot's server: runs a bot per device and serves the API and the web UI.
//!
//! It has no login yet, so it only answers this computer.

pub mod api;
mod fleet;
mod guard;
mod live;
mod mp4;
mod store;
mod ui;

use std::path::PathBuf;
use std::sync::Arc;

use axum::{Router, middleware};
use coc_device::Server as Adb;

use crate::fleet::Fleet;
use crate::store::Store;

pub struct App {
    pub(crate) fleet: Fleet,
    pub(crate) store: Store,
}

/// `data` has what the bot needs to know, `own` is where the server saves.
pub fn router(adb: Adb, data: PathBuf, own: PathBuf) -> std::io::Result<Router> {
    let store = Store::open(own)?;
    let fleet = Fleet::new(adb, data, store.watch());
    let app = Arc::new(App { fleet, store });
    let (routes, _) = api::routes().split_for_parts();
    Ok(routes
        .with_state(app)
        .fallback(ui::serve)
        .layer(middleware::from_fn(guard::own_page)))
}
