use std::marker::PhantomData;
use tern_core::context::{MigrationContext, MigrationExecutor as _};
use tern_core::error::TernError;

use crate::operation::Operation;
use crate::operation::result::{OpComplete, OpResult};

/// An operation for creating a `tern` project and history table.
#[derive(Debug)]
pub struct CreateIfNotExists<Ctx>(PhantomData<Ctx>);

impl<Ctx: MigrationContext> CreateIfNotExists<Ctx> {
    /// New `CreateIfNotExists` operation.
    pub fn new() -> Self {
        Self::default()
    }
}

impl<Ctx> Default for CreateIfNotExists<Ctx> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<Ctx: MigrationContext> Operation<Ctx> for CreateIfNotExists<Ctx> {
    async fn exec(self, ctx: &mut Ctx) -> OpResult {
        let history = ctx.history_table();
        let exec = ctx.executor_mut();
        if exec.history_exists(history).await? {
            Err(TernError::History(
                "init history failed: history table exists",
            ))?;
        };
        exec.create_if_not_exists(history).await?;
        tracing::debug!(namespace = %history, "created history table");
        Ok(OpComplete::default())
    }
}
