//! The API. The web UI's client is generated from what's described here.

use coc_script::{Template, Village};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Json;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, State as Shared, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::sse::{Event as Message, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use coc_battle::GameData;
use coc_bot::check::Checked;
use coc_bot::config::{BuilderArmy, Config};
use coc_bot::known::Choices;
use coc_bot::report::{Doing, Spot};
use coc_bot::screen::home::{GAME, SIGNER};
use coc_bot::trial;
use coc_bot::trial::builder::{BuilderTrial, BuilderTrialBase};
use coc_device::{Device as Android, Emulator};
use coc_vision::screens::accounts;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};
use tracing::warn;
use utoipa::{OpenApi, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::alerts::{self, Change, Shown, Target, When};
use crate::history::{Attack, Day, Loot};
use crate::log::Level;
use crate::older;
use crate::problems::{Chosen, Packed, Report};
use crate::store::{self, Backup, Named, Options, Refused, Script, Settings, Setup, Use};
use crate::updates::Version;
use crate::works::Works;
use crate::{App, live, revive};

/// How long an emulator may take until adb reaches it, and how often to try.
const BOOTS: Duration = Duration::from_secs(150);
const ASKS: Duration = Duration::from_secs(3);

#[derive(OpenApi)]
#[openapi(
    info(title = "Castellan"),
    components(schemas(Event, live::Picture, live::Touch))
)]
struct Description;

pub(crate) fn routes() -> OpenApiRouter<Arc<App>> {
    OpenApiRouter::with_openapi(Description::openapi())
        .routes(routes!(devices))
        .routes(routes!(start))
        .routes(routes!(stop))
        .routes(routes!(pause))
        .routes(routes!(log))
        .routes(routes!(attacks))
        .routes(routes!(days))
        .routes(routes!(works))
        .routes(routes!(alerts, save_when))
        .routes(routes!(add_target))
        .routes(routes!(change_target, remove_target))
        .routes(routes!(find_accounts))
        .routes(routes!(add_script))
        .routes(routes!(save_script, remove_script))
        .routes(routes!(check_script))
        .routes(routes!(script_types))
        .routes(routes!(find_devices))
        .routes(routes!(connect))
        .routes(routes!(check))
        .merge(game_routes())
        .merge(backup_routes())
        .routes(routes!(add_device, save_device, forget_device))
        .routes(routes!(save_account, remove_account))
        .routes(routes!(use_config))
        .routes(routes!(take_over))
        .routes(routes!(play_now))
        .routes(routes!(settings))
        .routes(routes!(save_config, replace_config, remove_config))
        .routes(routes!(list_emulators))
        .routes(routes!(start_emulator))
        .routes(routes!(stop_emulator))
        .routes(routes!(set_up_emulator))
        .routes(routes!(trials, try_script))
        .routes(routes!(builder_trials, try_builder_script))
        .routes(routes!(choices))
        .routes(routes!(session, login))
        .routes(routes!(version))
        .routes(routes!(report, pack_report))
        .route("/api/events", axum::routing::get(events))
        .route("/api/devices/{serial}/live", axum::routing::get(watch))
        .route("/api/accounts/{id}/picture", axum::routing::get(picture))
        .route("/api/devices/{serial}/picture", axum::routing::get(screen))
        .route("/api/report/{name}", axum::routing::get(report_picture))
        .route("/api/icons/{name}", axum::routing::get(icon))
}

/// The game's file is about a gigabyte.
fn game_routes() -> OpenApiRouter<Arc<App>> {
    OpenApiRouter::new()
        .routes(routes!(game, install_game))
        .routes(routes!(open_store))
        .layer(DefaultBodyLimit::disable())
}

/// With many accounts it's larger than anything else.
fn backup_routes() -> OpenApiRouter<Arc<App>> {
    OpenApiRouter::new()
        .routes(routes!(backup, restore))
        .layer(DefaultBodyLimit::max(64 << 20))
}

/// The API's description as OpenAPI JSON.
pub fn description() -> String {
    let (_, description) = routes().split_for_parts();
    let mut json = serde_json::to_value(description).expect("it's plain data");
    // A config file may leave things out, but the server always sends all of it.
    let schemas = json["components"]["schemas"].as_object_mut();
    for schema in schemas.into_iter().flat_map(|s| s.values_mut()) {
        // One that contains another has its own in the last part.
        let schema = match schema.get("allOf") {
            Some(_) => schema["allOf"]
                .as_array_mut()
                .and_then(|all| all.last_mut()),
            None => Some(schema),
        };
        let Some(schema) = schema else { continue };
        if let Some(properties) = schema["properties"].as_object() {
            schema["required"] = properties.keys().cloned().collect();
        }
    }
    serde_json::to_string_pretty(&json).expect("it's plain data")
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Device {
    /// adb's name for it.
    pub serial: String,
    /// What it is, if adb knows.
    #[schema(required)]
    pub model: Option<String>,
    /// Whether it's connected and allows debugging. Otherwise what adb says.
    pub ready: bool,
    pub status: String,
    pub bot: Bot,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, ToSchema)]
