//! Executor types.
//!
//! This module contains [`MigrationExecutor`] and related types.  This is a
//! trait exposing the methods for lower level database interactions needed
//! during migration tasks.
//!
//! # Usage
//!
//! The `TernApp` macro
//!
//! ```rust,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! use tern::executor::SqlxSqliteExecutor;
//! use tern::TernApp;
//!
//! #[derive(TernApp)]
//! #[tern(source = crate::migrations)]
//! pub struct MyTernApp {
//!     #[tern(executor_via)]
//!     exec: SqlxSqliteExecutor,
//! }
//! # fn main() {}
//! ```
//!
//! exposes the `executor_via` attribute.  This points to a type that implements
//! the executor interface, which provides the lower level database interaction
//! required during common operations.  This module exports implementations of
//! this trait for third-party crates.
//!
//! A user may choose an executor by enabling the corresponding Cargo feature.
//! The executor types expose the underlying database client to be able to
//! integrate with existing applications.
pub use tern_core::context::{ConnStr, HistoryRelid, MigrationExecutor};

#[cfg(feature = "_sqlx")]
pub use tern_executor::sqlx_executor::SqlxError;
#[cfg(feature = "_sqlx")]
pub extern crate sqlx;

#[cfg(feature = "sqlx_mysql")]
#[cfg_attr(docsrs, doc(cfg(feature = "sqlx_mysql")))]
pub use tern_executor::sqlx_executor::{
    SqlxMySqlExecutor, SqlxMySqlExecutorOptions,
};

#[cfg(feature = "sqlx_postgres")]
#[cfg_attr(docsrs, doc(cfg(feature = "sqlx_postgres")))]
pub use tern_executor::sqlx_executor::{SqlxPgExecutor, SqlxPgExecutorOptions};

#[cfg(feature = "sqlx_sqlite")]
#[cfg_attr(docsrs, doc(cfg(feature = "sqlx_sqlite")))]
pub use tern_executor::sqlx_executor::{
    SqlxSqliteExecutor, SqlxSqliteExecutorOptions,
};
