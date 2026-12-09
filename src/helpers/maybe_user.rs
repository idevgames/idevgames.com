use super::AuthFromRequestError;
use crate::helpers::auth_from_request;
use idevgames::models::{GithubUserRecord, User};
use rocket::{
    Request,
    http::Status,
    request::{FromRequest, Outcome},
};

pub struct MaybeUser {
    pub user: Option<(User, GithubUserRecord)>,
    pub permissions: Vec<String>,
}

impl MaybeUser {
    pub fn is_admin(&self) -> bool {
        self.permissions
            .iter()
            .any(|permission| permission == "admin")
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for MaybeUser {
    type Error = AuthFromRequestError;

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        match auth_from_request(req).await {
            Ok(Some((user, github_user, permissions))) => Outcome::Success(MaybeUser {
                user: Some((user, github_user)),
                permissions,
            }),
            Ok(None) => Outcome::Success(MaybeUser {
                user: None,
                permissions: vec![],
            }),
            Err(error @ AuthFromRequestError::UserIdDecodeError(_)) => {
                Outcome::Error((Status::BadRequest, error))
            }
            Err(error @ AuthFromRequestError::DbQueryError(_)) => {
                Outcome::Error((Status::InternalServerError, error))
            }
        }
    }
}
