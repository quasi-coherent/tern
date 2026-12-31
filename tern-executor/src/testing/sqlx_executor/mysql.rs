use sqlx::{AssertSqlSafe, Executor as _};
use tern_core::error::TernResult;

use crate::sqlx_executor::{SqlxError, SqlxMySqlExecutor};
use crate::testing::TestExecutor;

impl TestExecutor for SqlxMySqlExecutor {
    async fn create_database(&mut self, dbname: &str) -> TernResult<()> {
        let query = format!("CREATE DATABASE `{dbname}`;");
        tracing::trace!(%query, "running query");
        self.inner_mut()
            .execute(sqlx::raw_sql(AssertSqlSafe(query)))
            .await
            .map_err(SqlxError::from)?;
        Ok(())
    }

    async fn drop_database(&mut self, dbname: &str) -> TernResult<()> {
        let query = format!("DROP DATABASE IF EXISTS `{dbname}`;");
        tracing::trace!(%query, "running query");
        self.inner_mut()
            .execute(sqlx::raw_sql(AssertSqlSafe(query)))
            .await
            .map_err(SqlxError::from)?;
        Ok(())
    }
}
