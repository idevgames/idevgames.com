//! The authenticated (or anonymous) viewer of a request.
//!
//! Authorization lives here and in the handlers that call these helpers; the
//! UI only mirrors the decision. The session cookie is a Rocket-compatible
//! private cookie named `user_id`, so existing editor sessions survive the
//! framework change.

use crate::{
    application_context::ApplicationContext,
    models::{GithubUserRecord, ModelError, Permission, User},
    web::cookie_key::cookie_key,
};
use topcoat::{
    Result,
    context::{Cx, context, memoize},
    cookie::{Cookie, Cookies, cookies},
    router::error::{RouterErrorExt, forbidden},
};

/// The cookie name Rocket wrote and Topcoat must keep reading.
pub const SESSION_COOKIE: &str = "user_id";
/// Cookies are scoped to the whole site so every path can read them.
pub const SESSION_PATH: &str = "/";

/// The signed-in identity rendered in the footer and used for authorization.
#[derive(Debug)]
pub struct SessionUser {
    pub user: User,
    pub github_user: GithubUserRecord,
    pub permissions: Vec<String>,
}

impl SessionUser {
    pub fn is_admin(&self) -> bool {
        self.permissions.iter().any(|name| name == "admin")
    }
}

pub fn db(cx: &Cx) -> toasty::Db {
    context::<ApplicationContext>(cx).db.clone()
}

pub fn github_client(cx: &Cx) -> &'_ crate::github_client::GithubClient {
    &context::<ApplicationContext>(cx).github_client
}

/// Reads a private cookie through the Rocket-compatible key.
pub fn read_private(cx: &Cx, name: &str) -> Option<Cookie<'static>> {
    cookies(cx).private(cookie_key(cx)).get(name)
}

/// Writes a private cookie with the hardened defaults, matching the attributes
/// the previous server used so old and new cookies remain interchangeable.
pub fn write_private(cx: &Cx, cookie: Cookie<'static>) {
    let secure = context::<CookieSecurity>(cx).0;
    let cookie = Cookie::build(cookie)
        .path(SESSION_PATH)
        .http_only(true)
        .same_site(topcoat::cookie::SameSite::Lax)
        .secure(secure)
        .build();
    cookies(cx).private(cookie_key(cx)).add(cookie);
}

/// Queues the removal of a private cookie, matching name and path.
pub fn remove_private(cx: &Cx, name: &str) {
    cookies(cx)
        .private(cookie_key(cx))
        .remove(Cookie::build((name.to_owned(), String::new())).path(SESSION_PATH));
}

/// Whether cookies should carry the `Secure` attribute. Production deployments
/// terminate TLS in front of the process and set `IDG_COOKIE_SECURE=true`;
/// local HTTP development leaves it off so the browser still stores them.
#[derive(Clone, Copy, Debug)]
pub struct CookieSecurity(pub bool);

impl CookieSecurity {
    pub fn from_env() -> Self {
        Self(matches!(
            std::env::var("IDG_COOKIE_SECURE").as_deref(),
            Ok("true" | "1" | "yes")
        ))
    }
}

/// A session lookup failure, cloned cheaply for memoized callers.
#[derive(Debug, Clone, thiserror::Error)]
#[error("session lookup failed: {0}")]
pub struct SessionLookup(String);

impl From<ModelError> for SessionLookup {
    fn from(error: ModelError) -> Self {
        Self(error.to_string())
    }
}

/// Loads the current viewer once per request. Missing, undecryptable, stale, or
/// half-provisioned sessions are treated as anonymous; a stale cookie is
/// cleared so the browser stops sending it.
#[memoize]
pub async fn current_user(cx: &Cx) -> std::result::Result<Option<SessionUser>, SessionLookup> {
    let Some(cookie) = read_private(cx, SESSION_COOKIE) else {
        return Ok(None);
    };
    let Ok(user_id) = cookie.value().parse::<i32>() else {
        remove_private(cx, SESSION_COOKIE);
        return Ok(None);
    };

    let mut db = db(cx);
    let Some(user) = User::find_by_id(&mut db, user_id).await? else {
        remove_private(cx, SESSION_COOKIE);
        return Ok(None);
    };
    let Some(github_user) = GithubUserRecord::find_by_user_id(&mut db, user_id).await? else {
        remove_private(cx, SESSION_COOKIE);
        return Ok(None);
    };
    let permissions = Permission::find_by_user_id(&mut db, user_id)
        .await?
        .into_iter()
        .map(|permission| permission.name)
        .collect();

    Ok(Some(SessionUser {
        user,
        github_user,
        permissions,
    }))
}

/// Borrows the viewer once per request, mapping lookup failures onto the
/// router's internal error.
pub async fn viewer(cx: &Cx) -> Result<Option<&SessionUser>> {
    match current_user(cx).await {
        Ok(user) => Ok(user.as_ref()),
        Err(error) => {
            tracing::error!(%error, "session lookup failed");
            Err(topcoat::Error::msg(error.to_string()))
        }
    }
}

pub fn is_admin(user: Option<&SessionUser>) -> bool {
    user.is_some_and(SessionUser::is_admin)
}

/// The viewer or `401`, for pages that require a session.
pub async fn require_user(cx: &Cx) -> Result<&SessionUser> {
    viewer(cx).await?.ok_or_unauthorized().map_err(Into::into)
}

/// The viewer or `401`, and `403` unless they hold the `admin` permission.
pub async fn require_admin(cx: &Cx) -> Result<&SessionUser> {
    let user = require_user(cx).await?;
    if user.is_admin() {
        Ok(user)
    } else {
        Err(forbidden().into())
    }
}

/// Establishes the session after a verified OAuth exchange.
pub fn establish_session(cx: &Cx, user_id: i32) {
    let secure = context::<CookieSecurity>(cx).0;
    let cookie = Cookie::build((SESSION_COOKIE, user_id.to_string()))
        .path(SESSION_PATH)
        .http_only(true)
        .same_site(topcoat::cookie::SameSite::Lax)
        .secure(secure)
        .build();
    cookies(cx).private(cookie_key(cx)).add(cookie);
}

/// Ends the session.
pub fn clear_session(cx: &Cx) {
    remove_private(cx, SESSION_COOKIE);
}
