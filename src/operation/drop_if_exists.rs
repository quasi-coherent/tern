use std::marker::PhantomData;
use tern_core::context::{MigrationContext, MigrationExecutor as _};

use crate::operation::Operation;
use crate::operation::result::{OpComplete, OpResult};

/// An operation dropping the history table.
#[derive(Debug)]
pub struct DropIfExists<Ctx>(PhantomData<Ctx>);

impl<Ctx: MigrationContext> DropIfExists<Ctx> {
    /// New `Drop` operation.
    pub fn new() -> Self {
        Self::default()
    }
}

impl<Ctx> Default for DropIfExists<Ctx> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<Ctx: MigrationContext> Operation<Ctx> for DropIfExists<Ctx> {
    async fn exec(self, ctx: &mut Ctx) -> OpResult {
        let history = ctx.history_table();
        let exec = ctx.executor_mut();
        if !exec.history_exists(history).await? {
            tracing::warn!(namespace = %history, "history table does not exist");
            return Ok(OpComplete::default());
        }
        exec.drop_if_exists(history).await?;
        tracing::debug!(namespace = %history, "dropped history table");
        Ok(OpComplete::default())
    }
}
