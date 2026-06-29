use tern_core::error::TernResult;

use crate::sqlx_executor::SqlxSqliteExecutor;
use crate::testing::TestExecutor;

impl TestExecutor for SqlxSqliteExecutor {
    async fn create_database(&mut self, _: &str) -> TernResult<()> {
        // Created on connection
        Ok(())
    }

    async fn drop_database(&mut self, _: &str) -> TernResult<()> {
        Ok(())
    }
}
