//! Who may use the API: someone who's logged in, or this computer if there's no
//! login. Either way, other websites open in the same browser may not. They
//! could otherwise start the bot or change its config.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::App;

pub async fn check(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
    let (headers, path) = (request.headers(), request.uri().path());
    if !own_page(headers, app.auth.needed()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    // The page itself is public, and so is logging in.
    let open = !path.starts_with("/api/") || path == "/api/session";
    if open || app.auth.allows(headers) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

/// A page that asks has to be from the same address, or from the development
/// server, which is on this computer, too. Without a login, that address has to
/// be this computer's, because a website can point its own name here.
fn own_page(headers: &HeaderMap, login: bool) -> bool {
    let text = |name| headers.get(name).map(|v| v.to_str().unwrap_or("?"));
    let name = text(header::HOST);
    let host = name.is_some_and(|name| login || local(name));
    let origin = text(header::ORIGIN).is_none_or(|origin| {
        let from = origin.split_once("://").map(|(_, from)| from);
        from.is_some_and(|from| Some(from) == name || local(from) && name.is_some_and(local))
    });
    // Browsers leave the origin out for pictures and the like.
    let site = headers
        .get("sec-fetch-site")
        .is_none_or(|v| v != "cross-site");
    host && origin && site
}

fn local(address: &str) -> bool {
    let name = address.rsplit_once(':').map_or(address, |(name, _)| name);
    ["localhost", "127.0.0.1", "[::1]"].contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(headers: &[(&'static str, &str)]) -> bool {
        with_login(headers, false)
    }

    fn with_login(headers: &[(&'static str, &str)], login: bool) -> bool {
        let headers = headers.iter().map(|(name, value)| {
            let name = axum::http::HeaderName::from_static(name);
            (name, value.parse().unwrap())
        });
        own_page(&headers.collect(), login)
    }

    #[test]
    fn only_this_computers_pages() {
        let host = ("host", "127.0.0.1:7450");
        assert!(asked(&[host]));
        assert!(asked(&[host, ("origin", "http://localhost:5173")]));
        assert!(!asked(&[host, ("origin", "https://example.com")]));
        assert!(!asked(&[host, ("origin", "http://localhost.example.com")]));
        assert!(!asked(&[host, ("origin", "null")]));
        assert!(!asked(&[host, ("sec-fetch-site", "cross-site")]));
        // A foreign name that points here.
        assert!(!asked(&[("host", "example.com:7450")]));
        assert!(!asked(&[]));
    }

    #[test]
    fn with_a_login_from_anywhere_but_only_the_own_page() {
        let host = ("host", "home.example:7450");
        assert!(with_login(&[host], true));
        assert!(with_login(
            &[host, ("origin", "https://home.example:7450")],
            true
        ));
        assert!(!with_login(
            &[host, ("origin", "https://example.com")],
            true
        ));
        assert!(!with_login(
            &[host, ("origin", "http://localhost:5173")],
            true
        ));
    }
}
