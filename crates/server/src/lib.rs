//! The bot's server: runs a bot per device and serves the API and the web UI.
//!
//! With a password it can be used from other devices, too. Without one it only
//! answers this computer.

pub mod alerts;
pub mod api;
mod auth;
mod content;
mod discord;
pub mod first;
mod fleet;
mod guard;
pub mod history;
mod live;
mod log;
mod mp4;
mod older;
mod play;
mod problems;
mod remote;
mod resume;
mod revive;
mod store;
mod telegram;
mod turns;
mod ui;
pub mod updates;
mod works;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::{Router, middleware};
use coc_bot::known::Folders;
use coc_device::Server as Adb;
use tokio::sync::broadcast;

use crate::alerts::Alerts;
use crate::auth::Auth;
use crate::content::Library;
use crate::fleet::Fleet;
use crate::history::History;
use crate::problems::Problems;
use crate::store::Store;
use crate::updates::{Fetch, Updates};

/// Where the log and pictures of problems are, next to what else is saved.
const PROBLEMS: &str = "problems";

pub struct App {
    pub(crate) fleet: Arc<Fleet>,
    pub(crate) alerts: Arc<Alerts>,
    pub(crate) store: Arc<Store>,
    pub(crate) history: Arc<History>,
    pub(crate) auth: Auth,
    pub(crate) updates: Arc<Updates>,
    pub(crate) problems: Arc<Problems>,
    /// What's in the game.
    pub(crate) library: Arc<Library>,
}

pub type Error = Box<dyn std::error::Error + Send + Sync>;

pub struct Config {
    pub adb: Adb,
    pub folders: Folders,
    /// Where the server saves.
    pub own: PathBuf,
    pub password: Option<String>,
    /// Gets a newer version, if whoever runs the server can install it.
    pub fetch: Option<Fetch>,
}

/// Where everything is. What's downloaded can be shared, the user's own things are apart.
pub fn folders(data: &Path, own: &Path) -> Folders {
    Folders {
        touch: own.join("touch.json"),
        ..Folders::within(data)
    }
}

/// Has to be called inside of the runtime, because alerts follow the bots.
pub fn router(config: Config) -> Result<Router, Error> {
    let events = broadcast::Sender::new(256);
    let store = Arc::new(Store::open(config.own.clone(), events.clone())?);
    let history = Arc::new(History::open(&config.own.join("attacks.jsonl"))?);
    let alerts = Arc::new(Alerts::open(config.own.join("alerts.json"))?);
    let library = Arc::new(Library::open(config.folders.clone(), events.clone())?);
    let updates = Arc::new(Updates::new(config.fetch));
    let folder = config.own.join(PROBLEMS);
    let problems = Arc::new(Problems::new(folder, config.folders.clone()));
    let app = Arc::new(App {
        updates: updates.clone(),
        problems,
        auth: Auth::new(store.key()?, config.password),
        library: library.clone(),
        fleet: Arc::new(Fleet::new(
            config.adb,
            config.folders,
            store.clone(),
            history.clone(),
            library,
            events,
            &config.own,
        )?),
        alerts,
        store,
        history,
    });
    tokio::spawn(alerts::watch(
        app.alerts.clone(),
        app.fleet.clone(),
        app.history.clone(),
        app.store.clone(),
    ));
    let context = Arc::new(remote::Context {
        fleet: app.fleet.clone(),
        store: app.store.clone(),
    });
    tokio::spawn(remote::listen(app.alerts.clone(), context));
    tokio::spawn(async move { updates.follow().await });
    app.fleet.resume();
    let (routes, _) = api::routes().split_for_parts();
    Ok(routes
        .with_state(app.clone())
        .fallback(ui::serve)
        .layer(middleware::from_fn_with_state(app, guard::check)))
}
