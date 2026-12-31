use tern::TernApp;
use tern::error::{TernError, TernResult};
use tern::executor::{ConnStr, SqlxSqliteExecutor, sqlx};
use tern::operation::{
    Apply, ApplyArgs, CreateIfNotExists, List, ListArgs, OpError, OpSuccess,
    Operation as _, Revert, RevertArgs,
};

mod migrations;

#[derive(TernApp)]
#[tern(
    source = crate::migrations::plain,
    table = "_tern_sqlite_plain_history"
)]
pub struct SqlitePlain {
    #[tern(executor_via)]
    exec: SqlxSqliteExecutor,
}

#[derive(TernApp)]
#[tern(
    source = crate::migrations::updown,
    table = "_tern_sqlite_updown_history"
)]
pub struct SqliteUpDown {
    #[tern(executor_via)]
    exec: SqlxSqliteExecutor,
}

fn conn_str() -> TernResult<ConnStr> {
    Ok(ConnStr::new("sqlite::memory:"))
}

async fn count(exec: &mut SqlxSqliteExecutor, sql: String) -> TernResult<i64> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(exec.inner_mut())
        .await
        .map_err(TernError::exec_err)
}

async fn table_exists(
    exec: &mut SqlxSqliteExecutor,
    table: &str,
) -> TernResult<bool> {
    let sql = format!(
        "SELECT count(*) FROM sqlite_master \
         WHERE type = 'table' AND name = '{table}'"
    );
    count(exec, sql).await.map(|n| n == 1)
}

#[tokio::test]
async fn plain_applies_all() -> Result<(), OpError> {
    let exec = SqlxSqliteExecutor::new(&conn_str()?).await?;
    let mut app = SqlitePlain { exec };
    CreateIfNotExists::new().exec(&mut app).await?;

    let set = app.migration_set();
    let listed = List::new(ListArgs::new(), set).exec(&mut app).await?;
    let queries = listed.into_iter().map(|m| m.to_string()).collect::<Vec<_>>();
    assert!(queries[0].contains("CREATE TABLE tern_sqlite_plain"));
    assert!(queries[1].contains("Query pending resolution"));

    let set = app.migration_set();
    Apply::new(ApplyArgs::new().all(), set).exec(&mut app).await?;

    let rows = "SELECT count(*) FROM tern_sqlite_plain".to_string();
    assert_eq!(count(&mut app.exec, rows).await?, 4);
    let history = "SELECT count(*) FROM _tern_sqlite_plain_history".to_string();
    let size = app.migration_set().size() as i64;
    assert_eq!(count(&mut app.exec, history).await?, size);
    Ok(())
}

#[tokio::test]
async fn updown_applies_and_reverts() -> Result<(), OpError> {
    let tables = [
        "tern_sqlite_ud_a",
        "tern_sqlite_ud_b1",
        "tern_sqlite_ud_b2",
        "tern_sqlite_ud_c",
    ];
    let exec = SqlxSqliteExecutor::new(&conn_str()?).await?;
    let mut app = SqliteUpDown { exec };
    CreateIfNotExists::new().exec(&mut app).await?;

    let set = app.migration_set();
    Apply::new(ApplyArgs::new().all(), set).exec(&mut app).await?;
    for table in tables {
        assert!(table_exists(&mut app.exec, table).await?, "missing {table}");
    }
    let rows = "SELECT count(*) FROM tern_sqlite_ud_c".to_string();
    assert_eq!(count(&mut app.exec, rows).await?, 2);

    let set = app.migration_set();
    Revert::new(RevertArgs::new().to(1), set).exec(&mut app).await?;
    for table in tables {
        assert!(!table_exists(&mut app.exec, table).await?, "found {table}");
    }
    let history =
        "SELECT count(*) FROM _tern_sqlite_updown_history".to_string();
    assert_eq!(count(&mut app.exec, history).await?, 0);
    Ok(())
}

#[tokio::test]
async fn apply_resumes_after_latest() -> Result<(), OpError> {
    let exec = SqlxSqliteExecutor::new(&conn_str()?).await?;
    let mut app = SqliteUpDown { exec };
    CreateIfNotExists::new().exec(&mut app).await?;

    for args in [
        ApplyArgs::new().to(1),
        ApplyArgs::new().to(2),
        ApplyArgs::new().all(),
        ApplyArgs::new().all(),
    ] {
        let set = app.migration_set();
        Apply::new(args, set).exec(&mut app).await?;
    }

    let history =
        "SELECT count(*) FROM _tern_sqlite_updown_history".to_string();
    assert_eq!(count(&mut app.exec, history).await?, 3);
    Ok(())
}

