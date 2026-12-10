//! Snippet lists, pagination, permalinks, and the admin forms.
//!
//! Every page reads the same domain operations as the compatibility API, so
//! visibility rules cannot drift between HTML and JSON.

pub mod form;
pub mod taxonomy;

use crate::{
    models::Snippet,
    web::{dates, icons, session, styles},
};
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use topcoat::{
    Result,
    context::Cx,
    view::{ViewExt, view},
};

pub use form::{FieldError, SnippetForm, SnippetFormValues, ValidatedSnippet};

/// How many records one page of a list holds.
pub const PAGE_SIZE: i64 = 5;

/// A server-loaded page of a taxonomy list.
pub struct SnippetPage {
    pub taxonomy: String,
    pub snippets: Vec<Snippet>,
    pub current_page: i64,
    /// Always at least 1, even when the list is empty.
    pub total_pages: u64,
    pub show_hidden: bool,
    pub is_admin: bool,
}

impl SnippetPage {
    pub fn is_empty(&self) -> bool {
        self.snippets.is_empty()
    }

    pub fn previous_page(&self) -> Option<i64> {
        (self.current_page > 0).then(|| self.current_page - 1)
    }

    pub fn next_page(&self) -> Option<i64> {
        let last = i64::try_from(self.total_pages.saturating_sub(1)).unwrap_or(i64::MAX);
        (self.current_page < last).then(|| self.current_page + 1)
    }

    /// The zero-based pages shown in the pager, at most five on each side of
    /// the current page and never out of bounds.
    pub fn pager_range(&self) -> Vec<i64> {
        let last = i64::try_from(self.total_pages.saturating_sub(1)).unwrap_or(i64::MAX);
        let lower = (self.current_page - 5).clamp(0, last);
        let upper = (self.current_page + 5).clamp(0, last);
        (lower..=upper).collect()
    }
}

/// Loads one page of a taxonomy list, honoring admin visibility.
pub async fn load_page(
    cx: &Cx,
    taxonomy: &str,
    page: i64,
    show_hidden_requested: bool,
) -> Result<SnippetPage> {
    let user = session::viewer(cx).await?;
    let is_admin = session::is_admin(user);
    let show_hidden = is_admin && show_hidden_requested;
    let mut db = session::db(cx);
    let snippets =
        Snippet::find_all_by_taxonomy(&mut db, !show_hidden, taxonomy, page, PAGE_SIZE).await?;
    let count = Snippet::count(&mut db, !show_hidden, taxonomy).await?;
    let page_size = u64::try_from(PAGE_SIZE).expect("positive page size fits u64");
    Ok(SnippetPage {
        taxonomy: taxonomy.to_owned(),
        snippets,
        current_page: page,
        total_pages: count.div_ceil(page_size).max(1),
        show_hidden,
        is_admin,
    })
}

/// What a list ends with: a pager, or the homepage's More/New row.
#[derive(Clone, Copy)]
pub enum ListMode {
    Pager,
    More { admin: bool },
}

/// The `<ul>` of compact snippets plus its footer controls.
pub fn list<'a>(cx: &'a Cx, page: &'a SnippetPage, mode: ListMode) -> topcoat::view::BoxView<'a> {
    view! {
        <ul class="list-none">
            for snippet in &page.snippets {
                (compact(cx, snippet, page.is_admin))
            }
        </ul>
        if page.is_empty() {
            <p class=(styles::MUTED)>"Nothing here yet."</p>
        }
        match mode {
            ListMode::Pager => (pager(cx, page)),
            ListMode::More { admin } => (more_row(cx, page, admin)),
        }
    }
    .boxed()
}

/// The homepage footer row: an admin "New" link, then "More" at page zero.
pub fn more_row<'a>(cx: &'a Cx, page: &'a SnippetPage, admin: bool) -> topcoat::view::BoxView<'a> {
    let more = snippets_page_href(&page.taxonomy, 0, page.show_hidden);
    let new = new_snippet_href(&page.taxonomy);
    view! {
        <p class="mt-3 flex items-center gap-2">
            if admin {
                <a class=(styles::LINK) href=(new)>"New"</a>
                <span aria-hidden="true">"·"</span>
            }
            <a class=(styles::LINK) href=(more)>"More →"</a>
        </p>
    }
    .boxed()
}

