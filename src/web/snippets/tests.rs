use super::*;

fn page(taxonomy: &str, current: i64, total: u64) -> SnippetPage {
    SnippetPage {
        taxonomy: taxonomy.into(),
        snippets: Vec::new(),
        current_page: current,
        total_pages: total,
        show_hidden: false,
        is_admin: false,
    }
}

#[test]
fn pagination_bounds_are_zero_based_and_correct_at_every_edge() {
    let first = page("links", 0, 1);
    assert_eq!(first.previous_page(), None);
    assert_eq!(first.next_page(), None);
    assert_eq!(first.pager_range(), vec![0]);

    let middle = page("links", 2, 5);
    assert_eq!(middle.previous_page(), Some(1));
    assert_eq!(middle.next_page(), Some(3));
    assert_eq!(middle.pager_range(), (0..=4).collect::<Vec<_>>());

    let first_of_many = page("links", 0, 3);
    assert_eq!(first_of_many.previous_page(), None);
    assert_eq!(first_of_many.next_page(), Some(1));

    let last = page("links", 2, 3);
    assert_eq!(last.next_page(), None);
    assert_eq!(last.previous_page(), Some(1));
    assert_eq!(last.pager_range(), vec![0, 1, 2]);
}

#[test]
fn pager_range_caps_at_eleven_pages_and_stays_in_bounds() {
    let far = page("links", 20, 41);
    assert_eq!(far.pager_range(), (15..=25).collect::<Vec<_>>());
    assert_eq!(far.next_page(), Some(21));
    let end = page("links", 40, 41);
    assert_eq!(end.pager_range(), (35..=40).collect::<Vec<_>>());
}

#[test]
fn empty_lists_still_have_one_page() {
    let empty = page("links", 0, 1);
    assert!(empty.is_empty());
    assert_eq!(empty.total_pages, 1);
}

#[test]
fn urls_preserve_paths_and_visibility_flag() {
    assert_eq!(
        snippets_page_href("links", 0, false),
        "/snippets/links/page/0"
    );
    assert_eq!(
        snippets_page_href("udevgames", 2, true),
        "/snippets/udevgames/page/2?showHidden=true"
    );
    assert_eq!(snippet_href("links", 7), "/snippets/links/7");
    assert_eq!(new_snippet_href("links"), "/snippets/links/new");
    assert_eq!(edit_snippet_href("links", 7), "/snippets/links/7/edit");
}

#[test]
fn unsafe_or_unknown_links_never_become_hrefs() {
    assert_eq!(safe_href("https://example.com/a"), "https://example.com/a");
    assert_eq!(safe_href("HTTP://example.com"), "HTTP://example.com");
    assert_eq!(safe_href("javascript:alert(1)"), "#");
    assert_eq!(safe_href("data:text/html,x"), "#");
    assert_eq!(safe_href("//example.com"), "#");
    assert_eq!(safe_href("https://example.com/a b"), "#");
    assert_eq!(safe_href(""), "#");
}