pub struct Bot {
    pub state: State,
    /// Whether the user wants it to pause. It does once it can, like after an attack.
    pub pausing: bool,
    /// Whose village it plays, if there are accounts.
    #[schema(required)]
    pub account: Option<String>,
    #[schema(required)]
    pub doing: Option<Doing>,
    /// What went wrong last, if it hasn't played since.
    #[schema(required)]
    pub problem: Option<String>,
    /// Which of the account's two villages is open.
    pub village: coc_bot::report::Village,
    /// What that village had when it was last looked at.
    #[schema(required)]
    pub stored: Option<Loot>,
    /// When a rest is over, in milliseconds since 1970.
    #[schema(required)]
    pub until: Option<u64>,
    /// The account that plays as soon as this round is over, because the user wants it.
    #[schema(required)]
    pub next: Option<String>,
    /// The accounts that don't play for now, by their ids, and why.
    pub waits: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Stopped,
    Starting,
    /// Looks up the accounts.
    Looking,
    Playing,
    /// Tries again soon.
    Waiting,
    /// Takes a break or it's outside the playing times, and the game is closed.
    Resting,
    /// The user paused it. The game stays open for them.
    Paused,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Line {
    /// Milliseconds since 1970.
    pub at: u64,
    pub level: Level,
    pub text: String,
}

/// What `/api/events` sends.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Bot {
        serial: String,
        bot: Bot,
    },
    Log {
        serial: String,
        line: Line,
    },
    Attack {
        attack: Attack,
    },
    /// Where units are while a script plays. None once it's done.
    Units {
        serial: String,
        units: Vec<Spot>,
    },
    /// What's upgraded somewhere was looked up.
    Works,
    /// A limit is reached, and what the bot does.
    Limit {
        serial: String,
        text: String,
    },
    /// Something the user should look at, while the bot goes on.
    Trouble {
        serial: String,
        text: String,
    },
    /// Someone changed the settings.
    Settings,
    /// Some were missed, so everything has to be loaded again.
    Reload,
}

/// Every error's body.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Problem {
    pub message: String,
}

pub(crate) struct Failure(StatusCode, String);

impl From<Refused> for Failure {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Wrong(why) => Self(StatusCode::UNPROCESSABLE_ENTITY, why),
            Refused::Lost(e) => Self(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(Problem { message: self.1 })).into_response()
    }
}

/// All devices: those adb knows, those that were started, and those the user added.
#[utoipa::path(get, path = "/api/devices", responses(
    (status = 200, body = Vec<Device>), (status = 502, body = Problem)))]
async fn devices(Shared(app): Shared<Arc<App>>) -> Result<Json<Vec<Device>>, Failure> {
    let listed = app.fleet.adb().devices().await;
    let listed = listed.map_err(|e| Failure(StatusCode::BAD_GATEWAY, format!("adb: {e}")))?;
    let mut bots = app.fleet.bots();
    for serial in app.store.settings().devices.into_keys() {
        bots.entry(serial).or_default();
    }
    let known = listed.into_iter().map(|device| Device {
        bot: bots.remove(&device.serial).unwrap_or_default(),
        ready: device.state == "device",
        status: device.state,
        serial: device.serial,
        model: device.model,
    });
    let mut out: Vec<Device> = known.collect();
    out.extend(bots.into_iter().map(|(serial, bot)| Device {
        serial,
        model: None,
        ready: false,
        status: "gone".into(),
        bot,
    }));
    Ok(Json(out))
}

/// Starts the bot on a device, or lets it go on if it's paused.
#[utoipa::path(post, path = "/api/devices/{serial}/start",
    params(("serial" = String, Path)),
    responses((status = 204), (status = 422, body = Problem)))]
async fn start(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<StatusCode, Failure> {
    // It may be off. Then the bot starts its emulator, or waits for it.
    if !app.store.settings().devices.contains_key(&serial) {
        return Err(Refused::Wrong("Add this device first".into()).into());
    }
    // Whoever starts it means the village that's open now.
    let accounts = app.store.settings().setup(&serial).accounts;
    for account in accounts.iter().filter(|account| account.open) {
        app.store.forget_name(&account.id).map_err(Refused::from)?;
    }
    if !app.fleet.start(&serial) {
        return Err(busy());
    }
    Ok(StatusCode::NO_CONTENT)
}

fn busy() -> Failure {
    let why = "The device is busy, try again in a moment";
    Failure(StatusCode::CONFLICT, why.into())
}

async fn known(app: &App, serial: &str) -> Result<(), Failure> {
    let listed = app.fleet.adb().devices().await.unwrap_or_default();
    // One the user added can be off. Then the bot starts its emulator, or waits for it.
    let added = app.store.settings().devices.contains_key(serial);
    if added || listed.iter().any(|d| d.serial == serial) {
        Ok(())
    } else {
        Err(Failure(StatusCode::NOT_FOUND, "No such device".into()))
    }
}

/// Stops the bot. The game stays open as it is.
#[utoipa::path(post, path = "/api/devices/{serial}/stop",
    params(("serial" = String, Path)), responses((status = 204)))]
async fn stop(Shared(app): Shared<Arc<App>>, Path(serial): Path<String>) -> StatusCode {
    app.fleet.stop(&serial);
    StatusCode::NO_CONTENT
}

/// Pauses the bot once it can, like after an attack. It goes on when it's started.
#[utoipa::path(post, path = "/api/devices/{serial}/pause",
    params(("serial" = String, Path)), responses((status = 204)))]
async fn pause(Shared(app): Shared<Arc<App>>, Path(serial): Path<String>) -> StatusCode {
    app.fleet.pause(&serial);
    StatusCode::NO_CONTENT
}

/// A device's last lines of log, the newest last.
#[utoipa::path(get, path = "/api/devices/{serial}/log",
    params(("serial" = String, Path)), responses((status = 200, body = Vec<Line>)))]
async fn log(Shared(app): Shared<Arc<App>>, Path(serial): Path<String>) -> Json<Vec<Line>> {
    Json(app.fleet.log(&serial))
}

/// What every village did on each of the last 30 days, the oldest first.
#[utoipa::path(get, path = "/api/attacks/days", responses((status = 200, body = Vec<Day>)))]
async fn days(Shared(app): Shared<Arc<App>>) -> Json<Vec<Day>> {
    Json(app.history.days())
}

/// What's upgraded in each home village, by the accounts' ids.
#[utoipa::path(get, path = "/api/upgrades", responses(
    (status = 200, body = BTreeMap<String, Vec<Works>>)))]
