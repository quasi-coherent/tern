//! # tern-core
//!
//! This crate contains the core API for `tern`.  It is not meant to be used
//! directly.  See the [homepage](https://github.com/quasi-coherent/tern) or the
//! main [crate](https://crates.io/crates/tern) for more.
#![warn(missing_docs)]
use futures_core::Future;

pub mod context;
use context::MigrationContext;
pub mod error;
use error::TernResult;
pub mod migration;
use migration::migration_set::MigrationSet;
pub mod query;

/// A runnable migration application.
pub trait TernApp: MigrationContext + Sized {
    /// Return a [`MigrationSet`] for this app.
    fn migration_set(&mut self) -> MigrationSet<Self>;
}

/// A value that can build a `TernApp`.
pub trait AppOptions {
    /// The app these options build.
    type App: TernApp;

    /// Initialize from these options and the app's associated executor.
    fn connect(
        &self,
        exec: <Self::App as MigrationContext>::Executor,
    ) -> impl Future<Output = TernResult<Self::App>> + Send;
}
