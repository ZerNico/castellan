//! The bot's server: runs a bot per device and serves the API and the web UI.
//!
//! With a password it can be used from other devices, too. Without one it only
//! answers this computer.

pub mod alerts;
pub mod api;
mod auth;
pub mod first;
mod fleet;
mod guard;
pub mod history;
mod live;
mod mp4;
mod older;
mod play;
mod resume;
mod revive;
mod store;
mod turns;
mod ui;
mod updates;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::{Router, middleware};
use coc_bot::attack::follow::Walk;
use coc_bot::known::facts::AllFacts;
use coc_bot::known::{self, Choices, Folders, Names};
use coc_device::Server as Adb;
use coc_script::Village;
use tokio::sync::broadcast;

use crate::alerts::Alerts;
use crate::auth::Auth;
use crate::fleet::Fleet;
use crate::history::History;
use crate::store::Store;
use crate::updates::Updates;

pub struct App {
    pub(crate) fleet: Arc<Fleet>,
    pub(crate) alerts: Arc<Alerts>,
    pub(crate) store: Arc<Store>,
    pub(crate) history: Arc<History>,
    pub(crate) auth: Auth,
    pub(crate) updates: Arc<Updates>,
    pub(crate) choices: Choices,
    /// What scripts can name, at home and in the Builder Base.
    pub(crate) names: [Names; 2],
    /// Where the game's tables are.
    pub(crate) tables: PathBuf,
    /// What scripts get to know about buildings.
    pub(crate) facts: AllFacts,
    /// How units get around, and how much they matter.
    pub(crate) walks: HashMap<String, Walk>,
    /// Pictures of units, buildings and resources by their names.
    pub(crate) icons: HashMap<String, PathBuf>,
}

pub type Error = Box<dyn std::error::Error + Send + Sync>;

pub struct Config {
    pub adb: Adb,
    pub folders: Folders,
    /// Where the server saves.
    pub own: PathBuf,
    pub password: Option<String>,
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
    let assets = config.folders.assets.clone();
    let updates = Arc::new(Updates::default());
    let app = Arc::new(App {
        updates: updates.clone(),
        auth: Auth::new(store.key()?, config.password),
        choices: known::choices(&assets)?,
        names: [
            known::names(&assets, Village::Home)?,
            known::names(&assets, Village::Builder)?,
        ],
        icons: known::icons(&assets)?,
        tables: assets.join("tables/logic"),
        facts: known::building_facts(&assets)?,
        walks: known::walks(&assets)?,
        fleet: Arc::new(Fleet::new(
            config.adb,
            config.folders,
            store.clone(),
            history.clone(),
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
    tokio::spawn(async move { updates.follow().await });
    app.fleet.resume();
    let (routes, _) = api::routes().split_for_parts();
    Ok(routes
        .with_state(app.clone())
        .fallback(ui::serve)
        .layer(middleware::from_fn_with_state(app, guard::check)))
}