async fn works(Shared(app): Shared<Arc<App>>) -> Json<BTreeMap<String, Vec<Works>>> {
    Json(app.fleet.works())
}

/// The last attacks of all devices, the newest first.
#[utoipa::path(get, path = "/api/attacks", responses((status = 200, body = Vec<Attack>)))]
async fn attacks(Shared(app): Shared<Arc<App>>) -> Json<Vec<Attack>> {
    Json(app.history.recent())
}

/// Where alerts go, without the address or token, and when.
#[utoipa::path(get, path = "/api/alerts", responses((status = 200, body = Shown)))]
async fn alerts(Shared(app): Shared<Arc<App>>) -> Json<Shown> {
    Json(app.alerts.shown())
}

#[utoipa::path(put, path = "/api/alerts", request_body = When, responses(
    (status = 200, body = Shown), (status = 422, body = Problem)))]
async fn save_when(
    Shared(app): Shared<Arc<App>>,
    Json(when): Json<When>,
) -> Result<Json<Shown>, Failure> {
    if when.summary.is_some_and(|minute| minute >= 1440) {
        return Err(Refused::Wrong("A day has 24 hours".into()).into());
    }
    app.alerts.set_when(when).map_err(Refused::from)?;
    Ok(Json(app.alerts.shown()))
}

/// Sends a test, and saves the target if that worked.
#[utoipa::path(post, path = "/api/alerts/targets", request_body = Target, responses(
    (status = 200, body = Shown), (status = 422, body = Problem)))]
async fn add_target(
    Shared(app): Shared<Arc<App>>,
    Json(target): Json<Target>,
) -> Result<Json<Shown>, Failure> {
    let test = "Alerts from your bot will arrive here".into();
    let sent = alerts::send(target.clone(), test).await;
    sent.map_err(Refused::Wrong)?;
    app.alerts
        .connect(target, store::id())
        .map_err(Refused::from)?;
    Ok(Json(app.alerts.shown()))
}

#[utoipa::path(put, path = "/api/alerts/targets/{id}", request_body = Change,
    params(("id" = String, Path)), responses((status = 200, body = Shown),
    (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn change_target(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
    Json(change): Json<Change>,
) -> Result<Json<Shown>, Failure> {
    if !(1..=40).contains(&change.name.chars().count()) {
        return Err(Refused::Wrong("A name has 1 to 40 letters".into()).into());
    }
    let found = app.alerts.set(&id, change).map_err(Refused::from)?;
    if !found {
        return Err(Failure(StatusCode::NOT_FOUND, "It's gone already".into()));
    }
    Ok(Json(app.alerts.shown()))
}

#[utoipa::path(delete, path = "/api/alerts/targets/{id}", params(("id" = String, Path)),
    responses((status = 200, body = Shown)))]
async fn remove_target(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<Json<Shown>, Failure> {
    app.alerts.disconnect(&id).map_err(Refused::from)?;
    Ok(Json(app.alerts.shown()))
}

/// Connects the emulators that run on this computer. How many are new.
#[utoipa::path(post, path = "/api/devices/find", responses(
    (status = 200, body = usize), (status = 502, body = Problem)))]
async fn find_devices(Shared(app): Shared<Arc<App>>) -> Result<Json<usize>, Failure> {
    let found = app.fleet.adb().find_emulators().await;
    let found = found.map_err(|e| Failure(StatusCode::BAD_GATEWAY, e.to_string()))?;
    Ok(Json(found))
}

#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
pub struct Address {
    /// Like `127.0.0.1:5555`.
    pub address: String,
}

/// Connects a device in the network, or an emulator.
#[utoipa::path(post, path = "/api/devices/connect", request_body = Address,
    responses((status = 204), (status = 502, body = Problem)))]
async fn connect(
    Shared(app): Shared<Arc<App>>,
    Json(Address { address }): Json<Address>,
) -> Result<StatusCode, Failure> {
    let done = app.fleet.adb().connect(address.trim()).await;
    done.map_err(|e| Failure(StatusCode::BAD_GATEWAY, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

/// An emulator on the server's computer.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct EmulatorInfo {
    pub id: String,
    pub brand: String,
    /// What the user called it.
    pub title: String,
    pub running: bool,
    pub can_stop: bool,
    /// Whether its adb and screen size can be set while it's off.
    pub can_set_up: bool,
    /// Whether its window can be hidden.
    pub can_hide: bool,
    /// The serial of the device it is, if adb knows it or a bot plays it.
    #[schema(required)]
    pub device: Option<String>,
}

/// The emulators the server can start.
#[utoipa::path(get, path = "/api/emulators", responses(
    (status = 200, body = Vec<EmulatorInfo>), (status = 502, body = Problem)))]
async fn list_emulators(Shared(app): Shared<Arc<App>>) -> Result<Json<Vec<EmulatorInfo>>, Failure> {
    let all = app.fleet.emulators().await.map_err(failed)?;
    let listed = app.fleet.adb().devices().await.unwrap_or_default();
    let mut serials: Vec<String> = listed.into_iter().map(|device| device.serial).collect();
    serials.extend(app.fleet.bots().into_keys());
    serials.extend(app.store.settings().devices.into_keys());
    let device = |emulator: &Emulator| {
        let mut own = serials.iter();
        let serial = own.find(|serial| emulator.is(serial))?;
        let behind = revive::behind(serial, all.clone())?;
        (behind.id == emulator.id).then(|| serial.clone())
    };
    let info = |emulator: &Emulator| EmulatorInfo {
        id: emulator.id.clone(),
        brand: emulator.brand.clone(),
        title: emulator.title.clone(),
        running: emulator.running,
        can_stop: emulator.can_stop,
        can_set_up: emulator.can_set_up(),
        can_hide: emulator.can_hide(),
        device: device(emulator),
    };
    Ok(Json(all.iter().map(info).collect()))
}

