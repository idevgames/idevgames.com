pub mod admin_only;
pub mod maybe_user;

use crate::application_context::ApplicationContext;
use idevgames::models::{GithubUserRecord, ModelError, Permission, User};
use rocket::request::Request;
use std::num::ParseIntError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AuthFromRequestError {
    #[error("Could not parse uid from cookie with error {0}")]
    UserIdDecodeError(#[from] ParseIntError),

    #[error("Could not query the database with error {0}")]
    DbQueryError(#[from] ModelError),
}

async fn auth_from_request(
    req: &Request<'_>,
) -> Result<Option<(User, GithubUserRecord, Vec<String>)>, AuthFromRequestError> {
    let context = req
        .rocket()
        .state::<ApplicationContext>()
        .expect("application state is installed during bootstrap");
    let mut db = context.db.clone();
    let cookies = req.cookies();
    let Some(cookie) = cookies.get_private("user_id") else {
        return Ok(None);
    };

    let uid = cookie.value().parse::<i32>()?;
    let Some(user) = User::find_by_id(&mut db, uid).await? else {
        cookies.remove_private(cookie);
        return Ok(None);
    };
    let Some(github_user) = GithubUserRecord::find_by_user_id(&mut db, uid).await? else {
        cookies.remove_private(cookie);
        return Ok(None);
    };
    let permissions = Permission::find_by_user_id(&mut db, uid)
        .await?
        .into_iter()
        .map(|permission| permission.name)
        .collect();

    Ok(Some((user, github_user, permissions)))
}
