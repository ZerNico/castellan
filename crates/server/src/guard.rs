//! Without a login, other websites open in the same browser mustn't reach the
//! API. They could otherwise start the bot or change its config.

use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

pub async fn own_page(request: Request, next: Next) -> Response {
    if allowed(request.headers()) {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

/// The address has to be this computer's, because a website can point its own
/// name here. And a page that asks has to be from the same address, or from
/// the development server, which is on this computer, too.
fn allowed(headers: &HeaderMap) -> bool {
    let text = |name| headers.get(name).map(|v| v.to_str().unwrap_or("?"));
    let host = text(header::HOST).is_some_and(local);
    let origin =
        text(header::ORIGIN).is_none_or(|origin| origin.strip_prefix("http://").is_some_and(local));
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
        let headers = headers.iter().map(|(name, value)| {
            let name = axum::http::HeaderName::from_static(name);
            (name, value.parse().unwrap())
        });
        allowed(&headers.collect())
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
}
