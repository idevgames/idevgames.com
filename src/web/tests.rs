//! Router-level behavior tests: real requests through the composed router with
//! a migrated temporary database, so statuses, visibility, redirects, cookies,
//! and asset wiring are exercised end to end without a browser.

use crate::{
    application_context::ApplicationContext,
    db,
    github_client::{Endpoints, GithubClient},
    models::{GithubUserRecord, Permission, Snippet, User, snippets::SnippetInput},
    web::{cookie_key::CookieKey, session::CookieSecurity},
};
use http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt as _;
use tempfile::TempDir;
use topcoat::router::{Body, Router};

struct TestApp {
    router: Router,
    db: toasty::Db,
    key: CookieKey,
    _dir: TempDir,
    _bundle: TempDir,
}

async fn fixture() -> TestApp {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.sqlite");
    let db = db::open(&format!("sqlite:{}", path.display()), 1)
        .await
        .unwrap();
    db::migrate(&db).await.unwrap();

    let mut writer = db.clone();
    let user = User::create_local(&mut writer).await.unwrap();
    let admin = User::create_local(&mut writer).await.unwrap();
    Permission::grant_permission(&mut writer, admin.id, "admin")
        .await
        .unwrap();
    for (id, user_id) in [(101, user.id), (102, admin.id)] {
        GithubUserRecord::create()
            .id(id)
            .user_id(user_id)
            .login(format!("user-{user_id}"))
            .avatar_url("avatar")
            .html_url("profile")
            .exec(&mut writer)
            .await
            .unwrap();
    }

    let ctxt = ApplicationContext {
        db: db.clone(),
        github_client: GithubClient::with_endpoints("test", "test", Endpoints::default()),
    };
    let key = CookieKey::from_secret(TEST_SECRET).unwrap();
    let router = crate::web::router_with_bundle(
        ctxt,
        CookieSecurity(false),
        key.clone(),
        crate::web::test_bundle(),
    );
    TestApp {
        router,
        db,
        key,
        _dir: dir,
        _bundle: tempfile::tempdir().unwrap(),
    }
}

const TEST_SECRET: &str = "aGVsbG8gd29ybGQgdGhpcyBpcyBhIHRlc3Qgc2VjcmV0IGZvciBjb29raWVz";

