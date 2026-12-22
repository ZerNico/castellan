//! The API. The web UI's client is generated from what's described here.

use std::convert::Infallible;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State as Shared, WebSocketUpgrade};
use axum::http::StatusCode;
use axum::response::sse::{Event as Message, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use coc_bot::config::Config;
use coc_bot::report::Doing;
use serde::Serialize;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};
use utoipa::{OpenApi, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::{App, live};

#[derive(OpenApi)]
#[openapi(
    info(title = "coc-bot"),
    components(schemas(Event, live::Picture, live::Touch))
)]
struct Description;

pub(crate) fn routes() -> OpenApiRouter<Arc<App>> {
    OpenApiRouter::with_openapi(Description::openapi())
        .routes(routes!(devices))
        .routes(routes!(start))
        .routes(routes!(stop))
        .routes(routes!(log))
        .routes(routes!(config, save_config))
        .route("/api/events", axum::routing::get(events))
        .route("/api/devices/{serial}/live", axum::routing::get(watch))
}

/// The API's description as OpenAPI JSON.
pub fn description() -> String {
    let (_, description) = routes().split_for_parts();
    let mut json = serde_json::to_value(description).expect("it's plain data");
    // A config file may leave things out, but the server always sends all of it.
    let schemas = json["components"]["schemas"].as_object_mut();
    for schema in schemas.into_iter().flat_map(|s| s.values_mut()) {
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
    /// Whether it's connected and allows debugging. Otherwise what adb says.
    pub ready: bool,
    pub status: String,
    pub bot: Bot,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, ToSchema)]
pub struct Bot {
    pub state: State,
    #[schema(required)]
    pub doing: Option<Doing>,
    /// What went wrong last, if it hasn't played since.
    #[schema(required)]
    pub problem: Option<String>,
    pub session: Session,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Stopped,
    Starting,
    Playing,
    /// Tries again soon.
    Waiting,
}

/// Since the server started.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct Session {
    pub attacks: u32,
    /// What the attacked bases offered, together.
    pub gold: u64,
    pub elixir: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Line {
    /// Milliseconds since 1970.
    pub at: u64,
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
    /// Some were missed, so everything has to be loaded again.
    Reload,
}

/// Every error's body.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
pub struct Problem {
    pub message: String,
}

pub(crate) struct Failure(StatusCode, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(Problem { message: self.1 })).into_response()
    }
}

/// All devices: those adb knows, and those that were started.
#[utoipa::path(get, path = "/api/devices", responses(
    (status = 200, body = Vec<Device>), (status = 502, body = Problem)))]
async fn devices(Shared(app): Shared<Arc<App>>) -> Result<Json<Vec<Device>>, Failure> {
    let listed = app.fleet.adb().devices().await;
    let listed = listed.map_err(|e| Failure(StatusCode::BAD_GATEWAY, format!("adb: {e}")))?;
    let mut bots = app.fleet.bots();
    let known = listed.into_iter().map(|device| Device {
        bot: bots.remove(&device.serial).unwrap_or_default(),
        ready: device.state == "device",
        status: device.state,
        serial: device.serial,
    });
    let mut out: Vec<Device> = known.collect();
    out.extend(bots.into_iter().map(|(serial, bot)| Device {
        serial,
        ready: false,
        status: "gone".into(),
        bot,
    }));
    Ok(Json(out))
}

/// Starts the bot on a device. Does nothing if it's already playing.
#[utoipa::path(post, path = "/api/devices/{serial}/start",
    params(("serial" = String, Path)),
    responses((status = 204), (status = 404, body = Problem)))]
async fn start(
    Shared(app): Shared<Arc<App>>,
    Path(serial): Path<String>,
) -> Result<StatusCode, Failure> {
    let listed = app.fleet.adb().devices().await.unwrap_or_default();
    if !listed.iter().any(|d| d.serial == serial) {
        return Err(Failure(StatusCode::NOT_FOUND, "No such device".into()));
    }
    app.fleet.start(&serial);
    Ok(StatusCode::NO_CONTENT)
}

/// Stops the bot. The game stays open as it is.
#[utoipa::path(post, path = "/api/devices/{serial}/stop",
    params(("serial" = String, Path)), responses((status = 204)))]
async fn stop(Shared(app): Shared<Arc<App>>, Path(serial): Path<String>) -> StatusCode {
    app.fleet.stop(&serial);
    StatusCode::NO_CONTENT
}

/// A device's last lines of log, the newest last.
#[utoipa::path(get, path = "/api/devices/{serial}/log",
    params(("serial" = String, Path)), responses((status = 200, body = Vec<Line>)))]
async fn log(Shared(app): Shared<Arc<App>>, Path(serial): Path<String>) -> Json<Vec<Line>> {
    Json(app.fleet.log(&serial))
}

#[utoipa::path(get, path = "/api/config", responses((status = 200, body = Config)))]
async fn config(Shared(app): Shared<Arc<App>>) -> Json<Config> {
    Json(app.store.config())
}

/// Replaces the config. Bots follow it from their next round on.
#[utoipa::path(put, path = "/api/config", request_body = Config, responses(
    (status = 204), (status = 500, body = Problem)))]
async fn save_config(
    Shared(app): Shared<Arc<App>>,
    Json(config): Json<Config>,
) -> Result<StatusCode, Failure> {
    let saved = app.store.save(config);
    saved.map_err(|e| Failure(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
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
    let device = device.map_err(|e| Failure(StatusCode::BAD_GATEWAY, e.to_string()))?;
    Ok(upgrade.on_upgrade(async move |socket| {
        if let Err(e) = live::show(socket, device).await {
            app.fleet.note(&serial, format!("Video: {e}"));
        }
    }))
}
