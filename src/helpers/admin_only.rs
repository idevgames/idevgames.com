use super::{AuthFromRequestError, auth_from_request};
use idevgames::models::{GithubUserRecord, ModelError, User};
use rocket::{
    http::Status,
    request::{FromRequest, Outcome, Request},
};
use std::num::ParseIntError;
use thiserror::Error;

pub struct AdminOnly {
    pub user: (User, GithubUserRecord),
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AdminOnly {
    type Error = AdminOnlyError;

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        match auth_from_request(req).await {
            Ok(Some((user, github_user, permissions)))
                if permissions.iter().any(|permission| permission == "admin") =>
            {
                Outcome::Success(AdminOnly {
                    user: (user, github_user),
                })
            }
            Ok(Some(_)) => Outcome::Error((Status::Forbidden, AdminOnlyError::NotAdmin)),
            Ok(None) => Outcome::Error((Status::Unauthorized, AdminOnlyError::NotLoggedIn)),
            Err(AuthFromRequestError::UserIdDecodeError(error)) => {
                Outcome::Error((Status::BadRequest, AdminOnlyError::UserIdDecodeError(error)))
            }
            Err(AuthFromRequestError::DbQueryError(error)) => Outcome::Error((
                Status::InternalServerError,
                AdminOnlyError::DbQueryError(error),
            )),
        }
    }
}

#[derive(Debug, Error)]
pub enum AdminOnlyError {
    #[error("The user is not an admin")]
    NotAdmin,

    #[error("No user is logged in")]
    NotLoggedIn,

    #[error("Could not parse uid from cookie with error {0}")]
    UserIdDecodeError(#[from] ParseIntError),

    #[error("Could not query the database with error {0}")]
    DbQueryError(#[from] ModelError),
}
