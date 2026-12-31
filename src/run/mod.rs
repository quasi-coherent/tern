use tern_core::context::{ConnStr, MigrationExecutor};
use tern_core::error::TernResult;
use tern_core::{AppOptions, TernApp};
use tokio::sync::Mutex;

use crate::operation::{self as op, OpResult, Operation as _};

#[cfg(feature = "cli")]
pub mod cli;

/// Tern app container.
///
/// `Tern` wraps a [`TernApp`] and exposes operations on its migration set,
/// turning it into a runnable value.
#[derive(Debug)]
pub struct Tern<T>(pub(crate) Mutex<T>);

impl<T> Tern<T>
where
    T: TernApp + 'static,
{
    /// New `Tern` app runner.
    pub fn new(inner: T) -> Tern<T>
    where
        T: TernApp + 'static,
    {
        Tern(Mutex::new(inner))
    }

    /// Initialize from an `AppOptions`.
    pub async fn from_options<C>(conn: &ConnStr, opts: C) -> TernResult<Tern<T>>
    where
        C: AppOptions<App = T>,
    {
        let exec = <T::Executor as MigrationExecutor>::connect(conn).await?;
        opts.connect(exec).await.map(Self::new)
    }

    /// Get a mutable borrow of the `TernApp`.
    pub fn get_mut(&mut self) -> &mut T {
        self.0.get_mut()
    }

    /// Consume the `Tern` container, returning the inner `TernApp`.
    pub fn into_inner(self) -> T {
        self.0.into_inner()
    }

    /// `CreateIfNotExists` operation.
    pub async fn create_history_table(&self) -> OpResult {
        let mut app = self.0.lock().await;
        op::CreateIfNotExists::default().exec(&mut *app).await
    }

    /// `DropIfExists` operation.
    pub async fn drop_history_table(&self) -> OpResult {
        let mut app = self.0.lock().await;
        op::DropIfExists::default().exec(&mut *app).await
    }

    /// `List` operation.
    pub async fn list(&self, args: op::ListArgs) -> OpResult {
        let mut app = self.0.lock().await;
        let set = app.migration_set();
        op::List::new(args, set).exec(&mut *app).await
    }

    /// `Apply` operation.
    pub async fn apply(&self, args: op::ApplyArgs) -> OpResult {
        let mut app = self.0.lock().await;
        let set = app.migration_set();
        op::Apply::new(args, set).exec(&mut *app).await
    }

    /// `Revert` operation.
    pub async fn revert(&self, args: op::RevertArgs) -> OpResult {
        let mut app = self.0.lock().await;
        let set = app.migration_set();
        op::Revert::new(args, set).exec(&mut *app).await
    }

    /// Run a generic operation over this context.
    pub async fn run_operation<P>(&self, op: P) -> OpResult
    where
        P: op::Operation<T>,
    {
        let mut app = self.0.lock().await;
        op.exec(&mut *app).await
    }
}
