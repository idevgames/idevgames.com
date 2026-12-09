use crate::{
    application_context::ApplicationContext,
    helpers::{admin_only::AdminOnly, maybe_user::MaybeUser},
};
use idevgames::models::{ModelError, Snippet, snippets::SnippetInput};
use jiff::Timestamp;
use rocket::{State, delete, get, post, put, serde::json::Json};
use serde::{Deserialize, Serialize};
use toasty::Db;

#[get("/snippets?<taxonomy>&<page>&<show_hidden>")]
pub async fn get_snippets(
    user: MaybeUser,
    ctxt: &State<ApplicationContext>,
    taxonomy: &str,
    page: i32,
    show_hidden: bool,
) -> Result<Json<GetSnippetsOutput>, super::HandlerError> {
    let visible_only = !(user.is_admin() && show_hidden);
    Ok(Json(
        GetSnippetsOutput::new(&ctxt.db, page, 5, taxonomy, visible_only).await?,
    ))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSnippetsOutput {
    snippets: Vec<Snippet>,
    current_page: i32,
    total_pages: u64,
}

impl GetSnippetsOutput {
    pub async fn new(
        db: &Db,
        page: i32,
        page_size: i32,
        taxonomy: &str,
        visible_only: bool,
    ) -> Result<Self, ModelError> {
        let mut db = db.clone();
        let snippets = Snippet::find_all_by_taxonomy(
            &mut db,
            visible_only,
            taxonomy,
            page.into(),
            page_size.into(),
        )
        .await?;
        let count = Snippet::count(&mut db, visible_only, taxonomy).await?;
        let page_size = u64::try_from(page_size.max(1)).expect("positive page size fits u64");
        let total_pages = count.div_ceil(page_size).max(1);
        Ok(Self {
            snippets,
            current_page: page,
            total_pages,
        })
    }
}

#[get("/snippets/<snippet_id>")]
pub async fn get_snippet(
    user: MaybeUser,
    ctxt: &State<ApplicationContext>,
    snippet_id: i32,
) -> Result<Json<GetSnippetOutput>, super::HandlerError> {
    let mut db = ctxt.db.clone();
    let snippet = Snippet::find_by_id(&mut db, snippet_id)
        .await?
        .ok_or(super::HandlerError::NotFound)?;
    if snippet.hidden && !user.is_admin() {
        Err(super::HandlerError::NotFound)
    } else {
        Ok(Json(GetSnippetOutput { snippet }))
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetSnippetOutput {
    snippet: Snippet,
}

#[post("/snippets", data = "<input>")]
pub async fn create_snippet(
    user: AdminOnly,
    ctxt: &State<ApplicationContext>,
    input: Json<CreateSnippetInput>,
) -> Result<Json<CreateSnippetOutput>, super::HandlerError> {
    let mut db = ctxt.db.clone();
    let snippet = Snippet::create_snippet(&mut db, user.user.0.id, input.0.into()).await?;
    Ok(Json(CreateSnippetOutput { snippet }))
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

#[put("/snippets/<snippet_id>", data = "<input>")]
pub async fn update_snippet(
    _user: AdminOnly,
    ctxt: &State<ApplicationContext>,
    snippet_id: i32,
    input: Json<UpdateSnippetInput>,
) -> Result<Json<UpdateSnippetOutput>, super::HandlerError> {
    let mut db = ctxt.db.clone();
    let mut snippet = Snippet::find_by_id(&mut db, snippet_id)
        .await?
        .ok_or(super::HandlerError::NotFound)?;
    let input = input.0;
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
    Ok(Json(UpdateSnippetOutput {}))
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

#[delete("/snippets/<snippet_id>")]
pub async fn delete_snippet(
    _user: AdminOnly,
    ctxt: &State<ApplicationContext>,
    snippet_id: i32,
) -> Result<Json<DeleteSnippetOutput>, super::HandlerError> {
    let mut db = ctxt.db.clone();
    Snippet::find_by_id(&mut db, snippet_id)
        .await?
        .ok_or(super::HandlerError::NotFound)?
        .remove(&mut db)
        .await?;
    Ok(Json(DeleteSnippetOutput {}))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSnippetOutput {}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    #[test]
    fn javascript_timestamps_deserialize_at_the_dto_boundary() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct TestStruct {
            js_date: Timestamp,
        }

        let input = r#"{"jsDate":"2021-01-23T00:00:00.000Z"}"#;
        let deserialized: TestStruct = rocket::serde::json::from_str(input).unwrap();
        assert_eq!(
            deserialized.js_date,
            "2021-01-23T00:00:00Z".parse().unwrap()
        );
    }
}