/// First/middle/last pagination. Boundaries and the current page are rendered
/// as non-links, with `aria-current` on the current one.
pub fn pager<'a>(cx: &'a Cx, page: &'a SnippetPage) -> topcoat::view::BoxView<'a> {
    let previous = page.previous_page().map(|number| {
        (
            number,
            snippets_page_href(&page.taxonomy, number, page.show_hidden),
        )
    });
    let next = page.next_page().map(|number| {
        (
            number,
            snippets_page_href(&page.taxonomy, number, page.show_hidden),
        )
    });
    let range = page
        .pager_range()
        .into_iter()
        .map(|number| {
            (
                number,
                snippets_page_href(&page.taxonomy, number, page.show_hidden),
            )
        })
        .collect::<Vec<_>>();
    let current = page.current_page;
    view! {
        <nav aria-label="Pagination" class="mt-3">
            <ul class="flex flex-wrap items-center justify-center gap-1">
                <li>
                    if let Some((_, href)) = previous {
                        <a class=(styles::PAGER_LINK) href=(href) rel="prev">
                            "Previous"
                        </a>
                    } else {
                        <span class=(styles::PAGER_DISABLED) aria-disabled="true">
                            "Previous"
                        </span>
                    }
                </li>
                for (number, href) in range {
                    <li>
                        if number == current {
                            <span class=(styles::PAGER_CURRENT) aria-current="page">
                                (number + 1)
                            </span>
                        } else {
                            <a class=(styles::PAGER_LINK) href=(href)>(number + 1)</a>
                        }
                    </li>
                }
                <li>
                    if let Some((_, href)) = next {
                        <a class=(styles::PAGER_LINK) href=(href) rel="next">"Next"</a>
                    } else {
                        <span class=(styles::PAGER_DISABLED) aria-disabled="true">
                            "Next"
                        </span>
                    }
                </li>
            </ul>
        </nav>
    }
    .boxed()
}

/// One compact snippet: icon, sharer and date, external title, summary,
/// permalink, and an admin-only edit link.
pub fn compact<'a>(cx: &'a Cx, snippet: &'a Snippet, is_admin: bool) -> topcoat::view::BoxView<'a> {
    let icon = icons::asset_for(&snippet.icon);
    let permalink = snippet_href(&snippet.taxonomy, snippet.id);
    let edit = edit_snippet_href(&snippet.taxonomy, snippet.id);
    let date = dates::form_value(snippet.shared_on);
    view! {
        <li class=(styles::LIST_ITEM)>
            <img src=(icon) class=(styles::ICON) alt="" width="24" height="24">
            <p class="min-w-0">
                <span class="font-semibold">
                    (&snippet.shared_by)
                    " shared on "
                    (date)
                    ": "
                </span>
                <a class=(styles::LINK) href=(safe_href(&snippet.href))>
                    (&snippet.title)
                </a>
                " "
                (&snippet.summary)
                " "
                if is_admin {
                    <span>"·"</span>
                    <a class=(styles::LINK) href=(edit)>"Edit"</a>
                    " "
                }
                <a
                    class="text-muted no-underline hover:underline"
                    href=(permalink)
                    aria-label=(format!("Permalink to {}", snippet.title))
                >
                    "#"
                </a>
            </p>
        </li>
    }
    .boxed()
}

/// A stored value is emitted only when it is an absolute HTTP(S) URL; legacy
/// rows with anything else (including `javascript:`) render inert text instead
/// of an executable link.
pub fn safe_href(value: &str) -> &str {
    let trimmed = value.trim();
    let lower = trimmed.get(..8).map(str::to_ascii_lowercase);
    let http = trimmed
        .get(..7)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"));
    let https = lower.as_deref() == Some("https://");
    if (http || https) && !trimmed.chars().any(char::is_whitespace) {
        trimmed
    } else {
        "#"
    }
}

/// `/snippets/{taxonomy}/page/{page}` with the admin visibility flag carried
/// along as `showHidden=true`, as the browser URLs always have.
pub fn snippets_page_href(taxonomy: &str, page: i64, show_hidden: bool) -> String {
    let base = format!(
        "/snippets/{}/page/{}",
        utf8_percent_encode(taxonomy, PATH_SEGMENT),
        page
    );
    if show_hidden {
        format!("{base}?showHidden=true")
    } else {
        base
    }
}

/// `/snippets/{taxonomy}/{id}`
pub fn snippet_href(taxonomy: &str, id: i32) -> String {
    format!(
        "/snippets/{}/{}",
        utf8_percent_encode(taxonomy, PATH_SEGMENT),
        id
    )
}

/// `/snippets/{taxonomy}/new`
pub fn new_snippet_href(taxonomy: &str) -> String {
    format!(
        "/snippets/{}/new",
        utf8_percent_encode(taxonomy, PATH_SEGMENT)
    )
}

/// `/snippets/{taxonomy}/{id}/edit`
pub fn edit_snippet_href(taxonomy: &str, id: i32) -> String {
    format!("{}/edit", snippet_href(taxonomy, id))
}

const PATH_SEGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'/')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}')
    .add(b'\\');

/// The taxonomy list page heading.
pub fn list_heading<'a>(cx: &'a Cx, taxonomy: &'a str) -> topcoat::view::BoxView<'a> {
    view! {
        <h1 class=(styles::H1)>
            "Snippets: "
            (taxonomy)
        </h1>
    }
    .boxed()
}

#[cfg(test)]
mod tests;
