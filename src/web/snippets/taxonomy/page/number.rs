//! `{page}`: a zero-based, non-negative integer page index.

use super::super::taxonomy as taxonomy_name;
use crate::web::snippets::{self, ListMode};
use topcoat::{
    Result,
    context::Cx,
    metadata::Metadata,
    router::{error::bad_request, module_param, page, query_params},
    view::{View, view},
};

module_param!(pub page: i64 else bad_request);

#[query_params(error = bad_request)]
struct ListQuery {
    #[serde(rename = "showHidden")]
    show_hidden: Option<String>,
}

#[page(
    with(Metadata::from_fn(
        async |cx| Ok(Metadata::new().title(format!("Snippets: {}", taxonomy_name(cx)))),
    ))
)]
async fn list(cx: &Cx) -> Result<impl View> {
    let taxonomy = taxonomy_name(cx).to_owned();
    let number = *page(cx)?;
    if number < 0 {
        return Err(bad_request("page indexes start at zero").into());
    }
    let query = query_params::<ListQuery>(cx)?;
    let show_hidden = query.show_hidden.as_deref() == Some("true");
    let list = snippets::load_page(cx, &taxonomy, number, show_hidden).await?;
    Ok(view! {
        (snippets::list_heading(cx, &list.taxonomy))
        (snippets::list(cx, &list, ListMode::Pager))
    })
}
