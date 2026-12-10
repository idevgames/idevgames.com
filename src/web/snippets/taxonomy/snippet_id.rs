//! `{snippet_id}`: a compact permalink, with an admin edit link.

pub mod edit;

use crate::{
    models::Snippet,
    web::{
        session,
        snippets::{self, compact, edit_snippet_href},
        styles,
    },
};
use topcoat::{
    Result,
    context::Cx,
    metadata::Metadata,
    router::{error::not_found, module_param, page},
    view::{View, view},
};

module_param!(pub snippet_id: i32 else bad_request);

/// Finds a snippet by id, treating a hidden record as missing for anyone but an
/// admin. The taxonomy is not an authorization boundary, matching the previous
/// client's ID-based lookup.
pub async fn find_visible(cx: &Cx) -> Result<Snippet> {
    let id = *snippet_id(cx)?;
    let user = session::viewer(cx).await?;
    let is_admin = session::is_admin(user);
    let mut db = session::db(cx);
    let Some(snippet) = Snippet::find_by_id(&mut db, id).await? else {
        return Err(not_found().into());
    };
    if snippet.hidden && !is_admin {
        return Err(not_found().into());
    }
    Ok(snippet)
}

#[page(
    with(Metadata::from_fn(
        async |cx| {
            // The page reports lookup errors through the layout's boundary; the head
            // falls back to the site title so that error can still be rendered.
            let title = match find_visible(cx).await {
                Ok(snippet) => snippet.title,
                Err(_) => "Snippet".to_owned(),
            };
            Ok(Metadata::new().title(title))
        },
    ))
)]
async fn permalink(cx: &Cx) -> Result<impl View> {
    let snippet = find_visible(cx).await?;
    let user = session::viewer(cx).await?;
    let is_admin = session::is_admin(user);
    let list = snippets::snippets_page_href(&snippet.taxonomy, 0, false);
    Ok(view! {
        <nav class=(styles::MUTED) aria-label="Breadcrumb">
            <a class=(styles::LINK) href="/">"Home"</a>
            " / "
            <a class=(styles::LINK) href=(list)>(&snippet.taxonomy)</a>
        </nav>
        <h1 class=(styles::H1)>(&snippet.title)</h1>
        <ul class="mt-2">(compact(cx, &snippet, is_admin))</ul>
        if is_admin {
            <p class="mt-3">
                <a
                    class=(styles::LINK)
                    href=(edit_snippet_href(&snippet.taxonomy, snippet.id))
                >
                    "Edit this snippet"
                </a>
            </p>
        }
    })
}