fn failed(e: coc_device::Error) -> Failure {
    Failure(StatusCode::BAD_GATEWAY, e.to_string())
}

async fn emulator(app: &App, id: &str) -> Result<Emulator, Failure> {
    let all = app.fleet.emulators().await.map_err(failed)?;
    let found = all.into_iter().find(|emulator| emulator.id == id);
    found.ok_or(Failure(StatusCode::NOT_FOUND, "No such emulator".into()))
}

/// Starts an emulator and connects it, which can take minutes.
#[utoipa::path(post, path = "/api/emulators/{id}/start", params(("id" = String, Path)),
    responses((status = 204), (status = 404, body = Problem), (status = 502, body = Problem)))]
async fn start_emulator(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<StatusCode, Failure> {
    let emulator = emulator(&app, &id).await?;
    let address = emulator.start().await.map_err(failed)?;
    let start = Instant::now();
    loop {
        match app.fleet.adb().reconnect(&address).await {
            Ok(()) => return Ok(StatusCode::NO_CONTENT),
            Err(_) if start.elapsed() < BOOTS => tokio::time::sleep(ASKS).await,
            Err(_) => {
                let why = "It started, but doesn't answer";
                return Err(Failure(StatusCode::BAD_GATEWAY, why.into()));
            }
        }
    }
}

#[utoipa::path(post, path = "/api/emulators/{id}/stop", params(("id" = String, Path)),
    responses((status = 204), (status = 404, body = Problem), (status = 502, body = Problem)))]
async fn stop_emulator(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<StatusCode, Failure> {
    let emulator = emulator(&app, &id).await?;
    emulator.stop().await.map_err(failed)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Switches adb on and sets the screen size of an emulator that's off.
#[utoipa::path(post, path = "/api/emulators/{id}/set-up", params(("id" = String, Path)),
    responses((status = 204), (status = 404, body = Problem), (status = 502, body = Problem)))]
async fn set_up_emulator(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<StatusCode, Failure> {
    let emulator = emulator(&app, &id).await?;
    emulator.set_up().await.map_err(failed)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Looks whether a device can be played, step by step, up to the first one that
/// isn't fine. Opens the game, so it can take a minute.
#[utoipa::path(post, path = "/api/devices/{serial}/check",
    params(("serial" = String, Path)), responses((status = 200, body = Vec<Checked>),
    (status = 404, body = Problem), (status = 409, body = Problem)))]
async fn check(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<Json<Vec<Checked>>, Failure> {
    // On a thread of its own, because it calculates a lot in between.
    let runtime = tokio::runtime::Handle::current();
    known(&app, &serial).await?;
    let look = move || runtime.block_on(app.fleet.check(&serial));
    let checked = tokio::task::spawn_blocking(look).await;
    let checked = checked.map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let checked = checked.ok_or(Failure(StatusCode::CONFLICT, "Stop the bot first".into()))?;
    Ok(Json(checked))
}

/// Whether a device has the game.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Game {
    /// `None` if it isn't installed.
    #[schema(required)]
    pub version: Option<String>,
    /// Whether there's a Play Store to get it from.
    pub store: bool,
}

async fn android(app: &App, serial: &str) -> Result<Android, Failure> {
    known(app, serial).await?;
    let device = Android::open(app.fleet.adb().clone(), serial).await;
    device.map_err(failed)
}

#[utoipa::path(get, path = "/api/devices/{serial}/game",
    params(("serial" = String, Path)), responses((status = 200, body = Game),
    (status = 404, body = Problem), (status = 502, body = Problem)))]
async fn game(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<Json<Game>, Failure> {
    let device = android(&app, &serial).await?;
    Ok(Json(Game {
        version: device.version(GAME).await.map_err(failed)?,
        store: device.has_store().await.map_err(failed)?,
    }))
}

/// Installs or updates the game from an APK, XAPK or APKM, if it's signed by Supercell. Takes
/// some minutes.
#[utoipa::path(put, path = "/api/devices/{serial}/game",
    params(("serial" = String, Path)),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = 204), (status = 404, body = Problem), (status = 502, body = Problem)))]
async fn install_game(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
    body: Body,
) -> Result<StatusCode, Failure> {
    let device = android(&app, &serial).await?;
    let folder = app.store.scratch().map_err(|e| failed(e.into()))?;
    let file = folder.path().join("game");
    let saved = async {
        let mut to = tokio::fs::File::create(&file).await?;
        let mut data = body.into_data_stream();
        while let Some(part) = data.next().await {
            let part = part.map_err(std::io::Error::other)?;
            to.write_all(&part).await?;
        }
        to.flush().await
    };
    saved.await.map_err(|e| failed(e.into()))?;
    let done = device.install(&file, folder.path(), SIGNER).await;
    done.map_err(failed)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Shows the game's page in the device's Play Store.
#[utoipa::path(post, path = "/api/devices/{serial}/game/store",
    params(("serial" = String, Path)), responses((status = 204),
    (status = 404, body = Problem), (status = 502, body = Problem)))]
async fn open_store(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<StatusCode, Failure> {
    let device = android(&app, &serial).await?;
    device.wake().await.map_err(failed)?;
    device.open_store(GAME).await.map_err(failed)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Looks up the accounts that are signed in on a device, and adds new ones to its
/// setup, switched off. Takes some seconds.
#[utoipa::path(post, path = "/api/devices/{serial}/accounts/find",
    params(("serial" = String, Path)), responses((status = 200, body = Setup),
    (status = 409, body = Problem), (status = 502, body = Problem)))]
