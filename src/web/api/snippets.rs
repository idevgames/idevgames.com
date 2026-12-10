//! `/api/snippets`: the compatibility list/detail/mutation endpoints.
//!
//! The API keeps its own `show_hidden` spelling while browser pages use
//! `showHidden`, as they always did. Visibility and validation come from the
//! same helpers the HTML pages use.

use super::{ApiError, ApiOutcome};
use crate::{
    models::{Snippet, snippets::SnippetInput},
    web::{
        session,
        snippets::form::{self, RawFields},
    },
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Json, route},
};

#[derive(Debug, Deserialize)]
struct ListQuery {
    taxonomy: Option<String>,
    page: Option<i64>,
    show_hidden: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSnippetsOutput {
    snippets: Vec<Snippet>,
    current_page: i64,
    total_pages: u64,
}

#[route(GET)]
async fn list(cx: &Cx) -> Result<ApiOutcome> {
    let result: Result<GetSnippetsOutput, ApiError> = async {
        let query =
            topcoat::router::parse_query_params::<ListQuery>(cx).map_err(|_| ApiError::ParseInt)?;
        let taxonomy = query.taxonomy.unwrap_or_default();
        let page = query.page.unwrap_or(0);
        if page < 0 {
            return Err(ApiError::ParseInt);
        }
        let user = session::viewer(cx).await.map_err(|_| ApiError::Database)?;
        let is_admin = session::is_admin(user);
        let visible_only = !(is_admin && query.show_hidden.unwrap_or(false));
        let mut db = session::db(cx);
        let snippets =
            Snippet::find_all_by_taxonomy(&mut db, visible_only, &taxonomy, page, 5).await?;
        let count = Snippet::count(&mut db, visible_only, &taxonomy).await?;
        Ok(GetSnippetsOutput {
            snippets,
            current_page: page,
            total_pages: count.div_ceil(5).max(1),
        })
    }
    .await;
    Ok(ApiOutcome::from_result(result))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSnippetOutput {
    snippet: Snippet,
}

#[route(GET "./{snippet_id}")]
async fn get(cx: &Cx) -> Result<ApiOutcome> {
    let result: Result<GetSnippetOutput, ApiError> = async {
        let id = path_snippet_id(cx)?;
        let user = session::viewer(cx).await.map_err(|_| ApiError::Database)?;
        let is_admin = session::is_admin(user);
        let mut db = session::db(cx);
        let snippet = Snippet::find_by_id(&mut db, id)
            .await?
            .ok_or(ApiError::NotFound("The resource was not found"))?;
        if snippet.hidden && !is_admin {
            return Err(ApiError::NotFound("The resource was not found"));
        }
        Ok(GetSnippetOutput { snippet })
    }
    .await;
    Ok(ApiOutcome::from_result(result))
}

fn path_snippet_id(cx: &Cx) -> Result<i32, ApiError> {
    let raw = topcoat::router::raw_path_params(cx).collect::<Vec<_>>();
    let (_, value) = raw.into_iter().last().ok_or(ApiError::ParseInt)?;
    value
        .as_str()
        .parse::<i32>()
        .map_err(|_| ApiError::ParseInt)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSnippetInput {
    taxonomy: String,
    hidden: bool,
    title: String,
    icon: String,
    shared_by: String,
    shared_on: Timestamp,
    summary: String,
    description: String,
    href: String,
}

impl From<CreateSnippetInput> for SnippetInput {
    fn from(input: CreateSnippetInput) -> Self {
        Self {
            taxonomy: input.taxonomy,
            hidden: input.hidden,
            title: input.title,
            icon: input.icon,
            shared_by: input.shared_by,
            shared_on: input.shared_on,
            summary: input.summary,
            description: input.description,
            href: input.href,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSnippetOutput {
    snippet: Snippet,
}

#[route(POST)]
async fn create(cx: &Cx, input: Option<Json<CreateSnippetInput>>) -> Result<ApiOutcome> {
    let result: Result<CreateSnippetOutput, ApiError> = async {
        let user = require_admin(cx).await?;
        let Some(Json(input)) = input else {
            return Err(ApiError::ParseInt);
        };
        validate_fields(
            &input.taxonomy,
            &input.title,
            &input.shared_by,
            &input.summary,
            &input.href,
            &input.icon,
        )?;
        let mut db = session::db(cx);
        let snippet = Snippet::create_snippet(&mut db, user.user.id, input.into()).await?;
        Ok(CreateSnippetOutput { snippet })
    }
    .await;
    Ok(ApiOutcome::from_result(result))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSnippetInput {
    taxonomy: String,
    hidden: bool,
    title: String,
    icon: String,
    shared_by: String,
    shared_on: Timestamp,
    summary: String,
    description: String,
    href: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSnippetOutput {}

#[route(PUT "./{snippet_id}")]
async fn update(cx: &Cx, input: Option<Json<UpdateSnippetInput>>) -> Result<ApiOutcome> {
    let result: Result<UpdateSnippetOutput, ApiError> = async {
        require_admin(cx).await?;
        let Some(Json(input)) = input else {
            return Err(ApiError::ParseInt);
        };
        validate_fields(
            &input.taxonomy,
            &input.title,
            &input.shared_by,
            &input.summary,
            &input.href,
            &input.icon,
        )?;
        let id = path_snippet_id(cx)?;
        let mut db = session::db(cx);
        let mut snippet = Snippet::find_by_id(&mut db, id)
            .await?
            .ok_or(ApiError::NotFound("The resource was not found"))?;
        snippet.taxonomy = input.taxonomy;
        snippet.hidden = input.hidden;
        snippet.title = input.title;
        snippet.icon = input.icon;
        snippet.shared_by = input.shared_by;
        snippet.shared_on = input.shared_on;
        snippet.summary = input.summary;
        snippet.description = input.description;
        snippet.href = input.href;
        snippet.save(&mut db).await?;
        Ok(UpdateSnippetOutput {})
    }
    .await;
    Ok(ApiOutcome::from_result(result))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSnippetOutput {}

#[route(DELETE "./{snippet_id}")]
async fn delete(cx: &Cx) -> Result<ApiOutcome> {
    let result: Result<DeleteSnippetOutput, ApiError> = async {
        require_admin(cx).await?;
        let id = path_snippet_id(cx)?;
        let mut db = session::db(cx);
        Snippet::find_by_id(&mut db, id)
            .await?
            .ok_or(ApiError::NotFound("The resource was not found"))?
            .remove(&mut db)
            .await?;
        Ok(DeleteSnippetOutput {})
    }
    .await;
    Ok(ApiOutcome::from_result(result))
}

async fn require_admin(cx: &Cx) -> Result<&crate::web::session::SessionUser, ApiError> {
    match session::viewer(cx).await {
        Ok(Some(user)) if user.is_admin() => Ok(user),
        Ok(Some(_)) => Err(ApiError::NotAdmin),
        Ok(None) => Err(ApiError::NotLoggedIn),
        Err(_) => Err(ApiError::Database),
    }
}

/// API payloads run the same URL and icon checks as the HTML forms. The old
/// endpoint accepted arbitrary strings, but a stored `javascript:` link is an
/// execution vector on every page, so invalid values are refused.
fn validate_fields(
    taxonomy: &str,
    title: &str,
    shared_by: &str,
    summary: &str,
    href: &str,
    icon: &str,
) -> Result<(), ApiError> {
    form::validate_text_fields(RawFields {
        taxonomy,
        title,
        shared_by,
        summary,
        href,
        icon,
    })
    .map(|_| ())
    .map_err(|_| ApiError::ParseInt)
}
