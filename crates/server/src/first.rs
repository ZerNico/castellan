//! The first start: the game's files have to be downloaded before anything works.
//! Until then there's a page that says how far it is.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::response::{Html, IntoResponse, Response};
use coc_assets::{Progress, playing};
use tokio::net::TcpListener;
use tower::ServiceExt;

use crate::{Config, Error, router};

/// How long to wait after it didn't work, like without internet.
const AGAIN: Duration = Duration::from_secs(20);

struct Start {
    /// What the page says.
    text: Mutex<String>,
    /// Everything, once it's ready.
    router: OnceLock<Router>,
}

/// Serves the app for as long as it runs.
pub async fn serve(listener: TcpListener, config: Config) -> Result<(), Error> {
    if playing::is_ready(&config.folders.assets) {
        return Ok(axum::serve(listener, router(config)?).await?);
    }
    let start = Arc::new(Start {
        text: Mutex::new("Getting the list of files".into()),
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
        let (own, assets) = (start.clone(), config.folders.assets.clone());
        let work = move || {
            let say = |progress: Progress| {
                own.say(match progress {
                    Progress::Downloaded { files, of, bytes } => format!(
                        "Downloading the game's files, {files} of {of}, {} MB",
                        bytes / 1_000_000
                    ),
                    Progress::Exported { set, .. } => format!("Preparing the pictures, {set}"),
                })
            };
            playing::prepare(&assets, &say).map_err(|e| e.to_string())
        };
        let problem = match tokio::task::spawn_blocking(work).await {
            Ok(Ok(())) => return,
            Ok(Err(problem)) => problem,
            Err(crashed) => crashed.to_string(),
        };
        start.say(format!("That didn't work, trying again soon: {problem}"));
        tokio::time::sleep(AGAIN).await;
    }
}

impl Start {
    fn say(&self, text: String) {
        println!("{text}");
        *self.text.lock().unwrap_or_else(|e| e.into_inner()) = text;
    }
}

async fn either(State(start): State<Arc<Start>>, request: Request<Body>) -> Response {
    if let Some(router) = start.router.get() {
        // It can't fail.
        let Ok(response) = router.clone().oneshot(request).await;
        return response;
    }
    let text = start.text.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    Html(PAGE.replace("{text}", &text)).into_response()
}

const PAGE: &str = r#"<!doctype html>
<html lang="en">
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width" />
<meta http-equiv="refresh" content="2" />
<title>First start</title>
<style>
  body { margin: 0; min-height: 100dvh; display: grid; place-content: center; text-align: center;
    padding: 1rem; background: #f1eadd; color: #2d231d; font: 14px system-ui, sans-serif; }
  h1 { font-size: 18px; margin: 0 0 .5rem; }
  p { margin: 0; color: #74665a; font-variant-numeric: tabular-nums; }
</style>
<h1>First start</h1>
<p>{text}</p>
</html>
"#;
