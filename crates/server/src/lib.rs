//! The bot's server: runs a bot per device and serves the API and the web UI.
//!
//! With a password it can be used from other devices, too. Without one it only
//! answers this computer.

pub mod api;
mod auth;
mod fleet;
mod guard;
pub mod history;
mod live;
mod mp4;
mod store;
mod ui;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::{Router, middleware};
use coc_bot::known::{self, Choices};
use coc_device::Server as Adb;

use crate::auth::Auth;
use crate::fleet::Fleet;
use crate::history::History;
use crate::store::Store;

pub struct App {
    pub(crate) fleet: Fleet,
    pub(crate) store: Arc<Store>,
    pub(crate) history: Arc<History>,
    pub(crate) auth: Auth,
    pub(crate) choices: Choices,
    /// Units' icons by their names in the game's tables.
    pub(crate) icons: HashMap<String, PathBuf>,
}

type Error = Box<dyn std::error::Error + Send + Sync>;

pub struct Config {
    pub adb: Adb,
    /// What the bot needs to know.
    pub data: PathBuf,
    /// Where the server saves.
    pub own: PathBuf,
    pub password: Option<String>,
}

pub fn router(config: Config) -> Result<Router, Error> {
    let store = Arc::new(Store::open(config.own.clone())?);
    let history = Arc::new(History::open(&config.own.join("attacks.jsonl"))?);
    let assets = config.data.join("assets");
    let app = Arc::new(App {
        auth: Auth::new(store.key()?, config.password),
        choices: known::choices(&assets)?,
        icons: known::icons(&assets)?,
        fleet: Fleet::new(config.adb, config.data, store.clone(), history.clone()),
        store,
        history,
    });
    let (routes, _) = api::routes().split_for_parts();
    Ok(routes
        .with_state(app.clone())
        .fallback(ui::serve)
        .layer(middleware::from_fn_with_state(app, guard::check)))
}
