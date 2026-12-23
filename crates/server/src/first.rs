//! The first start: the models and the game's files have to be downloaded before anything
//! works. Until then there's a page that says how far it is.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::{Json, Router};
use coc_assets::{Progress, models, playing};
use serde::Serialize;
use tokio::net::TcpListener;
use tower::ServiceExt;

use crate::{Config, Error, router};

/// How long to wait after it didn't work, like without internet.
const AGAIN: Duration = Duration::from_secs(20);
const PAGE: &str = include_str!("first.html");
/// About how much of the game's files it needs.
const GAME: u64 = 125_000_000;
/// What the page asks while it waits.
const STEP: &str = "/first-start";

/// What the page shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct Step {
    text: String,
    /// In percent, if it's known.
    done: Option<u64>,
    /// Why the last try didn't work.
    problem: Option<String>,
}

struct Start {
    step: Mutex<Step>,
    /// Everything, once it's ready.
    router: OnceLock<Router>,
}

/// Serves the app for as long as it runs.
pub async fn serve(listener: TcpListener, config: Config) -> Result<(), Error> {
    let folders = &config.folders;
    if playing::is_ready(&folders.assets) && models::are_ready(&folders.models) {
        return Ok(axum::serve(listener, router(config)?).await?);
    }
    let start = Arc::new(Start {
        step: Mutex::default(),
        router: OnceLock::new(),
    });
    let waiting = Router::new().fallback(either).with_state(start.clone());
    let served = async { Ok::<_, Error>(axum::serve(listener, waiting).await?) };
    let prepared = async {
        prepare(&start, &config).await;
        // Has to be set once only, and it is.
        let _ = start.router.set(router(config)?);
        Ok::<_, Error>(())
    };
    tokio::try_join!(served, prepared)?;
    Ok(())
}

async fn prepare(start: &Arc<Start>, config: &Config) {
    loop {
        let (own, folders) = (start.clone(), config.folders.clone());
        let work = move || {
            let say = |progress: Progress| own.say(step(&progress));
            own.say(Step {
                text: "Looking what's missing".into(),
                ..Step::default()
            });
            models::prepare(&folders.models, &say)
                .and_then(|()| playing::prepare(&folders.assets, &say))
                .map_err(|e| e.to_string())
        };
        let problem = match tokio::task::spawn_blocking(work).await {
            Ok(Ok(())) => return,
            Ok(Err(problem)) => problem,
            Err(crashed) => crashed.to_string(),
        };
        start.say(Step {
            text: "That didn't work, trying again soon".into(),
            done: None,
            problem: Some(problem),
        });
        tokio::time::sleep(AGAIN).await;
    }
}

fn step(progress: &Progress) -> Step {
    let (text, done) = match progress {
        Progress::Models { bytes, of } => {
            let text = format!("Downloading the models, {} MB", bytes / 1_000_000);
            (text, bytes * 100 / of.max(&1))
        }
        Progress::Downloaded { bytes, .. } => {
            let text = format!("Downloading the game's files, {} MB", bytes / 1_000_000);
            // They come in several parts, and only the current one's number is known.
            (text, (bytes * 100 / GAME).min(99))
        }
        Progress::Exported { .. } => ("Preparing the pictures".into(), 100),
    };
    Step {
        text,
        done: Some(done),
        problem: None,
    }
}

impl Start {
    fn say(&self, step: Step) {
        let mut now = self.step.lock().unwrap_or_else(|e| e.into_inner());
        if *now != step {
            println!(
                "{}{}",
                step.text,
                step.problem
                    .as_ref()
                    .map_or(String::new(), |p| format!(": {p}"))
            );
            *now = step;
        }
    }
}

async fn either(State(start): State<Arc<Start>>, request: Request<Body>) -> Response {
    let path = request.uri().path();
    if let Some(router) = start.router.get() {
        if path == STEP {
            // The page loads the app then.
            return StatusCode::NO_CONTENT.into_response();
        }
        // It can't fail.
        let Ok(response) = router.clone().oneshot(request).await;
        return response;
    }
    let fresh = [(header::CACHE_CONTROL, "no-store")];
    if path == STEP {
        let step = start.step.lock().unwrap_or_else(|e| e.into_inner()).clone();
        return (fresh, Json(step)).into_response();
    }
    if path.starts_with("/api/") {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    (fresh, Html(PAGE)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_far_it_is() {
        let models = step(&Progress::Models {
            bytes: 32_000_000,
            of: 64_000_000,
        });
        assert_eq!(models.text, "Downloading the models, 32 MB");
        assert_eq!(models.done, Some(50));
        let files = step(&Progress::Downloaded {
            files: 0,
            of: 0,
            bytes: 200_000_000,
        });
        assert_eq!(files.done, Some(99));
    }
}
