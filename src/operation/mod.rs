//! Migration operations.
//!
//! This module contains the trait [`Operation`], which represents some action
//! taken with a migration context and source, for example the [`Apply`]
//! operation for applying migrations, or [`List`] for listing available ones.
//!
//! An `Operation` returns the result in an [`OpResult`].  The `Ok` and `Err`
//! sides of this result hold any successful results there were before an error.
//!
//! # Usage
//!
//! Apply all available unapplied migrations from migration source:
//!
//! ```rust,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! use tern::executor::SqlxSqliteExecutor;
//! use tern::operation::ApplyArgs;
//! use tern::{Tern, TernApp};
//!
//! #[derive(TernApp)]
//! #[tern(source = crate::migrations)]
//! pub struct MyTernApp {
//!     #[tern(executor_via)]
//!     exec: SqlxSqliteExecutor,
//! }
//!
//! # #[tokio::main]
//! # async fn main() -> Result<(), tern::operation::OpError> {
//! // Initialize the app:
//! let app = MyTernApp { exec: SqlxSqliteExecutor::new(":memory:").await? };
//! let tern = Tern::new(app);
//!
//! // Create the migration history table if it doesn't exist:
//! tern.create_history_table().await?;
//!
//! // Set the parameters of the `Apply` operation.
//! // The `.all` method says to apply all migrations in the local source that
//! // do not exist in the migration history table, i.e., all unapplied ones.
//! let args = ApplyArgs::new().all();
//!
//! // Run the operation:
//! let result = tern.apply(args).await;
//! # assert!(result.is_ok());
//!
//! // `result` is an `OpResult`.  An `OpResult` has any successful results that
//! // happened before in both `Ok` and `Err` sides.  Both have a `Display` that
//! // renders the value
//! match result {
//!     Ok(complete) => println!("{complete}"),
//!     Err(e) => println!("error: {e}"),
//! }
//! #     Ok(())
//! # }
//! ```
use tern_core::context::MigrationContext;

mod apply;
pub use apply::{Apply, ApplyArgs};

mod create_if_not_exists;
pub use create_if_not_exists::CreateIfNotExists;

mod drop_if_exists;
pub use drop_if_exists::DropIfExists;

mod list;
pub use list::{List, ListArgs};

mod result;
pub use result::{OpComplete, OpError, OpResult, OpSuccess};

mod revert;
pub use revert::{Revert, RevertArgs};

/// An operation related to migrations.
pub trait Operation<Ctx: MigrationContext> {
    /// Execute the operation.
    fn exec(self, ctx: &mut Ctx) -> impl Future<Output = OpResult> + Send;
}
