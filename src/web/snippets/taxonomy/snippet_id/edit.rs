//! `/snippets/{taxonomy}/{snippet_id}/edit`: the admin-only edit form.

use super::find_visible;
use crate::{
    models::Snippet,
    web::{
        session,
        snippets::{SnippetForm, SnippetFormValues, ValidatedSnippet, edit_snippet_href, form},
    },
};
#[allow(unused_imports)]
use topcoat::router::error::bad_request;
use topcoat::{
    Result,
    context::Cx,
    metadata::Metadata,
    router::{StatusCode, content::Form, error::see_other, page, query_params},
    view::{View, view},
};

#[query_params(error = bad_request)]
struct EditQuery {
    saved: Option<String>,
}

#[page(with(Metadata::new().title("Edit snippet")))]
async fn edit_form(cx: &Cx) -> Result<impl View> {
    session::require_admin(cx).await?;
    let snippet = find_visible(cx).await?;
    let values = SnippetFormValues::from_snippet(&snippet);
    let action = self_action(cx);
    let saved = query_params::<EditQuery>(cx)
        .map(|query| query.saved.as_deref() == Some("1"))
        .unwrap_or(false);
    let form = SnippetForm {
        heading: "Edit snippet".to_owned(),
        taxonomy: snippet.taxonomy.clone(),
        values,
        errors: Vec::new(),
        action,
        submit_label: "Save".to_owned(),
        saved,
    };
    Ok(view! { (form::render(cx, &form)) })
}

#[page(POST, with(Metadata::new().title("Edit snippet")))]
async fn save(cx: &Cx, input: Option<Form<SnippetFormValues>>) -> Result<impl View> {
    session::require_admin(cx).await?;
    let Some(Form(values)) = input else {
        return Err(topcoat::router::error::bad_request("the form body is required").into());
    };
    let mut snippet = find_visible(cx).await?;
    match form::validate(&snippet.taxonomy, &values) {
        Err(errors) => {
            let action = self_action(cx);
            let form = SnippetForm {
                heading: "Edit snippet".to_owned(),
                taxonomy: snippet.taxonomy.clone(),
                values,
                errors,
                action,
                submit_label: "Save".to_owned(),
                saved: false,
            };
            Ok(view! {
                (StatusCode::UNPROCESSABLE_ENTITY)
                (form::render(cx, &form))
            })
        }
        Ok(validated) => {
            apply(&mut snippet, validated);
            let mut db = session::db(cx);
            snippet.save(&mut db).await?;
            Err(see_other(format!(
                "{}?saved=1",
                edit_snippet_href(&snippet.taxonomy, snippet.id)
            ))
            .into())
        }
    }
}

fn apply(snippet: &mut Snippet, validated: ValidatedSnippet) {
    snippet.taxonomy = validated.taxonomy;
    snippet.hidden = validated.hidden;
    snippet.title = validated.title;
    snippet.icon = validated.icon;
    snippet.shared_by = validated.shared_by;
    snippet.shared_on = validated.shared_on;
    snippet.summary = validated.summary;
    snippet.description = validated.description;
    snippet.href = validated.href;
}

fn self_action(cx: &Cx) -> String {
    topcoat::router::request::original_uri(cx).path().to_owned()
}