async fn find_accounts(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<Json<Setup>, Failure> {
    // On a thread of its own, because it calculates a lot in between.
    let runtime = tokio::runtime::Handle::current();
    let (own, device) = (app.clone(), serial.clone());
    let look = move || runtime.block_on(own.fleet.find_accounts(&device));
    let found = tokio::task::spawn_blocking(look).await;
    let found = found.map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    match found {
        Ok(true) => Ok(Json(app.store.settings().setup(&serial))),
        Ok(false) => Err(Failure(StatusCode::CONFLICT, "Stop the bot first".into())),
        Err(e) => Err(Failure(StatusCode::BAD_GATEWAY, e.to_string())),
    }
}

/// Adds a device, with the village that's open there as its account.
#[utoipa::path(post, path = "/api/devices/{serial}/setup",
    params(("serial" = String, Path)), responses(
    (status = 200, body = Settings), (status = 422, body = Problem)))]
async fn add_device(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<Json<Settings>, Failure> {
    app.store.change(|settings| {
        settings.add_open(&serial);
        Ok(())
    })?;
    Ok(Json(app.store.settings()))
}

/// What a device is called, and what counts for all of its accounts.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, ToSchema)]
pub struct DeviceChange {
    #[schema(required)]
    pub name: Option<String>,
    pub options: Options,
}

#[utoipa::path(put, path = "/api/devices/{serial}/setup",
    params(("serial" = String, Path)), request_body = DeviceChange, responses(
    (status = 200, body = Settings), (status = 422, body = Problem)))]
async fn save_device(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
    Json(DeviceChange { name, options }): Json<DeviceChange>,
) -> Result<Json<Settings>, Failure> {
    let hide = options.hide_emulator;
    let before = app.store.settings().setup(&serial).options.hide_emulator;
    app.store.change(|settings| {
        let setup = settings.devices.entry(serial.clone()).or_default();
        (setup.name, setup.options) = (name, options);
        Ok(())
    })?;
    // Right away, and not only once the bot starts.
    if hide != before
        && let Err(e) = app.fleet.hide(&serial, hide).await
    {
        warn!(serial, "{e}");
    }
    Ok(Json(app.store.settings()))
}

/// Forgets a device with its accounts, and stops its bot.
#[utoipa::path(delete, path = "/api/devices/{serial}/setup",
    params(("serial" = String, Path)), responses(
    (status = 200, body = Settings), (status = 422, body = Problem)))]
async fn forget_device(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<Json<Settings>, Failure> {
    app.fleet.stop(&serial);
    app.store.change(|settings| {
        settings.devices.remove(&serial);
        settings.tidy();
        Ok(())
    })?;
    Ok(Json(app.store.settings()))
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, ToSchema)]
pub struct AccountChange {
    #[schema(required)]
    pub name: Option<String>,
    pub on: bool,
    /// How long it plays, if not as long as the device says.
    #[schema(required)]
    pub minutes: Option<u32>,
}

fn found(there: bool) -> Result<(), Failure> {
    let missing = || Failure(StatusCode::NOT_FOUND, "That isn't there any more".into());
    there.then_some(()).ok_or_else(missing)
}

#[utoipa::path(put, path = "/api/accounts/{id}", params(("id" = String, Path)),
    request_body = AccountChange, responses((status = 200, body = Settings),
    (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn save_account(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
    Json(AccountChange { name, on, minutes }): Json<AccountChange>,
) -> Result<Json<Settings>, Failure> {
    let there = app.store.change(|settings| {
        let account = settings.account_mut(&id);
        let there = account.is_some();
        if let Some(account) = account {
            (account.name, account.on, account.minutes) = (name, on, minutes);
        }
        Ok(there)
    })?;
    found(there)?;
    Ok(Json(app.store.settings()))
}

/// Forgets an account. A bot that plays it goes on with another one, or stops.
#[utoipa::path(delete, path = "/api/accounts/{id}", params(("id" = String, Path)),
    responses((status = 200, body = Settings), (status = 422, body = Problem)))]
