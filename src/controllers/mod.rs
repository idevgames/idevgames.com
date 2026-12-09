pub mod auth;
pub mod snippets;

#[cfg(test)]
mod tests;

use crate::helpers::AuthFromRequestError;
use idevgames::{github_client::GithubClientError, models::ModelError};
use rocket::{
    Request, Response,
    http::{ContentType, Status},
    response::{self, Responder},
    serde::json::serde_json::json,
};
use std::{io::Cursor, num::ParseIntError};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HandlerError {
    #[error("The resource was not found")]
    NotFound,

    #[error("Failed to query the database with error {0}")]
    DatabaseError(#[from] ModelError),

    #[error("HTTP Error {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("Parse error {0}")]
    ParseIntError(#[from] ParseIntError),
}

impl HandlerError {
    fn status_code(&self) -> Status {
        match self {
            Self::NotFound => Status::NotFound,
            Self::ParseIntError(_) => Status::BadRequest,
            Self::DatabaseError(_) | Self::HttpError(_) => Status::InternalServerError,
        }
    }

    fn external_message(&self) -> &str {
        match self {
            Self::NotFound => "The resource was not found",
            Self::DatabaseError(_) => "Unable to query database",
            Self::HttpError(_) => "Unable to contact a remote server",
            Self::ParseIntError(_) => "Unable to parse int",
        }
    }
}

impl<'r> Responder<'r, 'static> for HandlerError {
    fn respond_to(self, _request: &'r Request<'_>) -> response::Result<'static> {
        let body = json!({ "message": self.external_message() }).to_string();
        Response::build()
            .sized_body(body.len(), Cursor::new(body))
            .header(ContentType::JSON)
            .status(self.status_code())
            .ok()
    }
}

impl From<AuthFromRequestError> for HandlerError {
    fn from(error: AuthFromRequestError) -> Self {
        match error {
            AuthFromRequestError::UserIdDecodeError(error) => Self::ParseIntError(error),
            AuthFromRequestError::DbQueryError(error) => Self::DatabaseError(error),
        }
    }
}

impl From<GithubClientError> for HandlerError {
    fn from(error: GithubClientError) -> Self {
        match error {
            GithubClientError::HttpError(error) => Self::HttpError(error),
        }
    }
}
