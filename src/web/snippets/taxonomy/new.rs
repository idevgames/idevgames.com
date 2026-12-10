//! `/snippets/{taxonomy}/new`: the admin-only create form.

use super::taxonomy as current_taxonomy;
use crate::{
    models::{Snippet, snippets::SnippetInput},
    web::{
        session,
        snippets::{SnippetForm, SnippetFormValues, edit_snippet_href, form},
    },
};
use topcoat::{
    Result,
    context::Cx,
    metadata::Metadata,
    router::{StatusCode, content::Form, error::see_other, page},
    view::{View, view},
};

#[page(with(Metadata::new().title("New snippet")))]
async fn new_form(cx: &Cx) -> Result<impl View> {
    session::require_admin(cx).await?;
    let taxonomy = current_taxonomy(cx);
    let values = SnippetFormValues::blank();
    let action = self_action(cx);
    let form = SnippetForm {
        heading: "New snippet".to_owned(),
        taxonomy: taxonomy.to_owned(),
        values,
        errors: Vec::new(),
        action,
        submit_label: "Create".to_owned(),
        saved: false,
    };
    Ok(view! { (form::render(cx, &form)) })
}

#[page(POST, with(Metadata::new().title("New snippet")))]
async fn create(cx: &Cx, input: Option<Form<SnippetFormValues>>) -> Result<impl View> {
    // Authorization runs before the submitted values are considered, so a
    // non-admin cannot probe the form at all.
    let user = session::require_admin(cx).await?;
    let Some(Form(values)) = input else {
        return Err(topcoat::router::error::bad_request("the form body is required").into());
    };
    let taxonomy = current_taxonomy(cx);
    match form::validate(taxonomy, &values) {
        Err(errors) => {
            let action = self_action(cx);
            let form = SnippetForm {
                heading: "New snippet".to_owned(),
                taxonomy: taxonomy.to_owned(),
                values,
                errors,
                action,
                submit_label: "Create".to_owned(),
                saved: false,
            };
            Ok(view! {
                (StatusCode::UNPROCESSABLE_ENTITY)
                (form::render(cx, &form))
            })
        }
        Ok(validated) => {
            let mut db = session::db(cx);
            let snippet = Snippet::create_snippet(
                &mut db,
                user.user.id,
                SnippetInput {
                    taxonomy: validated.taxonomy,
                    hidden: validated.hidden,
                    title: validated.title,
                    icon: validated.icon,
                    shared_by: validated.shared_by,
                    shared_on: validated.shared_on,
                    summary: validated.summary,
                    description: validated.description,
                    href: validated.href,
                },
            )
            .await?;
            Err(see_other(edit_snippet_href(&snippet.taxonomy, snippet.id)).into())
        }
    }
}

/// The form posts back to the path that served it, so the action follows the
/// taxonomy in the URL without rebuilding it.
fn self_action(cx: &Cx) -> String {
    topcoat::router::request::original_uri(cx).path().to_owned()
}