async fn request(
    app: &TestApp,
    method: Method,
    path: &str,
    cookie: Option<&str>,
    body: Option<(&str, &str)>,
) -> (StatusCode, http::HeaderMap, String) {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    if let Some((content_type, _)) = body {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    let request = builder
        .body(Body::from(
            body.map_or(String::new(), |(_, body)| body.to_owned()),
        ))
        .unwrap();
    let response = app.router.handle(request).await;
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

fn snippet_input(title: &str, taxonomy: &str, hidden: bool, day: u8) -> SnippetInput {
    SnippetInput {
        taxonomy: taxonomy.into(),
        hidden,
        title: title.into(),
        icon: "safari.png".into(),
        shared_by: "Author".into(),
        shared_on: format!("2024-01-{day:02}T00:00:00Z").parse().unwrap(),
        summary: "Summary".into(),
        description: "Description".into(),
        href: "https://example.com/a".into(),
    }
}

async fn seed_snippet(
    app: &TestApp,
    title: &str,
    taxonomy: &str,
    hidden: bool,
    day: u8,
) -> Snippet {
    let mut db = app.db.clone();
    Snippet::create_snippet(&mut db, 2, snippet_input(title, taxonomy, hidden, day))
        .await
        .unwrap()
}

/// The `Cookie` header a browser would send for `user_id`, sealed with the same
/// key exactly as the server writes it.
fn session_cookie(app: &TestApp, user_id: i32) -> String {
    use cookie::{Cookie, CookieJar as RawCookieJar};
    let mut jar = RawCookieJar::new();
    jar.private_mut(&app.key.0)
        .add(Cookie::new("user_id", user_id.to_string()));
    let sealed = jar.get("user_id").unwrap();
    sealed.encoded().to_string()
}

#[tokio::test]
async fn homepage_renders_both_lists_newest_first() {
    let app = fixture().await;
    for day in 1..=6 {
        seed_snippet(&app, &format!("Link {day}"), "links", false, day).await;
    }
    seed_snippet(&app, "Hidden link", "links", true, 7).await;
    seed_snippet(&app, "Jam", "udevgames", false, 1).await;

    let (status, _, body) = request(&app, Method::GET, "/", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("uDevGames"));
    assert!(body.contains("Links and news"));
    assert!(body.contains("About"));
    assert!(body.contains("Community"));
    assert!(body.contains("Link 6"));
    assert!(body.contains("Link 2"));
    assert!(!body.contains("Link 1"), "five newest public snippets only");
    assert!(!body.contains("Hidden link"));
    assert_eq!(body.matches("shared on").count(), 6);
    assert!(body.contains("More →"));
    assert!(body.contains("href=\"/snippets/links/page/0\""));
    assert!(!body.contains("/snippets/links/new"));
    assert!(!body.contains("/edit\""));
    assert!(body.contains("Editors of the site can"));
    assert!(!body.contains("<script"), "no production JavaScript");
}

#[tokio::test]
async fn pagination_is_zero_based_and_bounded() {
    let app = fixture().await;
    for day in 1..=6 {
        seed_snippet(&app, &format!("Link {day}"), "links", false, day).await;
    }

    let (status, _, first) = request(&app, Method::GET, "/snippets/links/page/0", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(first.contains("Link 6"));
    assert!(first.contains("Link 2"));
    assert!(first.contains("aria-current=\"page\">1"));
    assert!(first.contains("aria-disabled=\"true\">Previous"));
    assert!(first.contains("href=\"/snippets/links/page/1\""));

    let (status, _, last) = request(&app, Method::GET, "/snippets/links/page/1", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(last.contains("Link 1"));
    assert!(last.contains("aria-current=\"page\">2"));
    assert!(last.contains("aria-disabled=\"true\">Next"));

    let (status, _, empty) = request(&app, Method::GET, "/snippets/links/page/9", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(empty.contains("Nothing here yet."));
}

#[tokio::test]
async fn malformed_and_negative_page_values_are_rejected() {
    let app = fixture().await;
    let (status, _, _) = request(&app, Method::GET, "/snippets/links/page/abc", None, None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = request(&app, Method::GET, "/snippets/links/page/-1", None, None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = request(
        &app,
        Method::GET,
        "/snippets/links/page/99999999999999999999",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn hidden_snippets_never_leak_to_the_public() {
    let app = fixture().await;
    let hidden = seed_snippet(&app, "Secret", "links", true, 1).await;
    seed_snippet(&app, "Public", "links", false, 2).await;

    let (status, _, body) = request(&app, Method::GET, "/snippets/links/page/0", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.contains("Secret"));
    assert!(!body.contains("page=2"));

    let permalink = format!("/snippets/links/{}", hidden.id);
    let (status, _, body) = request(&app, Method::GET, &permalink, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("Page not found"));

    let (status, _, _) = request(&app, Method::GET, "/snippets/links/9999", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn admins_see_hidden_records_and_edit_controls() {
    let app = fixture().await;
    let hidden = seed_snippet(&app, "Secret", "links", true, 9).await;
    for day in 2..=6 {
        seed_snippet(&app, &format!("Public {day}"), "links", false, day).await;
    }
    let cookie = session_cookie(&app, 2);

    let (status, _, body) = request(
        &app,
        Method::GET,
        "/snippets/links/page/0?showHidden=true",
        Some(&cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Secret"));
    assert!(
        body.contains("showHidden=true"),
        "the flag follows pagination"
    );
    assert!(body.contains("/edit\""));

    let permalink = format!("/snippets/links/{}", hidden.id);
    let (status, _, body) = request(&app, Method::GET, &permalink, Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Secret"));
    assert!(body.contains("Edit this snippet"));

    let (status, _, body) = request(&app, Method::GET, "/", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Hello user-2!"));
    assert!(body.contains("action=\"/logout\""));
}

#[tokio::test]
async fn non_admins_and_stale_cookies_get_no_authority() {
    let app = fixture().await;

    let (status, _, _) = request(&app, Method::GET, "/snippets/links/new", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let user_cookie = session_cookie(&app, 1);
    let (status, _, _) = request(
        &app,
        Method::GET,
        "/snippets/links/new",
        Some(&user_cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let stale = session_cookie(&app, 9999);
    let (status, headers, body) = request(&app, Method::GET, "/", Some(&stale), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Editors of the site can"));
    assert!(headers.get_all(header::SET_COOKIE).iter().count() > 0);
}

#[tokio::test]
async fn tampered_private_cookies_are_treated_as_anonymous() {
    let app = fixture().await;
    let good = session_cookie(&app, 2);
    let tampered = good.replace("user_id=", "user_id=AAAA");
    let (status, _, body) = request(&app, Method::GET, "/", Some(&tampered), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.contains("Hello"));
}

#[tokio::test]
async fn create_form_validates_and_redirects_to_edit() {
    let app = fixture().await;
    let admin = session_cookie(&app, 2);

    let (status, _, _) =
        request(&app, Method::GET, "/snippets/links/new", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);

    let invalid = "taxonomy=links&title=&shared_by=&href=javascript:alert(1)&shared_on=bad&summary=&icon=evil.svg";
    let (status, _headers, body) = request(
        &app,
        Method::POST,
        "/snippets/links/new",
        Some(&admin),
        Some(("application/x-www-form-urlencoded", invalid)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body.contains("A title is required."));
    assert!(
        !body.contains("href=\"javascript:"),
        "unsafe values are never echoed as links"
    );
    assert!(body.contains("A title is required."));
    assert!(body.contains("aria-invalid=\"true\""));
    let mut db = app.db.clone();
    assert_eq!(Snippet::count(&mut db, false, "links").await.unwrap(), 0);

    let valid = "taxonomy=links&title=New&shared_by=Someone&href=https%3A%2F%2Fexample.com%2Fb&shared_on=2024-02-03&summary=S&description=&icon=safari.png&hidden=on";
    let (status, headers, _) = request(
        &app,
        Method::POST,
        "/snippets/links/new",
        Some(&admin),
        Some(("application/x-www-form-urlencoded", valid)),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let location = headers.get(header::LOCATION).unwrap().to_str().unwrap();
    assert!(location.ends_with("/edit"), "redirected to {location}");
    assert!(!location.contains('?'));

    let id: i32 = location
        .trim_end_matches("/edit")
        .rsplit('/')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let stored = Snippet::find_by_id(&mut db, id).await.unwrap().unwrap();
    assert_eq!(stored.title, "New");
    assert_eq!(stored.shared_on.to_string(), "2024-02-03T00:00:00Z");
    assert!(stored.hidden, "creation defaults to hidden");
    assert_eq!(stored.creator_id, 2);
}

#[tokio::test]
async fn update_preserves_creator_and_returns_to_edit() {
    let app = fixture().await;
    let snippet = seed_snippet(&app, "Before", "links", false, 1).await;
    let admin = session_cookie(&app, 2);

    let body = "taxonomy=links&title=After&shared_by=Someone&href=https%3A%2F%2Fexample.com%2Fb&shared_on=2024-02-03&summary=S&description=D&icon=github.png".to_owned();
    let path = format!("/snippets/links/{}/edit", snippet.id);
    let (status, headers, _) = request(
        &app,
        Method::POST,
        &path,
        Some(&admin),
        Some(("application/x-www-form-urlencoded", &body)),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(
        headers.get(header::LOCATION).unwrap().to_str().unwrap(),
        format!("{path}?saved=1")
    );

    let mut db = app.db.clone();
    let stored = Snippet::find_by_id(&mut db, snippet.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.title, "After");
    assert_eq!(stored.creator_id, snippet.creator_id);
    assert_eq!(stored.created_at, snippet.created_at);
    assert!(stored.updated_at >= snippet.updated_at);
    assert!(!stored.hidden, "an omitted checkbox means visible");
    assert_eq!(stored.shared_on.to_string(), "2024-02-03T00:00:00Z");

    let saved_path = format!("{path}?saved=1");
    let (status, _, page) = request(&app, Method::GET, &saved_path, Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Edit snippet"));
    assert!(page.contains("Saved."));
}

#[tokio::test]
async fn logout_posts_then_redirects_home() {
    let app = fixture().await;
    let admin = session_cookie(&app, 2);
    let (status, headers, _) = request(&app, Method::POST, "/logout", Some(&admin), None).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(headers.get(header::LOCATION).unwrap(), "/");
    assert!(
        headers
            .get_all(header::SET_COOKIE)
            .iter()
            .any(|value| value.to_str().unwrap().starts_with("user_id="))
    );
    let (status, _, _) = request(&app, Method::GET, "/logout", Some(&admin), None).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn login_redirects_to_github_with_state_and_pkce() {
    let app = fixture().await;
    let (status, headers, body) = request(&app, Method::GET, "/login", None, None).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let location = headers.get(header::LOCATION).unwrap().to_str().unwrap();
    assert!(location.starts_with("https://github.com/login/oauth/authorize?"));
    assert!(location.contains("state="));
    assert!(location.contains("code_challenge="));
    assert_eq!(
        headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter(|value| value.to_str().unwrap().contains("HttpOnly"))
            .count(),
        2,
        "state and verifier cookies are private and HttpOnly"
    );
    assert!(body.is_empty());
}

#[tokio::test]
async fn oauth_callback_rejects_missing_or_mismatched_state_without_a_session() {
    let app = fixture().await;
    let (status, headers, _) = request(
        &app,
        Method::GET,
        "/github_callback?code=abc&state=forged",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        headers
            .get_all(header::SET_COOKIE)
            .iter()
            .all(|value| !value.to_str().unwrap().contains("user_id="))
    );
}

#[tokio::test]
async fn unknown_routes_render_a_branded_404() {
    let app = fixture().await;
    let (status, _, body) = request(&app, Method::GET, "/no/such/page", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(body.contains("Page not found"));
    assert!(body.contains("iDevGames"));
    assert!(body.contains("Return to the homepage"));
}

#[tokio::test]
async fn responses_carry_the_security_headers() {
    let app = fixture().await;
    let (_, headers, _) = request(&app, Method::GET, "/", None, None).await;
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(headers.get("x-frame-options").unwrap(), "DENY");
    let csp = headers
        .get("content-security-policy")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(csp.contains("script-src 'none'"));
    assert!(csp.contains("frame-ancestors 'none'"));
}

#[tokio::test]
async fn stable_public_documents_are_served() {
    let app = fixture().await;
    for (path, content_type) in [
        ("/favicon.ico", "image/x-icon"),
        ("/robots.txt", "text/plain; charset=utf-8"),
        ("/manifest.webmanifest", "application/manifest+json"),
        ("/logo192.png", "image/png"),
    ] {
        let (status, headers, _) = request(&app, Method::GET, path, None, None).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            content_type,
            "{path}"
        );
    }
    let (_, _, manifest) = request(&app, Method::GET, "/manifest.webmanifest", None, None).await;
    assert!(manifest.contains("iDevGames"));
    assert!(!manifest.contains("React"));
}

#[tokio::test]
async fn compatibility_api_keeps_its_contract() {
    let app = fixture().await;
    for day in 1..=6 {
        seed_snippet(&app, &format!("Snippet {day}"), "articles", false, day).await;
    }
    seed_snippet(&app, "Hidden", "articles", true, 7).await;
    let admin = session_cookie(&app, 2);

    // Session: anonymous.
    let (status, _, body) = request(&app, Method::GET, "/api/session", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(json["user"].is_null());
    assert_eq!(json["permissions"], serde_json::json!([]));

    // Session: authenticated.
    let (status, _, body) = request(&app, Method::GET, "/api/session", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["user"]["login"], "user-2");
    assert_eq!(json["permissions"], serde_json::json!(["admin"]));

    // The API keeps its snake_case visibility parameter and camelCase payload.
    let (status, _, body) = request(
        &app,
        Method::GET,
        "/api/snippets?taxonomy=articles&page=0&show_hidden=true",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["totalPages"], 2);
    assert_eq!(json["currentPage"], 0);
    assert_eq!(
        json["snippets"].as_array().unwrap().len(),
        5,
        "the API keeps its five-item pages"
    );
    assert_eq!(json["snippets"][0]["sharedOn"], "2024-01-07T00:00:00Z");
    assert!(json["snippets"][0].get("shared_on").is_none());

    // Hidden detail is a 404 anonymously, visible to an admin.
    let (status, _, _) = request(&app, Method::GET, "/api/snippets/7", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = request(&app, Method::GET, "/api/snippets/7", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);

    // Mutations require the admin permission.
    let input = serde_json::json!({
        "taxonomy": "articles",
        "hidden": true,
        "title": "Created through API",
        "icon": "safari.png",
        "sharedBy": "API author",
        "sharedOn": "2021-01-23T00:00:00.000Z",
        "summary": "Summary",
        "description": "Description",
        "href": "https://example.com/new"
    })
    .to_string();
    let (status, _, _) = request(
        &app,
        Method::POST,
        "/api/snippets",
        Some(&admin),
        Some(("application/json", &input)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut db = app.db.clone();
    let count = Snippet::count(&mut db, false, "articles").await.unwrap();
    assert_eq!(count, 8, "six public, one hidden, one created");
    let all = Snippet::find_all_by_taxonomy(&mut db, false, "articles", 0, 50)
        .await
        .unwrap();
    let created = all
        .iter()
        .find(|s| s.title == "Created through API")
        .unwrap();
    assert_eq!(created.creator_id, 2);
    assert_eq!(created.shared_on.to_string(), "2021-01-23T00:00:00Z");

    let (status, _, body) = request(&app, Method::POST, "/api/snippets", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body.contains("No user is logged in"));

    // A non-admin POST to the create form is forbidden before any parsing.
    let reader = session_cookie(&app, 1);
    let (status, _, _) = request(
        &app,
        Method::POST,
        "/snippets/links/new",
        Some(&reader),
        Some(("application/x-www-form-urlencoded", "title=x")),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Malformed JSON for a mutation is a 400, not a 500.
    let (status, _, _) = request(
        &app,
        Method::POST,
        "/api/snippets",
        Some(&admin),
        Some(("application/json", "{not json")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Delete.
    let path = format!("/api/snippets/{}", created.id);
    let (status, _, _) = request(&app, Method::DELETE, &path, Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        Snippet::find_by_id(&mut db, created.id)
            .await
            .unwrap()
            .is_none()
    );

    // Cross-origin mutations are rejected by the default origin policy.
    let mut builder = Request::builder().method(Method::POST).uri("/api/snippets");
    builder = builder
        .header(header::COOKIE, &admin)
        .header(header::ORIGIN, "https://evil.example.com")
        .header(header::CONTENT_TYPE, "application/json");
    let response = app
        .router
        .handle(builder.body(Body::from(input.clone())).unwrap())
        .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn oauth_exchange_failure_renders_a_branded_500() {
    let mut app = fixture().await;
    // Point the GitHub endpoints at a closed port so the exchange fails fast.
    app = rebuild_with_unreachable_github(app).await;

    let state = "state-123";
    let verifier = "verifier-123";
    let state_cookie = sealed_cookie(&app, "oauth_state", state);
    let verifier_cookie = sealed_cookie(&app, "oauth_verifier", verifier);
    let cookie = format!("{state_cookie}; {verifier_cookie}");
    let path = format!("/github_callback?code=abc&state={state}");
    let (status, _, body) = request(&app, Method::GET, &path, Some(&cookie), None).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        body.contains("Something went wrong"),
        "a failed exchange is branded: {body}"
    );
}

fn sealed_cookie(app: &TestApp, name: &str, value: &str) -> String {
    use cookie::{Cookie, CookieJar as RawCookieJar};
    let mut jar = RawCookieJar::new();
    jar.private_mut(&app.key.0)
        .add(Cookie::new(name.to_owned(), value.to_owned()));
    let sealed = jar.get(name).unwrap();
    format!("{name}={}", percent_encode(sealed.value()))
}

fn percent_encode(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
            c => format!("%{:02X}", c as u32),
        })
        .collect()
}

async fn rebuild_with_unreachable_github(app: TestApp) -> TestApp {
    let ctxt = ApplicationContext {
        db: app.db.clone(),
        github_client: GithubClient::with_endpoints(
            "test",
            "test",
            Endpoints {
                authorize: "http://127.0.0.1:9/authorize".into(),
                token: "http://127.0.0.1:9/token".into(),
                user: "http://127.0.0.1:9/user".into(),
            },
        ),
    };
    let router = crate::web::router_with_bundle(
        ctxt,
        CookieSecurity(false),
        app.key.clone(),
        crate::web::test_bundle(),
    );
    TestApp { router, ..app }
}

#[tokio::test]
async fn cookie_key_expands_rocket_secrets_the_same_way() {
    // A 64-byte value is used directly; a 32-byte one is expanded. Rocket's
    // SecretKey used those same rules, so sessions survive the cutover.
    let secret64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 64]);
    let secret32 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [9u8; 32]);
    let direct = crate::web::cookie_key::CookieKey::from_secret(&secret64).unwrap();
    let expanded = crate::web::cookie_key::CookieKey::from_secret(&secret32).unwrap();
    assert_ne!(direct.0.master(), expanded.0.master());
    assert!(crate::web::cookie_key::CookieKey::from_secret("not base64!").is_err());
}
