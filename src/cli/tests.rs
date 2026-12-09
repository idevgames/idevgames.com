use super::*;
use idevgames::{
    db,
    github_client::GithubClient,
    models::{Permission as PermissionModel, Snippet, snippets::SnippetInput},
};

async fn context() -> ApplicationContext {
    let db = db::open("sqlite::memory:", 1).await.unwrap();
    db::migrate(&db).await.unwrap();
    ApplicationContext {
        db,
        github_client: GithubClient::new("test", "test"),
    }
}

#[tokio::test]
async fn permission_and_snippet_commands_round_trip() {
    let ctxt = context().await;
    let opts = Opts::try_parse_from(["idevgames", "permission", "grant", "-u", "1", "-p", "admin"])
        .unwrap();
    // Granting an unknown local user is rejected without a GitHub API call.
    assert!(opts.do_the_thing(&ctxt).await.is_err());

    let mut db = ctxt.db.clone();
    idevgames::models::User::create_local(&mut db)
        .await
        .unwrap();
    idevgames::models::GithubUserRecord::create()
        .id(100)
        .user_id(1)
        .login("test-user")
        .avatar_url("avatar")
        .html_url("profile")
        .exec(&mut db)
        .await
        .unwrap();
    opts.do_the_thing(&ctxt).await.unwrap();
    opts.do_the_thing(&ctxt).await.unwrap();
    assert_eq!(
        PermissionModel::find_by_user_id(&mut db, 1)
            .await
            .unwrap()
            .len(),
        1
    );

    let opts = Opts::try_parse_from(["idevgames", "permission", "show", "-u", "unknown"]).unwrap();
    assert!(opts.do_the_thing(&ctxt).await.is_err());
    let opts = Opts::try_parse_from([
        "idevgames",
        "permission",
        "revoke",
        "-u",
        "unknown",
        "-p",
        "admin",
    ])
    .unwrap();
    assert!(opts.do_the_thing(&ctxt).await.is_err());

    let opts =
        Opts::try_parse_from(["idevgames", "permission", "show", "-u", "test-user"]).unwrap();
    opts.do_the_thing(&ctxt).await.unwrap();
    let opts = Opts::try_parse_from([
        "idevgames",
        "permission",
        "revoke",
        "-u",
        "test-user",
        "-p",
        "admin",
    ])
    .unwrap();
    opts.do_the_thing(&ctxt).await.unwrap();
    assert!(
        PermissionModel::find_by_user_id(&mut db, 1)
            .await
            .unwrap()
            .is_empty()
    );
    PermissionModel::grant_permission(&mut db, 1, "admin")
        .await
        .unwrap();

    for hidden in [false, true] {
        Snippet::create_snippet(
            &mut db,
            1,
            SnippetInput {
                taxonomy: "old".into(),
                hidden,
                title: "Article".into(),
                icon: "icon".into(),
                shared_by: "Author".into(),
                shared_on: "2024-01-01T00:00:00Z".parse().unwrap(),
                summary: "Summary".into(),
                description: "Description".into(),
                href: "https://example.com".into(),
            },
        )
        .await
        .unwrap();
    }
    let opts = Opts::try_parse_from(["idevgames", "snippet", "set-taxonomy", "1", "new"]).unwrap();
    opts.do_the_thing(&ctxt).await.unwrap();
    assert_eq!(
        Snippet::find_by_id(&mut db, 1)
            .await
            .unwrap()
            .unwrap()
            .taxonomy,
        "new"
    );

    let opts = Opts::try_parse_from(["idevgames", "snippet", "delete", "2"]).unwrap();
    opts.do_the_thing(&ctxt).await.unwrap();
    assert!(Snippet::find_by_id(&mut db, 2).await.unwrap().is_none());
}
