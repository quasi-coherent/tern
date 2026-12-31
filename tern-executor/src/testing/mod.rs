use futures_core::Future;
use tern_core::context::MigrationExecutor;
use tern_core::error::TernResult;

mod conn;
pub use conn::TestConn;

#[cfg(feature = "_sqlx")]
pub mod sqlx_executor;

/// An executor that can provision a test database.
pub trait TestExecutor: MigrationExecutor {
    /// Provision a test database.
    fn create_database(
        &mut self,
        dbname: &str,
    ) -> impl Future<Output = TernResult<()>> + Send;

    /// Drop the provisioned test database.
    fn drop_database(
        &mut self,
        dbname: &str,
    ) -> impl Future<Output = TernResult<()>> + Send;
}

pub fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("failed to build the tern test runtime")
}
