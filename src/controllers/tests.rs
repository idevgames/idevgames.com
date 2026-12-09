use crate::application_context::ApplicationContext;
use idevgames::{
    db,
    github_client::GithubClient,
    models::{GithubUserRecord, Permission, Snippet, User, snippets::SnippetInput},
};
use rocket::{
    Build, Rocket,
    http::{ContentType, Cookie, Status},
    local::asynchronous::Client,
    routes,
    serde::json::{Value, serde_json},
};

fn application(db: toasty::Db) -> Rocket<Build> {
    rocket::build()
        .manage(ApplicationContext {
            db,
            github_client: GithubClient::new("test", "test"),
        })
        .mount(
            "/api",
            routes![
                super::auth::get_session,
                super::snippets::get_snippets,
                super::snippets::get_snippet,
                super::snippets::create_snippet,
                super::snippets::update_snippet,
                super::snippets::delete_snippet,
                super::auth::delete,
            ],
        )
}

async fn fixture() -> (Client, toasty::Db) {
    let db = db::open("sqlite::memory:", 1).await.unwrap();
    db::migrate(&db).await.unwrap();
    let user = User::create_local(&mut db.clone()).await.unwrap();
    let admin = User::create_local(&mut db.clone()).await.unwrap();
    Permission::grant_permission(&mut db.clone(), admin.id, "admin")
        .await
        .unwrap();
    let mut db_writer = db.clone();
    for (id, user_id) in [(101, user.id), (102, admin.id)] {
        GithubUserRecord::create()
            .id(id)
            .user_id(user_id)
            .login(format!("user-{user_id}"))
            .avatar_url("avatar")
            .html_url("profile")
            .exec(&mut db_writer)
            .await
            .unwrap();
    }
    let client = Client::tracked(application(db.clone())).await.unwrap();
    (client, db)
}

async fn create_snippet(db: &mut toasty::Db, hidden: bool, day: u8) -> Snippet {
    Snippet::create_snippet(
        db,
        1,
        SnippetInput {
            taxonomy: "articles".into(),
            hidden,
            title: format!("Article {day}"),
            icon: "icon.png".into(),
            shared_by: "Author".into(),
            shared_on: format!("2024-01-{day:02}T00:00:00Z").parse().unwrap(),
            summary: "Summary".into(),
            description: "Description".into(),
            href: "https://example.com".into(),
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn anonymous_admin_and_stale_cookie_sessions() {
    let (client, mut db) = fixture().await;
    let response = client.get("/api/session").dispatch().await;
    assert_eq!(response.status(), Status::Ok);
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["user"], Value::Null);
    assert_eq!(body["permissions"], serde_json::json!([]));

    let response = client.post("/api/snippets").dispatch().await;
    assert_eq!(response.status(), Status::Unauthorized);
    let response = client
        .post("/api/snippets")
        .private_cookie(Cookie::new("user_id", "1"))
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Forbidden);

    let response = client
        .get("/api/session")
        .private_cookie(Cookie::new("user_id", "1"))
        .dispatch()
        .await;
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["user"]["id"], 1);
    assert_eq!(body["permissions"], serde_json::json!([]));

    let response = client
        .get("/api/session")
        .private_cookie(Cookie::new("user_id", "9999"))
        .dispatch()
        .await;
    assert!(
        response
            .cookies()
            .iter()
            .any(|cookie| cookie.name() == "user_id")
    );
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["user"], Value::Null);
    let response = client
        .get("/api/session")
        .private_cookie(Cookie::new("user_id", "2"))
        .dispatch()
        .await;
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["permissions"], serde_json::json!(["admin"]));

    let response = client
        .delete("/api/session")
        .private_cookie(Cookie::new("user_id", "2"))
        .header(ContentType::JSON)
        .body("{}")
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    let response = client.get("/api/session").dispatch().await;
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["user"], Value::Null);
    assert_eq!(body["permissions"], serde_json::json!([]));
    assert!(Snippet::find_by_id(&mut db, 999).await.unwrap().is_none());
}

