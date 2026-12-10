//! `/api/session`: the compatibility identity endpoints.

use super::{ApiError, ApiOutcome, ApiResponse};
use crate::{
    models::{GithubUserRecord, ModelError, Permission},
    web::session::{self, SessionUser},
};
use serde::Serialize;
use topcoat::{Result, context::Cx, router::route};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionIdentity {
    id: i32,
    github_user_id: i64,
    login: String,
}

impl SessionIdentity {
    fn from_user(user: &SessionUser) -> Self {
        Self {
            id: user.user.id,
            github_user_id: user.github_user.id,
            login: user.github_user.login.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSessionOutput {
    user: Option<SessionIdentity>,
    permissions: Vec<String>,
}

#[route(GET)]
async fn get_session(cx: &Cx) -> Result<ApiOutcome> {
    let result: Result<GetSessionOutput, ApiError> = async {
        let user = session::viewer(cx).await.map_err(|_| ApiError::Database)?;
        let identity = user.map(SessionIdentity::from_user);
        let permissions = user
            .map(|user| user.permissions.clone())
            .unwrap_or_default();
        Ok(GetSessionOutput {
            user: identity,
            permissions,
        })
    }
    .await;
    Ok(ApiOutcome::from_result(result))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetGithubAuthorizationUrlOutput {
    url: String,
}

#[route(GET "./github_authorization_url")]
async fn github_authorization_url(cx: &Cx) -> Result<ApiOutcome> {
    let url = session::github_client(cx).authorization_url_legacy();
    Ok(ApiOutcome::Ok(ApiResponse::ok(
        &GetGithubAuthorizationUrlOutput { url },
    )))
}

#[derive(Debug, serde::Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubCallbackOutput {
    user: SessionIdentity,
    permissions: Vec<String>,
}

/// Kept for API consumers that drive the exchange themselves; the browser flow
/// uses `/github_callback`, which enforces OAuth state and PKCE.
#[route(GET "./github_callback")]
async fn github_callback(cx: &Cx) -> Result<ApiOutcome> {
    let result: Result<GithubCallbackOutput, ApiError> = async {
        let query = topcoat::router::parse_query_params::<CallbackQuery>(cx)
            .map_err(|_| ApiError::ParseInt)?;
        let code = query.code.ok_or(ApiError::ParseInt)?;
        let client = session::github_client(cx);
        let token = client
            .get_access_token(&code, None)
            .await
            .map_err(|_| ApiError::Remote)?;
        let detail = client
            .get_user_detail_by_access_token(&token.access_token)
            .await
            .map_err(|_| ApiError::Remote)?;
        let mut db = session::db(cx);
        let Some(record) = GithubUserRecord::find_by_id(&mut db, detail.id)
            .await
            .map_err(|error| match error {
                ModelError::UserNotFound => ApiError::NotFound("The resource was not found"),
                error => ApiError::from(error),
            })?
        else {
            return Err(ApiError::NotFound("The resource was not found"));
        };
        let user = record
            .get_user(&mut db)
            .await
            .map_err(|error| match error {
                ModelError::UserNotFound => ApiError::NotFound("The resource was not found"),
                error => ApiError::from(error),
            })?;
        let permissions = Permission::find_by_user_id(&mut db, user.id)
            .await?
            .into_iter()
            .map(|permission| permission.name)
            .collect();
        session::establish_session(cx, user.id);
        Ok(GithubCallbackOutput {
            user: SessionIdentity {
                id: user.id,
                github_user_id: record.id,
                login: record.login,
            },
            permissions,
        })
    }
    .await;
    Ok(ApiOutcome::from_result(result))
}

#[route(DELETE)]
async fn delete(cx: &Cx) -> Result<ApiOutcome> {
    session::clear_session(cx);
    Ok(ApiOutcome::Ok(ApiResponse::ok(&DeleteSessionOutput {})))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSessionOutput {}