#[tokio::test]
async fn list_filters_versions() -> Result<(), OpError> {
    let exec = SqlxSqliteExecutor::new(&conn_str()?).await?;
    let mut app = SqliteUpDown { exec };
    CreateIfNotExists::new().exec(&mut app).await?;
    let set = app.migration_set();
    Apply::new(ApplyArgs::new().to(2), set).exec(&mut app).await?;

    for (args, expected) in [
        (ListArgs::new(), vec!["V1", "V2", "V3"]),
        (ListArgs::new().from(2), vec!["V2", "V3"]),
        (ListArgs::new().to(2), vec!["V1", "V2"]),
        (ListArgs::new().from(2).to(2), vec!["V2"]),
        (ListArgs::new().diff(), vec!["V3"]),
    ] {
        let set = app.migration_set();
        let listed = List::new(args, set).exec(&mut app).await?;
        let listed =
            listed.into_iter().map(|m| m.to_string()).collect::<Vec<_>>();
        assert_eq!(listed.len(), expected.len(), "{args:?}");
        for (out, version) in listed.iter().zip(expected) {
            assert!(out.contains(version), "{args:?}: {out}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn apply_records_duration_and_timestamp() -> Result<(), OpError> {
    let exec = SqlxSqliteExecutor::new(&conn_str()?).await?;
    let mut app = SqliteUpDown { exec };
    CreateIfNotExists::new().exec(&mut app).await?;
    let set = app.migration_set();
    Apply::new(ApplyArgs::new().all(), set).exec(&mut app).await?;

    let valid = "SELECT count(*) FROM _tern_sqlite_updown_history \
         WHERE duration_ms >= 0 \
         AND abs(julianday('now') - julianday(applied_at)) < 1"
        .to_string();
    assert_eq!(count(&mut app.exec, valid).await?, 3);
    Ok(())
}

#[tokio::test]
async fn apply_and_revert_report_results() -> Result<(), OpError> {
    let exec = SqlxSqliteExecutor::new(&conn_str()?).await?;
    let mut app = SqliteUpDown { exec };
    CreateIfNotExists::new().exec(&mut app).await?;

    let set = app.migration_set();
    let applied =
        Apply::new(ApplyArgs::new().all(), set).exec(&mut app).await?;
    assert_eq!(versions(applied), ["V1", "V2", "V3"]);

    let set = app.migration_set();
    let reverted =
        Revert::new(RevertArgs::new().to(2), set).exec(&mut app).await?;
    assert_eq!(versions(reverted), ["V3", "V2"]);
    Ok(())
}

#[tokio::test]
async fn failures_report_partial_results() -> Result<(), OpError> {
    let exec = SqlxSqliteExecutor::new(&conn_str()?).await?;
    let mut app = SqliteUpDown { exec };
    CreateIfNotExists::new().exec(&mut app).await?;

    execute(&mut app.exec, "CREATE TABLE tern_sqlite_ud_c (x INTEGER)").await?;
    let set = app.migration_set();
    let err = Apply::new(ApplyArgs::new().all(), set)
        .exec(&mut app)
        .await
        .unwrap_err();
    assert_eq!(versions(err.partial().to_vec()), ["V1", "V2"]);

    execute(&mut app.exec, "DROP TABLE tern_sqlite_ud_a").await?;
    let set = app.migration_set();
    let err = Revert::new(RevertArgs::new().to(1), set)
        .exec(&mut app)
        .await
        .unwrap_err();
    assert_eq!(versions(err.partial().to_vec()), ["V2"]);
    Ok(())
}

async fn execute(
    exec: &mut SqlxSqliteExecutor,
    sql: &'static str,
) -> TernResult<()> {
    sqlx::query(sql)
        .execute(exec.inner_mut())
        .await
        .map(drop)
        .map_err(TernError::exec_err)
}

fn versions(results: impl IntoIterator<Item = OpSuccess>) -> Vec<String> {
    results
        .into_iter()
        .map(|m| {
            let out = m.to_string();
            let version = out.split_whitespace().find(|w| w.contains('V'));
            version.unwrap_or_default().to_string()
        })
        .collect()
}