async fn remove_account(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<Json<Settings>, Failure> {
    app.store.change(|settings| {
        for setup in settings.devices.values_mut() {
            setup.accounts.retain(|account| account.id != id);
        }
        settings.tidy();
        Ok(())
    })?;
    Ok(Json(app.store.settings()))
}

/// Chooses the config of an account: one of its own, or one that several share.
#[utoipa::path(put, path = "/api/accounts/{id}/config", params(("id" = String, Path)),
    request_body = Use, responses((status = 200, body = Settings),
    (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn use_config(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
    Json(which): Json<Use>,
) -> Result<Json<Settings>, Failure> {
    let there = app
        .store
        .change(|settings| Ok(settings.use_config(&id, which)))?;
    found(there)?;
    Ok(Json(app.store.settings()))
}

/// Plays an account next, once its device's bot is done with what it does. Starts the bot if it
/// doesn't play.
#[utoipa::path(post, path = "/api/accounts/{id}/play", params(("id" = String, Path)),
    responses((status = 204), (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn play_now(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<StatusCode, Failure> {
    let settings = app.store.settings();
    let one = settings.devices.iter().find_map(|(serial, setup)| {
        let account = setup.accounts.iter().find(|account| account.id == id)?;
        Some((serial, account.on))
    });
    found(one.is_some())?;
    if let Some((serial, on)) = one {
        if !on {
            return Err(Refused::Wrong("Switch this account on first".into()).into());
        }
        if !app.fleet.play_next(serial, id) {
            return Err(busy());
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, ToSchema)]
pub struct Origin {
    /// The id of the account on the other device.
    pub from: String,
}

/// Says that an account is the one from another device. It gets everything that one has, and that
/// one is gone.
#[utoipa::path(post, path = "/api/accounts/{id}/move", params(("id" = String, Path)),
    request_body = Origin, responses((status = 200, body = Settings),
    (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn take_over(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
    Json(Origin { from }): Json<Origin>,
) -> Result<Json<Settings>, Failure> {
    let bots = app.fleet.bots();
    if bots.values().any(|bot| bot.account.as_ref() == Some(&from)) {
        let why = "This account is playing, stop its bot first";
        return Err(Failure(StatusCode::CONFLICT, why.into()));
    }
    found(app.store.take_over(&id, &from)?)?;
    Ok(Json(app.store.settings()))
}

/// Which version this is, and whether there's a newer one.
#[utoipa::path(get, path = "/api/version", responses((status = 200, body = Version)))]
async fn version(Shared(app): Shared<Arc<App>>) -> Json<Version> {
    Json(app.updates.version())
}

/// What a report of a problem would have in it.
#[utoipa::path(get, path = "/api/report", responses(
    (status = 200, body = Report), (status = 500, body = Problem)))]
async fn report(Shared(app): Shared<Arc<App>>) -> Result<Json<Report>, Failure> {
    let report = app.problems.report(&app.store.settings());
    Ok(Json(report.map_err(|e| broken(&e))?))
}

/// The report as a zip file, with the pictures the user chose.
#[utoipa::path(post, path = "/api/report", request_body = Chosen, responses(
    (status = 200, body = Packed, content_type = "application/zip"),
    (status = 500, body = Problem)))]
async fn pack_report(
    Shared(app): Shared<Arc<App>>,
    Json(Chosen { pictures }): Json<Chosen>,
) -> Result<Response, Failure> {
    let (problems, settings) = (app.problems.clone(), app.store.settings());
    let pack = move || problems.pack(&settings, &pictures);
    let data = tokio::task::spawn_blocking(pack).await;
    let data = data.map_err(|e| broken(&e))?.map_err(|e| broken(&e))?;
    Ok(([(header::CONTENT_TYPE, "application/zip")], data).into_response())
}

/// One of its pictures, without names.
async fn report_picture(
    Shared(app): Shared<Arc<App>>,
    Path(name): Path<String>,
) -> Result<Response, Failure> {
    let problems = app.problems.clone();
    let data = tokio::task::spawn_blocking(move || problems.picture(&name)).await;
    let data = data.map_err(|e| broken(&e))?.map_err(|e| broken(&e))?;
    Ok(match data {
        Some(data) => {
            let kind = (header::CONTENT_TYPE, "image/png");
            let keep = (header::CACHE_CONTROL, "private, max-age=300");
            ([kind, keep], data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    })
}

fn broken(e: &dyn std::fmt::Display) -> Failure {
    Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// All settings and accounts in one file, to keep or for another computer.
#[utoipa::path(get, path = "/api/backup", responses((status = 200, body = Backup)))]
async fn backup(Shared(app): Shared<Arc<App>>) -> Json<Backup> {
    Json(app.store.backup())
}

/// Replaces all settings and accounts, and stops all bots.
#[utoipa::path(put, path = "/api/backup", request_body = Backup, responses(
    (status = 200, body = Settings), (status = 422, body = Problem)))]
async fn restore(
    Shared(app): Shared<Arc<App>>,
    Json(backup): Json<Backup>,
) -> Result<Json<Settings>, Failure> {
    app.store.restore(backup)?;
    for serial in app.fleet.bots().into_keys() {
        app.fleet.stop(&serial);
    }
    Ok(Json(app.store.settings()))
}

/// All configs and how devices use them.
#[utoipa::path(get, path = "/api/settings", responses((status = 200, body = Settings)))]
async fn settings(Shared(app): Shared<Arc<App>>) -> Json<Settings> {
    Json(app.store.settings())
}

/// What a config is replaced with, like a copy or one from a file. `None` is the defaults.
#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
pub struct Replacement {
    #[schema(required)]
    #[serde(deserialize_with = "older::config")]
    pub config: Option<Config>,
}

#[utoipa::path(put, path = "/api/configs/{id}", params(("id" = String, Path)),
    request_body = Replacement, responses((status = 200, body = Settings),
    (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn replace_config(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
    Json(Replacement { config }): Json<Replacement>,
) -> Result<Json<Settings>, Failure> {
    let change = |named: &mut Named| {
        named.config = config.unwrap_or_default();
        Ok(())
    };
    change_config(&app, &id, change)
}

/// Parts of a config, so what someone else changed meanwhile stays. Bots follow it at
/// once, or once an attack is over.
#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfigChange {
    /// Only for one that's shared.
    pub name: Option<String>,
    /// The parts as they are in `Config`.
    #[schema(value_type = Object)]
    #[serde(default)]
    pub config: serde_json::Map<String, serde_json::Value>,
}

#[utoipa::path(patch, path = "/api/configs/{id}", params(("id" = String, Path)),
    request_body = ConfigChange, responses((status = 200, body = Settings),
    (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn save_config(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
    Json(ConfigChange { name, config }): Json<ConfigChange>,
) -> Result<Json<Settings>, Failure> {
    let change = |named: &mut Named| {
        if named.name.is_some() && name.is_some() {
            named.name = name;
        }
        let wrong = |e: serde_json::Error| Refused::Wrong(e.to_string());
        let mut all = serde_json::to_value(&named.config).map_err(wrong)?;
        if let Some(all) = all.as_object_mut() {
            all.extend(config);
        }
        named.config = serde_json::from_value(all).map_err(wrong)?;
        Ok(())
    };
    change_config(&app, &id, change)
}

fn change_config(
    app: &App,
    id: &str,
    change: impl FnOnce(&mut Named) -> Result<(), Refused>,
) -> Result<Json<Settings>, Failure> {
    let there = app.store.change(|settings| {
        let named = settings.configs.iter_mut().find(|named| named.id == id);
        named.map(change).transpose().map(|done| done.is_some())
    })?;
    found(there)?;
    Ok(Json(app.store.settings()))
}

/// Removes a shared config that nobody uses.
#[utoipa::path(delete, path = "/api/configs/{id}", params(("id" = String, Path)), responses(
    (status = 200, body = Settings), (status = 422, body = Problem)))]
async fn remove_config(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<Json<Settings>, Failure> {
    app.store.change(|settings| {
        settings.configs.retain(|named| named.id != id);
        Ok(())
    })?;
    Ok(Json(app.store.settings()))
}

#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
pub struct NewScript {
    pub name: String,
    pub village: Village,
    #[serde(default)]
    pub template: Template,
}

#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
pub struct ScriptText {
    pub name: String,
    /// In TypeScript.
    pub text: String,
}

/// Adds a script, which starts as one of the templates.
#[utoipa::path(post, path = "/api/scripts", request_body = NewScript, responses(
    (status = 200, body = Script), (status = 422, body = Problem)))]
async fn add_script(
    Shared(app): Shared<Arc<App>>,
    Json(NewScript {
        name,
        village,
        template,
    }): Json<NewScript>,
) -> Result<Json<Script>, Failure> {
    let script = app.store.change(|settings| {
        let script = Script {
            id: store::id(),
            name,
            village,
            text: template.text(village).into(),
        };
        settings.scripts.push(script.clone());
        Ok(script)
    })?;
    Ok(Json(script))
}

/// Replaces a script, also if there are mistakes in it.
#[utoipa::path(put, path = "/api/scripts/{id}", params(("id" = String, Path)),
    request_body = ScriptText, responses((status = 200, body = Settings),
    (status = 404, body = Problem), (status = 422, body = Problem)))]
