//! # tern
//!
//! Is a library and framework to create runnable migration applications.  A
//! `tern` application allows ordinary, static `.sql` migrations as well as ones
//! defined dynamically in Rust.  These migrations, and operations with them,
//! are intrinsic to the application.  A `tern` app is created simply by using a
//! set of macros provided by the crate.
//!
//! The main interface, [`TernApp`], is what turns into a runnable application.
//! It has two required components:
//! 1. The set of migrations, represented by the type [`MigrationSet`].
//! 2. A user-defined migration context that has the capability to run standard
//!    migration operations.
//!
//! # Usage
//!
//! The set of migrations is created using the `migration_source` macro:
//!
//! ```rust,ignore
//! use crate::MyTernApp;
//!
//! tern::migration_source!(MyTernApp);
//! ```
//!
//! This would be invoked either in the file `src/migrations/mod.rs` or
//! `src/migrations.rs` if the migration source files were contained in the
//! directory `src/migrations`.
//!
//! In this example, `MyTernApp` is the user-defined migration context that
//! derives `TernApp`:
//!
//! ```rust,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! use tern::executor::SqlxSqliteExecutor;
//! use tern::{TernApp, TernResult};
//!
//! #[derive(TernApp)]
//! #[tern(source = crate::migrations, table = "__my_app_migration_history")]
//! pub struct MyTernApp {
//!     #[tern(executor_via)]
//!     exec: SqlxSqliteExecutor,
//!     // Some particular value to use in building or running migrations.
//!     some_value: Option<String>,
//! }
//!
//! impl MyTernApp {
//!     pub async fn new<T: Into<String>>(value: T) -> TernResult<Self> {
//!         Ok(Self {
//!             exec: SqlxSqliteExecutor::new(":memory:").await?,
//!             some_value: Some(value.into()),
//!         })
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! The `source` attribute is the path to the module containing the
//! `migration_source` reference.  Optionally, the `schema` and `table`
//! attributes can be used to specify where the migration history table should
//! be created.
//!
//! Hand this to the [`Tern`] container to create a runnable value:
//!
//! ```rust,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! # mod my_tern_app {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/my_tern_app.rs"));
//! # }
//! use my_tern_app::MyTernApp;
//! use tern::Tern;
//! use tern::operation::ApplyArgs;
//!
//! #[tokio::main]
//! async fn main() {
//!     let app = MyTernApp::new("blah").await.unwrap();
//!     let tern = Tern::new(app);
//!
//!     // Create the migration history table if it doesn't exist:
//!     tern.create_history_table().await.unwrap();
//!
//!     // Apply all unapplied migrations:
//!     let args = ApplyArgs::new().all();
//!
//!     // Run this operation and print the results:
//!     match tern.apply(args).await {
//!         Ok(success) => println!("{success}"),
//!         Err(e) => {
//!             println!("error: {e}");
//!             std::process::exit(1);
//!         }
//!     }
//! }
//! ```
//!
//! # Migrations
//!
//! The `migration_source` macro turns a directory of migration files into the
//! `MigrationSet` value needed by a `tern` application.  This directory may
//! contain a mix of `.sql` and `.rs` files that adhere to the following
//! conventions:
//! - Filenames must match the regex pattern `^(V|U|D)(\d+)__(\w+)\.(sql|rs)$`.
//! - The version numbers in the filenames form a contiguous set of integers
//!   starting at 1.
//! - All migrations start with V or all migrations come in U/D pairs sharing
//!   the same version and name.
//!
//! See the [migration] documentation for more.
//!
//! # Feature flags
//!
//! `tern` has several feature flags that enable different functionality.
//!
//! - Enabling migration executors:
//!   * `sqlx_mysql`: Enable `tern::executor::SqlxMySqlExecutor`.
//!   * `sqlx_postgres`: Enable `tern::executor::SqlxPgExecutor`.
//!   * `sqlx_sqlite`: Enable `tern::executor::SqlxSqliteExecutor`.
//! - `cli`: Integration with `clap` -- see the [documentation][mod-cli].
//! - `testing`: Enable testing utilities -- see the [documentation][mod-test].
//!
//! [`MigrationSet`]: crate::migration::MigrationSet
//! [`MigrationExecutor`]: crate::executor::MigrationExecutor
//! [mod-cli]: crate::run::cli
//! [mod-test]: crate::testing
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]
pub use tern_core::context::MigrationContext;
pub use tern_core::error::{self as error, TernError, TernResult};
pub use tern_core::{AppOptions, TernApp};

pub mod executor;

pub mod migration;
pub use migration::{Migration, Query};

pub mod operation;

mod run;
pub use run::Tern;
#[cfg(feature = "cli")]
#[cfg_attr(docsrs, doc(cfg(feature = "cli")))]
#[doc(inline)]
pub use run::cli::{self as cli, TernCli};

#[doc(hidden)]
extern crate tern_derive;
pub use tern_derive::{Migration, TernApp, migration_source};
#[cfg(feature = "testing")]
#[cfg_attr(docsrs, doc(cfg(feature = "testing")))]
pub use tern_derive::{TernTest, test};

#[cfg(feature = "testing")]
pub mod testing;

// Symbols needed by proc macros.
#[doc(hidden)]
pub mod private {
    pub use futures_core::future::BoxFuture;
    pub use tern_core::context::{ConnStr, HistoryRelid, MigrationContext};
    pub use tern_core::error::TernResult;
    pub use tern_core::migration::MigrationId;
    pub use tern_core::migration::migration_set::{
        MigrationSet, MigrationSetBuilder,
    };
    pub use tern_core::migration::resolve::{DynamicMigration, ResolveQuery};
    pub use tern_core::query::Query;
    pub use tern_core::{AppOptions, TernApp};
}
