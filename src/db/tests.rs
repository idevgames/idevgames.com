use super::*;
use crate::models::{GithubUserRecord, Permission, Snippet, User};
use rusqlite::Connection as SqliteConnection;

fn legacy_backup() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.sqlite");
    let connection = SqliteConnection::open(&path).unwrap();
    connection
        .execute_batch(include_str!("../../toasty/tests/legacy_backup.sql"))
        .unwrap();
    (dir, path)
}

async fn migrate_file(path: &std::path::Path) -> (toasty::Db, MigrationOutcome) {
    let db = open(&format!("sqlite:{}", path.display()), 1)
        .await
        .unwrap();
    let outcome = migrate(&db).await.unwrap();

    (db, outcome)
}

#[test]
fn migration_history_and_snapshots_are_compatible() {
    let history = toasty::migration::History::load("toasty/history.toml").unwrap();
    assert_eq!(history.entries().len(), 3);
    for migration in history.entries() {
        let snapshot = toasty::migration::Snapshot::load(format!(
            "toasty/snapshots/{}",
            migration.snapshot_name
        ))
        .unwrap();
        assert_eq!(snapshot.schema.tables.len(), 4);
    }
}

#[tokio::test]
async fn fresh_initialization_and_repeated_migrations_are_idempotent() {
    let db = open("sqlite::memory:", 1).await.unwrap();
    let first = migrate(&db).await.unwrap();
    assert_eq!(first.report.applied, 4);
    assert!(!first.adopted_legacy_database);
    assert_eq!(first.converted_timestamps, 0);

    let second = migrate(&db).await.unwrap();
    assert_eq!(second.report.applied, 0);
    assert_eq!(second.report.skipped, 3);
    assert_eq!(second.converted_timestamps, 0);
}

#[tokio::test]
async fn legacy_backup_preserves_models_and_normalizes_utc_instants() {
    let (_dir, path) = legacy_backup();
    let (mut db, outcome) = migrate_file(&path).await;
    assert!(outcome.adopted_legacy_database);
    assert_eq!(outcome.converted_timestamps, 2);

    let user = User::find_by_id(&mut db, 7).await.unwrap().unwrap();
    assert_eq!(user.preferred_name, "Legacy user");
    let identity = GithubUserRecord::find_by_id(&mut db, 99)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(identity.user_id, user.id);
    assert_eq!(identity.get_user(&mut db).await.unwrap().id, user.id);
    assert_eq!(
        Permission::find_by_user_id(&mut db, user.id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(Snippet::count(&mut db, false, "articles").await.unwrap(), 2);
    assert_eq!(Snippet::count(&mut db, true, "articles").await.unwrap(), 1);

    let first = Snippet::find_by_id(&mut db, 11).await.unwrap().unwrap();
    assert_eq!(
        first.shared_on,
        "2021-01-23T19:16:57.425853338Z"
            .parse::<Timestamp>()
            .unwrap()
    );
    assert_eq!(
        first.created_at,
        "2020-04-15T00:00:00Z".parse::<Timestamp>().unwrap()
    );
    assert_eq!(first.updated_at, first.shared_on);

    let connection = SqliteConnection::open(&path).unwrap();
    let stored: String = connection
        .query_row("SELECT shared_on FROM snippets WHERE id = 11", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(stored, "2021-01-23T19:16:57.425853338Z");
    let second = migrate(&db).await.unwrap();
    assert_eq!(second.report.applied, 0);
    assert_eq!(second.report.skipped, 3);
    let unchanged: String = connection
        .query_row("SELECT shared_on FROM snippets WHERE id = 11", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(stored, unchanged);
}

#[tokio::test]
async fn invalid_legacy_history_or_schema_is_not_adopted() {
    let (_dir, path) = legacy_backup();
    let connection = SqliteConnection::open(&path).unwrap();
    connection
        .execute(
            "INSERT INTO __diesel_schema_migrations (version) VALUES ('unexpected')",
            [],
        )
        .unwrap();
    let db = open(&format!("sqlite:{}", path.display()), 1)
        .await
        .unwrap();
    assert!(migrate(&db).await.is_err());
    let count: i64 = connection
        .query_row("SELECT COUNT(*) FROM __toasty_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 0);

    let (_dir, path) = legacy_backup();
    let connection = SqliteConnection::open(&path).unwrap();
    connection.execute("DROP TABLE permissions", []).unwrap();
    let db = open(&format!("sqlite:{}", path.display()), 1)
        .await
        .unwrap();
    assert!(migrate(&db).await.is_err());
}

#[tokio::test]
async fn malformed_timestamps_do_not_get_marked_as_migrated() {
    let (_dir, path) = legacy_backup();
    let connection = SqliteConnection::open(&path).unwrap();
    connection
        .execute(
            "UPDATE snippets SET shared_on = 'not a timestamp' WHERE id = 11",
            [],
        )
        .unwrap();
    let db = open(&format!("sqlite:{}", path.display()), 1)
        .await
        .unwrap();
    assert!(migrate(&db).await.is_err());
    let converted: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM __toasty_migrations WHERE id = 183746203",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(converted, 0);

    connection
        .execute(
            "UPDATE snippets SET shared_on = '2021-01-23 19:16:57.425853338' WHERE id = 11",
            [],
        )
        .unwrap();
    assert_eq!(migrate(&db).await.unwrap().converted_timestamps, 2);
}

#[test]
fn timestamps_are_normalized_with_fixed_nanosecond_precision() {
    assert_eq!(
        normalized_timestamp("2020-04-15 00:00:00").unwrap(),
        "2020-04-15T00:00:00.000000000Z"
    );
    assert_eq!(
        normalized_timestamp("2021-01-23T19:16:57.425853338Z").unwrap(),
        "2021-01-23T19:16:57.425853338Z"
    );
    let earlier = normalized_timestamp("2021-01-23 19:16:57.9").unwrap();
    let later = normalized_timestamp("2021-01-23 19:16:58.10").unwrap();
    assert!(earlier < later);
}