async fn save_script(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
    Json(ScriptText { name, text }): Json<ScriptText>,
) -> Result<Json<Settings>, Failure> {
    let found = app.store.change(|settings| {
        let script = settings.scripts.iter_mut().find(|script| script.id == id);
        let found = script.is_some();
        if let Some(script) = script {
            script.name = name;
            script.text = text;
        }
        Ok(found)
    })?;
    if !found {
        return Err(Failure(StatusCode::NOT_FOUND, "No such script".into()));
    }
    Ok(Json(app.store.settings()))
}

/// Removes a script that no config uses.
#[utoipa::path(delete, path = "/api/scripts/{id}", params(("id" = String, Path)), responses(
    (status = 200, body = Settings), (status = 422, body = Problem)))]
async fn remove_script(
    Shared(app): Shared<Arc<App>>,
    Path(id): Path<String>,
) -> Result<Json<Settings>, Failure> {
    app.store.change(|settings| {
        let users = settings.who_plays_with(&id);
        if !users.is_empty() {
            let why = format!("Still used by {}", users.join(", "));
            return Err(Refused::Wrong(why));
        }
        settings.scripts.retain(|script| script.id != id);
        Ok(())
    })?;
    Ok(Json(app.store.settings()))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Text {
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Mistake {
    /// `None` if the script can be read.
    #[schema(required)]
    pub mistake: Option<String>,
}

/// Looks for mistakes in how a script is written.
#[utoipa::path(post, path = "/api/scripts/check", request_body = Text,
    responses((status = 200, body = Mistake)))]
async fn check_script(Json(Text { text }): Json<Text>) -> Json<Mistake> {
    let mistake = coc_script::to_javascript(&text).err();
    Json(Mistake { mistake })
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Types {
    /// In TypeScript.
    pub text: String,
    /// The names there are, for types that are only `string` in the text.
    pub names: BTreeMap<&'static str, Vec<String>>,
}

/// What scripts can use.
#[utoipa::path(get, path = "/api/scripts/types/{village}", params(("village" = Village, Path)),
    responses((status = 200, body = Types)))]
async fn script_types(Shared(app): Shared<Arc<App>>, Path(village): Path<Village>) -> Json<Types> {
    let content = app.library.content();
    let [home, builder] = &content.names;
    let names = match village {
        Village::Home => home,
        Village::Builder => builder,
    };
    Json(Types {
        text: village.types().into(),
        names: names.clone(),
    })
}

/// The made-up bases scripts can be tried on.
#[utoipa::path(get, path = "/api/scripts/trials", responses((status = 200, body = Vec<trial::TrialBase>)))]
async fn trials() -> Json<Vec<trial::TrialBase>> {
    Json(trial::targets())
}

#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
pub struct Attempt {
    /// In TypeScript.
    pub text: String,
    pub town_hall: u32,
    pub army: Vec<trial::Amount>,
}

/// Plays a script for the home village in the simulator, which takes a second or so.
#[utoipa::path(post, path = "/api/scripts/trials", request_body = Attempt, responses(
    (status = 200, body = trial::Trial), (status = 422, body = Problem)))]
async fn try_script(
    Shared(app): Shared<Arc<App>>,
    Json(attempt): Json<Attempt>,
) -> Result<Json<trial::Trial>, Failure> {
    let wrong = |e: String| Failure(StatusCode::UNPROCESSABLE_ENTITY, e);
    let runtime = tokio::runtime::Handle::current();
    let content = app.library.content();
    // On a thread of its own, because it calculates a lot.
    let play = move || {
        let data = GameData::load(&content.tables).map_err(|e| e.to_string())?;
        let Attempt {
            text,
            town_hall,
            army,
        } = attempt;
        let trial = runtime.block_on(trial::run(
            &data,
            trial::Tables {
                facts: &content.facts,
                walks: &content.walks,
                spells: &content.spells,
            },
            &text,
            town_hall,
            &army,
        ));
        trial.map_err(|e| e.to_string())
    };
    let trial = tokio::task::spawn_blocking(play).await;
    let trial = trial.map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(trial.map_err(wrong)?))
}

