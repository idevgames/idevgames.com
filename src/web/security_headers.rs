//! Response hardening.
//!
//! The site renders no scripts, so the content policy can deny them outright;
//! the other headers are conservative defaults for a server-rendered site.

use topcoat::{
    context::Cx,
    router::{Body, Layer, Next, header, response::Response},
};

/// The shipped site runs no scripts, so the policy denies them. `topcoat dev`
/// injects its live-reload script from the dev server, so that one process gets
/// a policy that admits it; production never sets `TOPCOAT_DEV_URL`.
fn content_security_policy() -> &'static str {
    if std::env::var_os("TOPCOAT_DEV_URL").is_some() {
        "default-src 'self' http://127.0.0.1:59039 ws://127.0.0.1:59039; \
         script-src 'self' http://127.0.0.1:59039; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; form-action 'self'; frame-ancestors 'none'; base-uri 'self'"
    } else {
        "default-src 'self'; script-src 'none'; style-src 'self'; \
         img-src 'self' data:; form-action 'self'; frame-ancestors 'none'; base-uri 'self'"
    }
}

#[derive(Clone, Copy)]
pub struct SecurityHeaders;

impl Layer for SecurityHeaders {
    fn path(&self) -> Option<&topcoat::router::Path> {
        None
    }

    fn handle<'a>(
        &'a self,
        cx: &'a Cx,
        body: Body,
        next: Next<'a>,
    ) -> topcoat::router::LayerFuture<'a> {
        Box::pin(async move {
            let mut response: Response = next.run(cx, body).await?;
            let headers = response.headers_mut();
            headers.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                header::HeaderValue::from_static("nosniff"),
            );
            headers.insert(
                header::X_FRAME_OPTIONS,
                header::HeaderValue::from_static("DENY"),
            );
            headers.insert(
                header::REFERRER_POLICY,
                header::HeaderValue::from_static("strict-origin-when-cross-origin"),
            );
            headers.insert(
                header::CONTENT_SECURITY_POLICY,
                header::HeaderValue::from_static(content_security_policy()),
            );
            Ok(response)
        })
    }
}
