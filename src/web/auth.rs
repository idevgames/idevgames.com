//! OAuth entry, callback, and logout, plus the footer's session controls.
//!
//! The login link is an ordinary anchor to a server route; the callback is a
//! server route that validates the OAuth state, exchanges the code, and
//! redirects home. No callback JavaScript or session bootstrap request exists.

use crate::{
    models::GithubUserRecord,
    web::{
        session::{self, read_private, remove_private, write_private},
        styles,
    },
};
use base64::Engine as _;
use cookie::Cookie;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{bad_request, see_other},
        page,
    },
    view::{ViewExt, view},
};

// The auth pages are served at the site root (`/login`, `/logout`, ...), so the
// module itself contributes no URL segment.
topcoat::router::segment!(kind: Group);

/// Names of the short-lived cookies the OAuth dance uses. All are private, so
/// neither the state nor the verifier is readable or forgeable by the browser.
const STATE_COOKIE: &str = "oauth_state";
const VERIFIER_COOKIE: &str = "oauth_verifier";
const STATE_MAX_AGE: i64 = 600;

/// `/login`: seeds anti-CSRF state and PKCE, then redirects to GitHub.
#[page("./login")]
async fn login(cx: &Cx) -> Result<()> {
    let client = session::github_client(cx);
    let state = random_token();
    let verifier = random_token();
    let challenge = pkce_challenge(&verifier);

    write_private(
        cx,
        Cookie::build((STATE_COOKIE, state.clone()))
            .path("/")
            .http_only(true)
            .same_site(cookie::SameSite::Lax)
            .max_age(cookie::time::Duration::seconds(STATE_MAX_AGE))
            .build(),
    );
    write_private(
        cx,
        Cookie::build((VERIFIER_COOKIE, verifier))
            .path("/")
            .http_only(true)
            .same_site(cookie::SameSite::Lax)
            .max_age(cookie::time::Duration::seconds(STATE_MAX_AGE))
            .build(),
    );

    Err(see_other(client.authorization_url(&state, &challenge)).into())
}

/// `/logout`: POST only, drops the session cookie, redirects home.
#[page(POST "./logout")]
async fn logout(cx: &Cx) -> Result<()> {
    session::clear_session(cx);
    Err(see_other("/").into())
}

/// Request-side parameters of the callback.
#[derive(Debug, Default, Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// `/github_callback`: validates state, exchanges the code, loads the existing
/// local user, establishes the session, and redirects home.
#[page("./github_callback")]
async fn github_callback(cx: &Cx) -> Result<()> {
    let query = topcoat::router::parse_query_params::<CallbackQuery>(cx)
        .map_err(|_| bad_request("the callback parameters could not be read"))?;

    // The temporary cookies are single-use: consume them whatever happens next.
    let expected_state = read_private(cx, STATE_COOKIE).map(|cookie| cookie.value().to_owned());
    let verifier = read_private(cx, VERIFIER_COOKIE).map(|cookie| cookie.value().to_owned());
    remove_private(cx, STATE_COOKIE);
    remove_private(cx, VERIFIER_COOKIE);

    if query.error.is_some() {
        return Err(bad_request("GitHub reported an authorization failure").into());
    }
    let (Some(code), Some(state), Some(expected), Some(verifier)) =
        (query.code, query.state, expected_state, verifier)
    else {
        return Err(bad_request("the OAuth callback is incomplete or expired").into());
    };
    if !constant_time_eq(state.as_bytes(), expected.as_bytes()) {
        return Err(bad_request("the OAuth state did not match").into());
    }

    let client = session::github_client(cx);
    let token = client
        .get_access_token(&code, Some(&verifier))
        .await
        .map_err(|error| {
            tracing::warn!(?error, "GitHub token exchange failed");
            topcoat::router::error::internal_server_error(error)
        })?;
    let detail = client
        .get_user_detail_by_access_token(&token.access_token)
        .await
        .map_err(|error| {
            tracing::warn!(?error, "GitHub user lookup failed");
            topcoat::router::error::internal_server_error(error)
        })?;

    let mut db = session::db(cx);
    let Some(record) = GithubUserRecord::find_by_id(&mut db, detail.id).await? else {
        return Err(topcoat::router::error::forbidden().into());
    };
    let user = record.get_user(&mut db).await?;
    session::establish_session(cx, user.id);
    Err(see_other("/").into())
}

/// The footer's login/logout control. Login is a link; logout is a POST form
/// with a 303 back home.
pub fn session_controls<'a>(
    cx: &'a Cx,
    user: Option<&'a session::SessionUser>,
) -> topcoat::view::BoxView<'a> {
    match user {
        Some(user) => view! {
            "Hello "
            (&user.github_user.login)
            "! "
            <form method="post" action="/logout" class="inline">
                <button type="submit" class=(styles::LINK)>"Logout"</button>
            </form>
        }
        .boxed(),
        None => view! {
            "Editors of the site can "
            <a class=(styles::LINK) href="/login">"login"</a>
            "."
        }
        .boxed(),
    }
}

fn random_token() -> String {
    use rand::RngCore as _;
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in a.iter().zip(b) {
        difference |= left ^ right;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_the_rfc_7636_example() {
        // RFC 7636, Appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn state_comparison_is_exact() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[test]
    fn random_tokens_are_unguessable_lengths() {
        let a = random_token();
        let b = random_token();
        assert_ne!(a, b);
        assert!(a.len() >= 32);
    }
}