/// The same for scripts of the Builder Base.
#[utoipa::path(get, path = "/api/scripts/trials/builder", responses(
    (status = 200, body = Vec<BuilderTrialBase>), (status = 500, body = Problem)))]
async fn builder_trials(
    Shared(app): Shared<Arc<App>>,
) -> Result<Json<Vec<BuilderTrialBase>>, Failure> {
    let data = GameData::load(&app.library.content().tables);
    let data = data.map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(trial::builder::targets(&data)))
}

#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
pub struct BuilderAttempt {
    /// In TypeScript.
    pub text: String,
    pub builder_hall: u32,
    pub army: BuilderArmy,
}

/// Plays a script for the Builder Base in the simulator, in both villages.
#[utoipa::path(post, path = "/api/scripts/trials/builder", request_body = BuilderAttempt, responses(
    (status = 200, body = BuilderTrial), (status = 422, body = Problem)))]
async fn try_builder_script(
    Shared(app): Shared<Arc<App>>,
    Json(attempt): Json<BuilderAttempt>,
) -> Result<Json<BuilderTrial>, Failure> {
    let runtime = tokio::runtime::Handle::current();
    let content = app.library.content();
    let play = move || {
        let data = GameData::load(&content.tables)?;
        let tables = trial::builder::Tables {
            facts: &content.facts,
            walks: &content.walks,
            abilities: &content.abilities,
        };
        let BuilderAttempt {
            text,
            builder_hall,
            army,
        } = attempt;
        let trial = trial::builder::run(&data, tables, &text, builder_hall, &army);
        runtime.block_on(trial)
    };
    let trial = tokio::task::spawn_blocking(play).await;
    let trial = trial.map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let trial = trial.map_err(|e| Failure(StatusCode::UNPROCESSABLE_ENTITY, e.to_string()))?;
    Ok(Json(trial))
}

/// What configs can name.
#[utoipa::path(get, path = "/api/choices", responses((status = 200, body = Choices)))]
async fn choices(Shared(app): Shared<Arc<App>>) -> Json<Choices> {
    Json(app.library.content().choices.clone())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Session {
    /// Log in first.
    Out,
    In,
}

/// Whether the API can be used.
#[utoipa::path(get, path = "/api/session", responses((status = 200, body = Session)))]
async fn session(Shared(app): Shared<Arc<App>>, headers: HeaderMap) -> Json<Session> {
    let allowed = app.auth.allows(&headers);
    Json(if allowed { Session::In } else { Session::Out })
}

#[derive(Deserialize, ToSchema)]
pub struct Login {
    pub password: String,
}

/// Logs in with a cookie.
#[utoipa::path(post, path = "/api/session", request_body = Login, responses(
    (status = 204), (status = 401, body = Problem)))]
async fn login(
    Shared(app): Shared<Arc<App>>,
    headers: HeaderMap,
    Json(login): Json<Login>,
) -> Result<Response, Failure> {
    let cookie = app.auth.login(&login.password, &headers).await;
    let wrong = || Failure(StatusCode::UNAUTHORIZED, "Wrong password".into());
    let cookie = cookie.ok_or_else(wrong)?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

/// An account's name as the game's list shows it.
async fn picture(Shared(app): Shared<Arc<App>>, Path(id): Path<String>) -> Response {
    let settings = app.store.settings();
    let known = settings.accounts().any(|account| account.id == id);
    let card = known.then(|| store::read_picture(&app.store.picture_file(&id)));
    let name = card.and_then(|card| store::png(&accounts::name(&card.ok()?)).ok());
    match name {
        Some(data) => {
            let kind = (header::CONTENT_TYPE, "image/png");
            // Whoever is found again has another picture.
            let keep = (header::CACHE_CONTROL, "private, max-age=300");
            ([kind, keep], data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// What a device's screen shows, small and up to some seconds old.
async fn screen(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<Response, Failure> {
    let failed = |e: &dyn std::fmt::Display| Failure(StatusCode::BAD_GATEWAY, e.to_string());
    let frame = app.fleet.picture(&serial).await.map_err(|e| failed(&e))?;
    let data = store::png(&frame).map_err(|e| failed(&e))?;
    let headers = [
        (header::CONTENT_TYPE, "image/png"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    Ok((headers, data).into_response())
}

async fn icon(Shared(app): Shared<Arc<App>>, Path(name): Path<String>) -> Response {
    png(app.library.content().icons.get(&name).cloned())
}

fn png(file: Option<PathBuf>) -> Response {
    match file.and_then(|file| std::fs::read(file).ok()) {
        Some(data) => {
            let kind = (header::CONTENT_TYPE, "image/png");
            // They don't change under the same name, or hardly ever.
            let keep = (header::CACHE_CONTROL, "private, max-age=86400");
            ([kind, keep], data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Sends an `Event` whenever something changes.
async fn events(
    Shared(app): Shared<Arc<App>>,
) -> Sse<impl Stream<Item = Result<Message, Infallible>>> {
    let events = BroadcastStream::new(app.fleet.events()).map(|event| {
        let event = event.unwrap_or(Event::Reload);
        let text = serde_json::to_string(&event).expect("it's plain data");
        Ok(Message::default().data(text))
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

/// Video and touches, see `live`.
async fn watch(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Failure> {
    let device = app.fleet.device(&serial).await;
    let device = device.map_err(|e| {
        // The page can't see why a socket wasn't opened.
        warn!(serial, "Video: {e}");
        Failure(StatusCode::BAD_GATEWAY, e.to_string())
    })?;
    Ok(upgrade.on_upgrade(async move |socket| {
        if let Err(e) = live::show(socket, device).await {
            warn!(serial, "Video: {e}");
        }
    }))
}
