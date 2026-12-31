use tern::TernApp;
use tern::error::{TernError, TernResult};
use tern::executor::{ConnStr, SqlxPgExecutor, sqlx};
use tern::operation::{
    Apply, ApplyArgs, CreateIfNotExists, List, ListArgs, OpError,
    Operation as _, Revert, RevertArgs,
};

mod migrations;

#[derive(TernApp)]
#[tern(source = crate::migrations::plain, table = "_tern_pg_plain_history")]
pub struct PgPlain {
    #[tern(executor_via)]
    exec: SqlxPgExecutor,
}

#[derive(TernApp)]
#[tern(source = crate::migrations::updown, table = "_tern_pg_updown_history")]
pub struct PgUpDown {
    #[tern(executor_via)]
    exec: SqlxPgExecutor,
}

fn conn_str() -> TernResult<ConnStr> {
    ConnStr::from_env("PG_DATABASE_URL")
}

async fn count(exec: &mut SqlxPgExecutor, sql: String) -> TernResult<i64> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(exec.inner_mut())
        .await
        .map_err(TernError::exec_err)
}

async fn table_exists(
    exec: &mut SqlxPgExecutor,
    table: &str,
) -> TernResult<bool> {
    let sql = format!(
        "SELECT count(*) FROM pg_tables WHERE tablename = '{table}' \
         AND schemaname = current_schema()"
    );
    count(exec, sql).await.map(|n| n == 1)
}

#[tokio::test]
#[ignore = "requires PG_DATABASE_URL for an empty database"]
async fn plain_applies_all() -> Result<(), OpError> {
    let exec = SqlxPgExecutor::new(&conn_str()?).await?;
    let mut app = PgPlain { exec };
    CreateIfNotExists::new().exec(&mut app).await?;

    let set = app.migration_set();
    let listed = List::new(ListArgs::new(), set).exec(&mut app).await?;
    let queries = listed.into_iter().map(|m| m.to_string()).collect::<Vec<_>>();
    assert!(queries[0].contains("CREATE TABLE tern_pg_plain"));
    assert!(queries[1].contains("Query pending resolution"));

    let set = app.migration_set();
    Apply::new(ApplyArgs::new().all(), set).exec(&mut app).await?;

    let rows = "SELECT count(*) FROM tern_pg_plain".to_string();
    assert_eq!(count(&mut app.exec, rows).await?, 5);
    let history = "SELECT count(*) FROM _tern_pg_plain_history".to_string();
    let size = app.migration_set().size() as i64;
    assert_eq!(count(&mut app.exec, history).await?, size);
    Ok(())
}

#[tokio::test]
#[ignore = "requires PG_DATABASE_URL for an empty database"]
async fn updown_applies_and_reverts() -> Result<(), OpError> {
    let tables =
        ["tern_pg_ud_a", "tern_pg_ud_b1", "tern_pg_ud_b2", "tern_pg_ud_c"];
    let exec = SqlxPgExecutor::new(&conn_str()?).await?;
    let mut app = PgUpDown { exec };
    CreateIfNotExists::new().exec(&mut app).await?;

    let set = app.migration_set();
    Apply::new(ApplyArgs::new().all(), set).exec(&mut app).await?;
    for table in tables {
        assert!(table_exists(&mut app.exec, table).await?, "missing {table}");
    }
    let rows = "SELECT count(*) FROM tern_pg_ud_c".to_string();
    assert_eq!(count(&mut app.exec, rows).await?, 2);

    let set = app.migration_set();
    Revert::new(RevertArgs::new().to(1), set).exec(&mut app).await?;
    for table in tables {
        assert!(!table_exists(&mut app.exec, table).await?, "found {table}");
    }
    let history = "SELECT count(*) FROM _tern_pg_updown_history".to_string();
    assert_eq!(count(&mut app.exec, history).await?, 0);
    Ok(())
}
