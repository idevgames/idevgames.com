use crate::{
    db,
    github_client::UserDetailResponse,
    models::{GithubUserRecord, Permission, Snippet, User, snippets::SnippetInput},
};
use jiff::Timestamp;

async fn test_db() -> toasty::Db {
    let db = db::open("sqlite::memory:", 1).await.unwrap();
    db::migrate(&db).await.unwrap();
    db
}

fn details(login: &str) -> UserDetailResponse {
    UserDetailResponse {
        id: 278_804,
        login: login.into(),
        avatar_url: "https://example.com/avatar.png".into(),
        html_url: "https://example.com/profile".into(),
    }
}

fn input(shared_on: Timestamp, hidden: bool) -> SnippetInput {
    SnippetInput {
        taxonomy: "articles".into(),
        hidden,
        title: "Test article".into(),
        icon: "icon.png".into(),
        shared_by: "Author".into(),
        shared_on,
        summary: "Summary".into(),
        description: "Description".into(),
        href: "https://example.com/article".into(),
    }
}

#[tokio::test]
async fn identities_and_github_cache_round_trip() {
    let mut db = test_db().await;
    assert!(User::find_by_id(&mut db, 42).await.unwrap().is_none());

    let user = User::create_local(&mut db).await.unwrap();
    assert_eq!(user.preferred_name, "Bob");
    assert_eq!(
        User::find_by_id(&mut db, user.id)
            .await
            .unwrap()
            .unwrap()
            .id,
        user.id
    );

    let identity = GithubUserRecord::upsert(&mut db, user.id, &details("old-login"))
        .await
        .unwrap();
    assert_eq!(identity.id, 278_804);
    assert_eq!(identity.get_user(&mut db).await.unwrap().id, user.id);
    assert_eq!(
        GithubUserRecord::find_by_login(&mut db, "old-login")
            .await
            .unwrap()
            .unwrap()
            .user_id,
        user.id
    );

    let updated = GithubUserRecord::upsert(&mut db, user.id + 100, &details("new-login"))
        .await
        .unwrap();
    assert_eq!(updated.user_id, user.id, "ownership must not be reassigned");
    assert_eq!(updated.login, "new-login");
    assert_eq!(
        GithubUserRecord::find_by_user_id(&mut db, user.id)
            .await
            .unwrap()
            .unwrap()
            .avatar_url,
        "https://example.com/avatar.png"
    );
}

#[tokio::test]
async fn permission_grants_are_idempotent_and_reversible() {
    let mut db = test_db().await;
    for _ in 0..2 {
        Permission::grant_permission(&mut db, 1, "admin")
            .await
            .unwrap();
    }
    Permission::grant_permission(&mut db, 2, "admin")
        .await
        .unwrap();

    assert_eq!(
        Permission::find_by_user_id(&mut db, 1).await.unwrap().len(),
        1
    );
    assert_eq!(
        Permission::find_by_name(&mut db, "admin")
            .await
            .unwrap()
            .len(),
        2
    );
    assert!(
        Permission::find_by_user_id_and_name(&mut db, 1, "admin")
            .await
            .unwrap()
            .is_some()
    );

    Permission::revoke_permission(&mut db, 1, "admin")
        .await
        .unwrap();
    assert!(
        Permission::find_by_user_id(&mut db, 1)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        Permission::find_by_name(&mut db, "admin")
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn jiff_timestamps_create_read_and_update() {
    let mut db = test_db().await;
    let shared_on: Timestamp = "2021-01-23T19:16:57.425853338Z".parse().unwrap();
    let mut snippet = Snippet::create_snippet(&mut db, 1, input(shared_on, false))
        .await
        .unwrap();
    assert_eq!(snippet.shared_on, shared_on);
    assert_eq!(snippet.created_at, snippet.updated_at);

    let before_update = snippet.updated_at;
    let new_shared_on: Timestamp = "2022-04-05T06:07:08.000000001Z".parse().unwrap();
    snippet.shared_on = new_shared_on;
    snippet.title = "Updated".into();
    snippet.save(&mut db).await.unwrap();

    let stored = Snippet::find_by_id(&mut db, snippet.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.shared_on, new_shared_on);
    assert_eq!(stored.created_at, snippet.created_at);
    assert!(stored.updated_at >= before_update);
    assert_eq!(stored.title, "Updated");
}

#[tokio::test]
async fn snippets_paginate_newest_first_and_hide_consistently() {
    let mut db = test_db().await;
    for (day, hidden) in [(1, false), (2, true), (3, false), (4, false)] {
        let timestamp: Timestamp = format!("2024-01-{day:02}T00:00:00Z").parse().unwrap();
        Snippet::create_snippet(&mut db, 1, input(timestamp, hidden))
            .await
            .unwrap();
    }
    Snippet::create_snippet(
        &mut db,
        1,
        SnippetInput {
            taxonomy: "other".into(),
            ..input("2024-02-01T00:00:00Z".parse().unwrap(), false)
        },
    )
    .await
    .unwrap();

    let public = Snippet::find_all_by_taxonomy(&mut db, true, "articles", 0, 2)
        .await
        .unwrap();
    assert_eq!(public.len(), 2);
    assert_eq!(public[0].shared_on.strftime("%d").to_string(), "04");
    assert_eq!(public[1].shared_on.strftime("%d").to_string(), "03");
    assert_eq!(Snippet::count(&mut db, true, "articles").await.unwrap(), 3);
    assert_eq!(Snippet::count(&mut db, false, "articles").await.unwrap(), 4);

    let last_page = Snippet::find_all_by_taxonomy(&mut db, true, "articles", 1, 2)
        .await
        .unwrap();
    assert_eq!(last_page[0].shared_on.strftime("%d").to_string(), "01");
    let admin = Snippet::find_all_by_taxonomy(&mut db, false, "articles", 0, 4)
        .await
        .unwrap();
    assert!(admin.iter().any(|snippet| snippet.hidden));

    let mut edited = admin.into_iter().next().unwrap();
    let id = edited.id;
    edited.taxonomy = "updated-taxonomy".into();
    edited.save(&mut db).await.unwrap();
    assert_eq!(
        Snippet::find_by_id(&mut db, id)
            .await
            .unwrap()
            .unwrap()
            .taxonomy,
        "updated-taxonomy"
    );
    Snippet::find_by_id(&mut db, id)
        .await
        .unwrap()
        .unwrap()
        .remove(&mut db)
        .await
        .unwrap();
    assert!(Snippet::find_by_id(&mut db, id).await.unwrap().is_none());
}