#[tokio::test]
async fn hidden_resources_and_public_totals_do_not_leak() {
    let (client, mut db) = fixture().await;
    create_snippet(&mut db, false, 1).await;
    create_snippet(&mut db, true, 2).await;
    create_snippet(&mut db, false, 3).await;

    let response = client
        .get("/api/snippets?taxonomy=articles&page=0&show_hidden=true")
        .dispatch()
        .await;
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["totalPages"], 1);
    assert_eq!(body["currentPage"], 0);
    assert_eq!(body["snippets"].as_array().unwrap().len(), 2);
    assert_eq!(body["snippets"][0]["sharedOn"], "2024-01-03T00:00:00Z");
    assert!(body["snippets"][0].get("shared_on").is_none());

    let response = client.get("/api/snippets/2").dispatch().await;
    assert_eq!(response.status(), Status::NotFound);
    let response = client.get("/api/snippets/999").dispatch().await;
    assert_eq!(response.status(), Status::NotFound);

    let response = client
        .get("/api/snippets/2")
        .private_cookie(Cookie::new("user_id", "2"))
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);

    let response = client
        .get("/api/snippets?taxonomy=articles&page=0&show_hidden=true")
        .private_cookie(Cookie::new("user_id", "2"))
        .dispatch()
        .await;
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["snippets"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn snippet_crud_and_pagination_use_toasty() {
    let (client, mut db) = fixture().await;
    for day in 1..=6 {
        create_snippet(&mut db, false, day).await;
    }
    let response = client
        .get("/api/snippets?taxonomy=articles&page=1&show_hidden=false")
        .dispatch()
        .await;
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["totalPages"], 2);
    assert_eq!(body["snippets"].as_array().unwrap().len(), 1);
    assert_eq!(body["snippets"][0]["title"], "Article 1");

    let input = serde_json::json!({
        "taxonomy": "articles",
        "hidden": true,
        "title": "Created through API",
        "icon": "new-icon.png",
        "sharedBy": "API author",
        "sharedOn": "2021-01-23T00:00:00.000Z",
        "summary": "Summary",
        "description": "Description",
        "href": "https://example.com/new"
    });
    let response = client
        .post("/api/snippets")
        .private_cookie(Cookie::new("user_id", "2"))
        .header(ContentType::JSON)
        .body(input.to_string())
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    let body: Value = response.into_json().await.unwrap();
    assert_eq!(body["snippet"]["creatorId"], 2);
    assert_eq!(body["snippet"]["sharedOn"], "2021-01-23T00:00:00Z");
    let id = body["snippet"]["id"].as_i64().unwrap() as i32;

    let created = Snippet::find_by_id(&mut db, id).await.unwrap().unwrap();
    let response = client
        .put(format!("/api/snippets/{id}"))
        .private_cookie(Cookie::new("user_id", "2"))
        .header(ContentType::JSON)
        .body(
            serde_json::json!({
                "taxonomy": "updated",
                "hidden": false,
                "title": "Updated through API",
                "icon": "new-icon.png",
                "sharedBy": "API author",
                "sharedOn": "2021-01-23T00:00:00.000Z",
                "summary": "Summary",
                "description": "Description",
                "href": "https://example.com/new"
            })
            .to_string(),
        )
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    let updated = Snippet::find_by_id(&mut db, id).await.unwrap().unwrap();
    assert_eq!(updated.taxonomy, "updated");
    assert_eq!(updated.created_at, created.created_at);
    assert!(updated.updated_at >= created.updated_at);

    let response = client
        .delete(format!("/api/snippets/{id}"))
        .private_cookie(Cookie::new("user_id", "2"))
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    assert!(Snippet::find_by_id(&mut db, id).await.unwrap().is_none());
}
