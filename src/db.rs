use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use toasty::{
    Db, Executor,
    migration::{MigrationReport, MigrationSet},
    sql,
    stmt::Value,
};

const BASELINE_ID: u64 = 183_746_201;
const TIMESTAMP_ID: u64 = 183_746_203;
const LEGACY_VERSIONS: [&str; 2] = ["20210117064536", "20210618062942"];
const EXPECTED_INDEXES: [&str; 6] = [
    "index_github_user_records_by_login",
    "index_github_user_records_by_user_id",
    "index_permissions_by_name",
    "index_permissions_by_user_id",
    "index_permissions_by_user_id_and_name",
    "index_snippets_by_taxonomy_and_shared_on",
];

pub static MIGRATIONS: MigrationSet = toasty::embed_migrations!();

pub async fn open(url: &str, max_connections: usize) -> Result<Db, toasty::Error> {
    Db::builder()
        .models(toasty::models!(crate::*))
        .max_pool_size(max_connections)
        .connect(url)
        .await
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MigrationOutcome {
    pub adopted_legacy_database: bool,
    pub converted_timestamps: usize,
    pub report: MigrationSummary,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MigrationSummary {
    pub applied: usize,
    pub skipped: usize,
}

impl From<MigrationReport> for MigrationSummary {
    fn from(report: MigrationReport) -> Self {
        Self {
            applied: report.applied(),
            skipped: report.skipped(),
        }
    }
}

impl std::ops::AddAssign<MigrationSummary> for MigrationSummary {
    fn add_assign(&mut self, other: Self) {
        self.applied += other.applied;
        self.skipped += other.skipped;
    }
}

/// Initialize a new database or adopt the known legacy schema, then apply all
/// remaining migrations. No existing tables are dropped or recreated.
pub async fn migrate(db: &Db) -> Result<MigrationOutcome, toasty::Error> {
    let mut outcome = MigrationOutcome::default();
    let mut connection = db.connection().await?;

    sql::query(
        "CREATE TABLE IF NOT EXISTS __toasty_migrations (\
         id INTEGER PRIMARY KEY, name TEXT NOT NULL, applied_at TEXT NOT NULL)",
    )
    .exec(&mut connection)
    .await?;

    if !migration_applied(&mut connection, BASELINE_ID).await?
        && table_exists(&mut connection, "__diesel_schema_migrations").await?
    {
        validate_legacy_database(&mut connection).await?;
        let mut tx = connection.transaction().await?;
        sql::statement(
            "INSERT INTO __toasty_migrations (id, name, applied_at) \
             VALUES (?1, ?2, datetime('now'))",
        )
        .bind(BASELINE_ID as i64)
        .bind("0000_baseline.sql")
        .exec(&mut tx)
        .await?;
        tx.commit().await?;
        outcome.adopted_legacy_database = true;
        outcome.report.applied += 1;
    }

    let migrations = MIGRATIONS.migrations();
    drop(connection);
    let report = MigrationSet::new(&migrations[..2]).apply(db).await?;
    if !outcome.adopted_legacy_database && report.applied() > 0 {
        // The baseline SQL is applied separately from its tracking marker.
        outcome.report.applied += 1;
    }
    outcome.report += report.into();
    let mut connection = db.connection().await?;
    validate_indexes(&mut connection).await?;

    if !migration_applied(&mut connection, TIMESTAMP_ID).await? {
        outcome.converted_timestamps = convert_timestamps(&mut connection).await?;
        drop(connection);
        outcome.report += MigrationSet::new(&migrations[2..]).apply(db).await?.into();
    } else {
        outcome.report.skipped += 1;
    }

    Ok(outcome)
}

async fn table_exists(executor: &mut dyn Executor, name: &str) -> Result<bool, toasty::Error> {
    let rows = sql::query("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")
        .bind(name)
        .exec(executor)
        .await?;
    Ok(!rows.is_empty())
}

async fn migration_applied(executor: &mut dyn Executor, id: u64) -> Result<bool, toasty::Error> {
    let rows = sql::query("SELECT 1 FROM __toasty_migrations WHERE id = ?1")
        .bind(id as i64)
        .exec(executor)
        .await?;
    Ok(!rows.is_empty())
}

fn fields(row: &Value) -> Result<&[Value], toasty::Error> {
    match row {
        Value::Record(record) => Ok(record.as_slice()),
        value => Err(toasty::Error::invalid_result(format!(
            "expected a SQL row, got {value:?}"
        ))),
    }
}

fn text(value: &Value) -> Result<&str, toasty::Error> {
    match value {
        Value::String(value) => Ok(value),
        value => Err(toasty::Error::invalid_result(format!(
            "expected SQL text, got {value:?}"
        ))),
    }
}

fn integer(value: &Value) -> Result<i64, toasty::Error> {
    match value {
        Value::I64(value) => Ok(*value),
        value => Err(toasty::Error::invalid_result(format!(
            "expected a SQL integer, got {value:?}"
        ))),
    }
}

async fn validate_indexes(connection: &mut toasty::Connection) -> Result<(), toasty::Error> {
    let rows = sql::query("SELECT name FROM sqlite_master WHERE type = 'index'")
        .exec(connection)
        .await?;
    for expected in EXPECTED_INDEXES {
        let present = rows.iter().any(|row| {
            fields(row)
                .and_then(|row| text(&row[0]))
                .is_ok_and(|name| name == expected)
        });
        if !present {
            return Err(toasty::Error::invalid_schema(format!(
                "required lookup index {expected} is missing"
            )));
        }
    }
    Ok(())
}

async fn validate_legacy_database(
    connection: &mut toasty::Connection,
) -> Result<(), toasty::Error> {
    let rows = sql::query("SELECT version FROM __diesel_schema_migrations ORDER BY version")
        .exec(&mut *connection)
        .await?;
    let versions = rows
        .iter()
        .map(|row| fields(row).and_then(|row| text(&row[0])))
        .collect::<Result<Vec<_>, _>>()?;
    if versions != LEGACY_VERSIONS {
        return Err(toasty::Error::invalid_schema(format!(
            "expected legacy migration versions {LEGACY_VERSIONS:?}, got {versions:?}"
        )));
    }

    let expected = [
        ("users", "id,preferred_name", "INTEGER,TEXT", "1,0"),
        (
            "github_user_records",
            "id,user_id,login,avatar_url,html_url",
            "BIGINT,INTEGER,TEXT,TEXT,TEXT",
            "1,0,0,0,0",
        ),
        (
            "permissions",
            "id,user_id,name",
            "INTEGER,INTEGER,TEXT",
            "1,0,0",
        ),
        (
            "snippets",
            "id,creator_id,taxonomy,hidden,title,icon,shared_by,shared_on,summary,description,href,created_at,updated_at",
            "INTEGER,INTEGER,TEXT,BOOLEAN,TEXT,TEXT,TEXT,TIMESTAMP,TEXT,TEXT,TEXT,TIMESTAMP,TIMESTAMP",
            "1,0,0,0,0,0,0,0,0,0,0,0,0",
        ),
    ];
    for (table, names, types, primary_keys) in expected {
        let rows = sql::query(format!("PRAGMA table_info({table})"))
            .exec(&mut *connection)
            .await?;
        let mut actual_names = Vec::with_capacity(rows.len());
        let mut actual_types = Vec::with_capacity(rows.len());
        let mut actual_primary_keys = Vec::with_capacity(rows.len());
        for row in &rows {
            let row = fields(row)?;
            if integer(&row[3])? != 1 {
                return Err(toasty::Error::invalid_schema(format!(
                    "legacy {table}.{} must be NOT NULL",
                    text(&row[1])?
                )));
            }
            actual_names.push(text(&row[1])?);
            actual_types.push(text(&row[2])?);
            actual_primary_keys.push(if integer(&row[5])? > 0 { "1" } else { "0" });
        }
        if actual_names.join(",") != names
            || actual_types.join(",") != types
            || actual_primary_keys.join(",") != primary_keys
        {
            return Err(toasty::Error::invalid_schema(format!(
                "legacy {table} columns do not match the reviewed schema"
            )));
        }
    }

    let duplicates = sql::query(
        "SELECT user_id, name FROM permissions GROUP BY user_id, name HAVING COUNT(*) > 1",
    )
    .exec(connection)
    .await?;
    if !duplicates.is_empty() {
        return Err(toasty::Error::invalid_schema(
            "duplicate permission grants must be resolved before migration",
        ));
    }
    Ok(())
}

fn normalized_timestamp(value: &str) -> Result<String, toasty::Error> {
    if let Ok(timestamp) = value.parse::<Timestamp>() {
        return Ok(format!("{timestamp:.9}"));
    }
    let local = value.parse::<DateTime>().map_err(|error| {
        toasty::Error::invalid_result(format!("invalid UTC legacy timestamp {value:?}: {error}"))
    })?;
    let timestamp = local.to_zoned_datetime(TimeZone::UTC).map_err(|error| {
        toasty::Error::invalid_result(format!("UTC timestamp is out of range {value:?}: {error}"))
    })?;
    Ok(format!("{:.9}", timestamp.timestamp()))
}

async fn convert_timestamps(connection: &mut toasty::Connection) -> Result<usize, toasty::Error> {
    let rows = sql::query("SELECT id, shared_on, created_at, updated_at FROM snippets")
        .exec(&mut *connection)
        .await?;
    let mut converted = Vec::with_capacity(rows.len());
    for row in &rows {
        let row = fields(row)?;
        converted.push((
            integer(&row[0])?,
            normalized_timestamp(text(&row[1])?)?,
            normalized_timestamp(text(&row[2])?)?,
            normalized_timestamp(text(&row[3])?)?,
        ));
    }

    let mut tx = connection.transaction().await?;
    for (id, shared_on, created_at, updated_at) in &converted {
        let affected = sql::statement(
            "UPDATE snippets SET shared_on = ?1, created_at = ?2, updated_at = ?3 WHERE id = ?4",
        )
        .bind(shared_on)
        .bind(created_at)
        .bind(updated_at)
        .bind(*id)
        .exec(&mut tx)
        .await?;
        if affected != 1 {
            return Err(toasty::Error::invalid_result(format!(
                "timestamp conversion expected one snippet with id {id}, updated {affected}"
            )));
        }
    }
    tx.commit().await?;

    let remaining = sql::query(
        "SELECT id, shared_on, created_at, updated_at FROM snippets \
         WHERE shared_on NOT GLOB '*T*Z' OR created_at NOT GLOB '*T*Z' OR updated_at NOT GLOB '*T*Z'",
    )
    .exec(connection)
    .await?;
    if !remaining.is_empty() {
        return Err(toasty::Error::invalid_result(
            "some snippet timestamps are not normalized UTC timestamps",
        ));
    }
    Ok(converted.len())
}

#[cfg(test)]
mod tests;
