//! The compatibility JSON API under `/api`.
//!
//! These endpoints existed before the migration and may have consumers outside
//! this repository. They keep their methods, statuses, and camelCase field
//! names, and reuse the same domain operations as the HTML pages so visibility
//! and validation cannot diverge. Removal requires an explicit consumer
//! review, so nothing here should be deleted casually.

mod session;
mod snippets;

use serde::Serialize;
use thiserror::Error;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        content::Json,
        response::{IntoResponse, Response},
    },
};

/// Errors any compatibility handler may raise.
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("{0}")]
    NotFound(&'static str),
    #[error("Unable to query database")]
    Database,
    #[error("Unable to contact a remote server")]
    Remote,
    #[error("Unable to parse int")]
    ParseInt,
    #[error("The user is not an admin")]
    NotAdmin,
    #[error("No user is logged in")]
    NotLoggedIn,
}

impl ApiError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::ParseInt => StatusCode::BAD_REQUEST,
            Self::NotAdmin => StatusCode::FORBIDDEN,
            Self::NotLoggedIn => StatusCode::UNAUTHORIZED,
            Self::Database | Self::Remote => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl From<crate::models::ModelError> for ApiError {
    fn from(error: crate::models::ModelError) -> Self {
        tracing::error!(?error, "database error in API handler");
        Self::Database
    }
}

impl From<toasty::Error> for ApiError {
    fn from(error: toasty::Error) -> Self {
        tracing::error!(?error, "database error in API handler");
        Self::Database
    }
}

impl From<crate::github_client::GithubClientError> for ApiError {
    fn from(error: crate::github_client::GithubClientError) -> Self {
        tracing::warn!(?error, "GitHub call failed in API handler");
        Self::Remote
    }
}

/// Renders the error as a JSON `{ "message": ... }` body with its status.
impl IntoResponse for ApiError {
    fn into_response(self, cx: &Cx) -> Result<Response> {
        let status = self.status();
        let body = Json(serde_json::json!({ "message": self.to_string() }));
        let mut response = body.into_response(cx)?;
        *response.status_mut() = status;
        Ok(response)
    }
}

/// The success shape: a JSON payload with its status.
pub struct ApiResponse(pub StatusCode, pub serde_json::Value);

impl ApiResponse {
    pub fn ok<T: Serialize>(value: &T) -> Self {
        Self(
            StatusCode::OK,
            serde_json::to_value(value).expect("API payloads serialize"),
        )
    }
}

impl IntoResponse for ApiResponse {
    fn into_response(self, cx: &Cx) -> Result<Response> {
        let Self(status, value) = self;
        let mut response = Json(value).into_response(cx)?;
        *response.status_mut() = status;
        Ok(response)
    }
}

/// Every handler produces this, so failures keep their JSON shape and status
/// instead of becoming a bare router 500.
pub enum ApiOutcome {
    Ok(ApiResponse),
    Failed(ApiError),
}

impl ApiOutcome {
    pub fn from_result<T: Serialize>(result: Result<T, ApiError>) -> Self {
        match result {
            Ok(value) => Self::Ok(ApiResponse::ok(&value)),
            Err(error) => Self::Failed(error),
        }
    }
}

impl IntoResponse for ApiOutcome {
    fn into_response(self, cx: &Cx) -> Result<Response> {
        match self {
            Self::Ok(response) => response.into_response(cx),
            Self::Failed(error) => error.into_response(cx),
        }
    }
}
