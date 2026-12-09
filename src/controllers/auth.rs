use super::HandlerError;
use crate::{application_context::ApplicationContext, helpers::maybe_user::MaybeUser};
use idevgames::{
    github_client::GithubClient,
    models::{GithubUserRecord, ModelError, Permission, User},
};
use rocket::{
    State, delete, get,
    http::{Cookie, CookieJar},
    serde::json::Json,
};
use serde::{Deserialize, Serialize};
use toasty::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionIdentity {
    id: i32,
    github_user_id: i64,
    login: String,
}

#[get("/session")]
pub async fn get_session(user: MaybeUser) -> Json<GetSessionOutput> {
    let identity = user.user.map(|(user, github_user)| SessionIdentity {
        id: user.id,
        github_user_id: github_user.id,
        login: github_user.login,
    });
    Json(GetSessionOutput {
        user: identity,
        permissions: user.permissions,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSessionOutput {
    user: Option<SessionIdentity>,
    permissions: Vec<String>,
}

#[get("/session/github_authorization_url")]
pub async fn get_github_authorization_url(
    ctxt: &State<ApplicationContext>,
) -> Json<GetGithubAuthorizationUrlOutput> {
    Json(GetGithubAuthorizationUrlOutput {
        url: ctxt.github_client.authorization_url(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetGithubAuthorizationUrlOutput {
    url: String,
}

#[get("/session/github_callback?<code>")]
pub async fn github_callback(
    ctxt: &State<ApplicationContext>,
    cookies: &CookieJar<'_>,
    code: &str,
) -> Result<Json<GithubCallbackOutput>, HandlerError> {
    let (user, github_user) = auth_with_github(&ctxt.github_client, &ctxt.db, code).await?;
    let mut db = ctxt.db.clone();
    let permissions = Permission::find_by_user_id(&mut db, user.id).await?;
    cookies.add_private(Cookie::new("user_id", user.id.to_string()));

    Ok(Json(GithubCallbackOutput {
        user: SessionIdentity {
            id: user.id,
            github_user_id: github_user.id,
            login: github_user.login,
        },
        permissions: permissions
            .into_iter()
            .map(|permission| permission.name)
            .collect(),
    }))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubCallbackOutput {
    user: SessionIdentity,
    permissions: Vec<String>,
}

async fn auth_with_github(
    github_client: &GithubClient,
    db: &Db,
    code: &str,
) -> Result<(User, GithubUserRecord), HandlerError> {
    let authorization = github_client.get_access_token(code).await?;
    let user_detail = github_client
        .get_user_detail_by_access_token(&authorization.access_token)
        .await?;
    let mut db = db.clone();
    let Some(github_user) = GithubUserRecord::find_by_id(&mut db, user_detail.id).await? else {
        return Err(HandlerError::NotFound);
    };
    let user = github_user
        .get_user(&mut db)
        .await
        .map_err(|error| match error {
            ModelError::UserNotFound => HandlerError::NotFound,
            error => HandlerError::DatabaseError(error),
        })?;
    Ok((user, github_user))
}

#[delete("/session", data = "<_input>")]
pub async fn delete(
    cookies: &CookieJar<'_>,
    _input: Json<DeleteSessionInput>,
) -> Json<DeleteSessionOutput> {
    cookies.remove_private(Cookie::from("user_id"));
    Json(DeleteSessionOutput {})
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSessionInput {}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSessionOutput {}
