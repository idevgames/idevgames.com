//! Stable-name public documents.
//!
//! Browsers and crawlers expect these at fixed URLs (`/favicon.ico`,
//! `/robots.txt`, ...), so unlike the content-hashed snippet icons they are
//! compiled into the binary and served directly. Each response names its type
//! and can be cached for a day.

use topcoat::{
    Result,
    context::Cx,
    router::{HeaderValue, header, route},
};

const FAVICON: &[u8] = include_bytes!("../public/favicon.ico");
const LOGO_192: &[u8] = include_bytes!("../public/logo192.png");
const LOGO_512: &[u8] = include_bytes!("../public/logo512.png");
const ROBOTS: &str = include_str!("../public/robots.txt");
const MANIFEST: &str = include_str!("../public/manifest.webmanifest");

fn document(
    content_type: &'static str,
    body: &'static [u8],
) -> ([(&'static str, HeaderValue); 2], &'static [u8]) {
    (
        [
            (
                header::CONTENT_TYPE.as_str(),
                HeaderValue::from_static(content_type),
            ),
            (
                header::CACHE_CONTROL.as_str(),
                HeaderValue::from_static("public, max-age=86400"),
            ),
        ],
        body,
    )
}

#[route(GET "/favicon.ico")]
async fn favicon(cx: &Cx) -> Result<impl topcoat::router::response::IntoResponse> {
    let _ = cx;
    Ok(document("image/x-icon", FAVICON))
}

#[route(GET "/logo192.png")]
async fn logo_192(cx: &Cx) -> Result<impl topcoat::router::response::IntoResponse> {
    let _ = cx;
    Ok(document("image/png", LOGO_192))
}

#[route(GET "/logo512.png")]
async fn logo_512(cx: &Cx) -> Result<impl topcoat::router::response::IntoResponse> {
    let _ = cx;
    Ok(document("image/png", LOGO_512))
}

#[route(GET "/robots.txt")]
async fn robots(cx: &Cx) -> Result<impl topcoat::router::response::IntoResponse> {
    let _ = cx;
    Ok(document("text/plain; charset=utf-8", ROBOTS.as_bytes()))
}

#[route(GET "/manifest.webmanifest")]
async fn manifest(cx: &Cx) -> Result<impl topcoat::router::response::IntoResponse> {
    let _ = cx;
    Ok(document("application/manifest+json", MANIFEST.as_bytes()))
}
