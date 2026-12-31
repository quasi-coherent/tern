//! Testing utilities
//!
//! With the `testing` feature enabled, migrations can be tested in an isolated
//! database that is created for the test and dropped after it.
//!
//! # Usage
//!
//! Derive `TernTest` for a type having a field that is the `AppOptions` of the
//! app to test:
//!
//! ```rust,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! # mod my_tern_app {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/my_tern_app.rs"));
//! # }
//! # use my_tern_app::MyTernApp;
//! use my_tern_app::MyTernAppOptions;
//! use tern::TernTest;
//!
//! #[derive(TernTest)]
//! #[tern(env = "DATABASE_URL")]
//! struct MyTernAppTest {
//!     #[tern(options_via)]
//!     opts: MyTernAppOptions,
//! }
//!
//! impl MyTernAppTest {
//!     fn new() -> Self {
//!         Self { opts: MyTernAppOptions { some_value: None } }
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! The base database URL comes from the environment variable `env`, or from
//! `TT_DB_URL` if that is not set or `env` is omitted.  Use `db_url = "..."` to
//! provide the URL itself instead.  The user it connects with needs to be able
//! to create databases.
//!
//! Then `#[tern::test]` takes a value of this type and, optionally, what to run
//! before the test body:
//!
//! ```rust,no_run,test_harness,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! # mod my_tern_app {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/my_tern_app.rs"));
//! # }
//! # use my_tern_app::{MyTernApp, MyTernAppOptions};
//! # #[derive(tern::TernTest)]
//! # #[tern(env = "DATABASE_URL")]
//! # struct MyTernAppTest {
//! #     #[tern(options_via)]
//! #     opts: MyTernAppOptions,
//! # }
//! # impl MyTernAppTest {
//! #     fn new() -> Self {
//! #         Self { opts: MyTernAppOptions { some_value: None } }
//! #     }
//! # }
//! use tern::testing::TernTestSuite;
//!
//! /// Runs all up migrations.  This is the default.
//! #[tern::test(MyTernAppTest::new(), apply)]
//! async fn applies(t: &TernTestSuite<MyTernAppTest>) {}
//!
//! /// Runs all up migrations, then all down migrations if there are any.
//! #[tern::test(MyTernAppTest::new(), revert)]
//! async fn reverts(t: &TernTestSuite<MyTernAppTest>) {}
//! ```
//!
//! A test can also run a directory of migrations as additional setup:
//!
//! ```rust,ignore
//! /// Runs all up migrations, then the ones in the `setup` directory, before
//! /// running the test body.
//! #[tern::test(MyTernAppTest::new(), setup = "tests/sql/setup_0")]
//! async fn with_setup(t: &TernTestSuite<MyTernAppTest>) {
//!     // Connect to this test's database with `t.test_conn()`.
//! }
//! ```
//!
//! Files in a `setup` directory are named the same way as migrations, with
//! versions starting from 1.
//!
//! A test that fails prints the result of its migrations. To also keep its
//! database, add `keep_db`, as in `#[tern(keep_db, env = "DATABASE_URL")]`, or
//! set `TT_KEEP_DB=1` in the environment.  Failed tests will print the full
//! database URL where the failed test ran. The database will need to be dropped
//! by hand afterwards.
use tern_core::context::{
    ConnStr, HistoryRelid, MigrationContext, MigrationExecutor,
};
use tern_core::error::TernResult;
use tern_core::migration::migration_set::MigrationSet;
use tern_core::{AppOptions, TernApp};
use tern_executor::testing::TestConn;

use crate::operation::{Apply, ApplyArgs, OpResult, Operation, RevertArgs};
use crate::run::Tern;

pub use tern_executor::testing::TestExecutor;

// Default environment variable key containing a connection string for a test
// invocation.
const TT_DB_URL: &str = "TT_DB_URL";
// Environment variable key indicating whether the test database should be kept
// on error.
const TT_KEEP_DB: &str = "TT_KEEP_DB";

/// Construct a testing environment for an app.
pub trait TernTest
where
    <Self::App as MigrationContext>::Executor: TestExecutor,
{
    /// App to use for testing.
    type App: TernApp;

    /// Options to build the `TernApp`.
    type Options: AppOptions<App = Self::App> + Clone;

    /// Create options to build the app.
    fn new_options(&self) -> Self::Options;
}

/// Test runner for `tern` apps.
pub struct TernTestSuite<T: TernTest> {
    options: T::Options,
    conn: TestConn,
}

impl<T> TernTestSuite<T>
where
    T: TernTest + 'static,
    <T::App as MigrationContext>::Executor: TestExecutor,
{
    /// New `tern` test suite runner.
    pub fn new(t: &T, base_url: &str) -> TernResult<Self> {
        let conn = TestConn::new(base_url)?;
        let options = t.new_options();
        Ok(Self { options, conn })
    }

    async fn init(&self) -> TernResult<Tern<T::App>> {
        let mut base_exec = <T::App as MigrationContext>::Executor::connect(
            self.conn.base_conn(),
        )
        .await?;
        base_exec.create_database(self.conn.testdb_name()).await?;
        let app =
            Tern::from_options(self.conn.test_conn(), self.options.clone())
                .await?;
        app.create_history_table().await?;
        Ok(app)
    }

    /// Return a reference to this test database's connection string.
    pub fn test_conn(&self) -> &ConnStr {
        self.conn.test_conn()
    }

    /// Apply the native migration set for the [`TernApp`].
    pub async fn apply(&self) -> OpResult {
        let app = self.init().await?;
        let args = ApplyArgs::default().all();
        app.apply(args).await
    }

    /// Apply the native migration set for the [`TernApp`], then revert them.
    ///
    /// Nothing is reverted if the app does not have down migrations.
    pub async fn apply_then_revert(&self) -> OpResult {
        let app = self.init().await?;

        let apply_args = ApplyArgs::default().all();
        let mut result = app.apply(apply_args).await?;

        let revert_args = RevertArgs::default().to(1);
        let revert = app.revert(revert_args).await?;

        result.extend(revert);
        Ok(result)
    }

    /// Set up a database state for a test.
    ///
    /// This applies the native migration set for the [`TernApp`] and then runs
    /// the queries in `set`.
    pub async fn run_setup(&self, set: MigrationSet<T::App>) -> OpResult {
        let app = self.init().await?;

        let mut setup = SetupContext::new(self).await?;
        let history = setup.history_table();
        setup.executor_mut().create_if_not_exists(history).await?;

        let apply_args = ApplyArgs::default().all();
        let mut result = app.apply(apply_args).await?;

        let apply = Apply::new(apply_args, set)
            .history(history)
            .exec(&mut setup.app)
            .await?;
        result.extend(apply);
        Ok(result)
    }

    /// Drop the test database.
    pub async fn drop_database(&self) -> TernResult<()> {
        let mut exec = <T::App as MigrationContext>::Executor::connect(
            self.conn.base_conn(),
        )
        .await?;
        exec.drop_database(self.conn.testdb_name()).await
    }
}

// Ad-hoc `MigrationContext` for the "setup" migration set.
struct SetupContext<T: TernTest> {
    app: T::App,
}

impl<T> SetupContext<T>
where
    T: TernTest + 'static,
    <T::App as MigrationContext>::Executor: TestExecutor,
{
    async fn new(t: &TernTestSuite<T>) -> TernResult<Self> {
        let conn = t.test_conn();
        let exec =
            <T::App as MigrationContext>::Executor::connect(conn).await?;
        Ok(Self { app: t.options.connect(exec).await? })
    }
}

impl<T> MigrationContext for SetupContext<T>
where
    T: TernTest,
{
    type Executor = <T::App as MigrationContext>::Executor;

    fn executor_mut(&mut self) -> &mut Self::Executor {
        self.app.executor_mut()
    }

    fn history_table(&self) -> HistoryRelid {
        let tbl = self.app.history_table();
        if let Some(sch) = tbl.relschema() {
            HistoryRelid::new("__tern_test_setup").set_relschema(sch)
        } else {
            HistoryRelid::new("__tern_test_setup")
        }
    }
}

// Symbols needed by proc macros.
#[doc(hidden)]
pub mod private {
    use tern_core::context::{ConnStr, MigrationContext};
    use tern_core::error::{TernError, TernResult};
    use tern_executor::testing::runtime;
    use tokio::runtime::Runtime;

    use crate::operation::{OpComplete, OpResult};
    use crate::testing::{TT_DB_URL, TT_KEEP_DB};

    pub use tern_executor::testing::TestExecutor;

    pub use crate::testing::{TernTest, TernTestSuite};

    /// Read the base connection string from the environment.
    pub fn base_url_from_env(key: &str) -> TernResult<ConnStr> {
        std::env::var(key)
            .or(std::env::var(TT_DB_URL))
            .map(ConnStr::new)
            .map_err(|e| {
                TernError::Invalid(format!("test database URL `{key}`: {e}"))
            })
    }

    fn keep_db_from_env() -> bool {
        std::env::var(TT_KEEP_DB)
            .is_ok_and(|v| !matches!(v.as_str(), "" | "0" | "false"))
    }

    /// Run `migrate` and then `body` with a new test database.
    ///
    /// The database is dropped afterwards, unless the test failed and either
    /// `keep_db` or the environment says to keep it.
    pub fn run_test<T, M, F>(
        t: T,
        base_url: TernResult<ConnStr>,
        keep_db: bool,
        migrate: M,
        body: F,
    ) where
        T: TernTest + 'static,
        <T::App as MigrationContext>::Executor: TestExecutor,
        M: AsyncFnOnce(&TernTestSuite<T>) -> OpResult,
        F: AsyncFnOnce(&TernTestSuite<T>),
    {
        let rt = runtime();
        let suite = base_url
            .and_then(|url| TernTestSuite::new(&t, &url))
            .unwrap_or_else(|e| panic!("failed test setup: {e}"));
        let mut teardown = Teardown {
            rt: &rt,
            suite: &suite,
            keep_db: keep_db || keep_db_from_env(),
            complete: None,
        };

        match rt.block_on(migrate(&suite)) {
            Ok(complete) => teardown.complete = Some(complete),
            Err(e) => panic!("test migrations failed:\n{e}"),
        }
        rt.block_on(body(&suite));
    }

    // Cleans up when dropped so that it also happens if the test panics.
    struct Teardown<'a, T>
    where
        T: TernTest + 'static,
        <T::App as MigrationContext>::Executor: TestExecutor,
    {
        rt: &'a Runtime,
        suite: &'a TernTestSuite<T>,
        keep_db: bool,
        // Result of the migrations if they succeeded.
        complete: Option<OpComplete>,
    }

    impl<T> Drop for Teardown<'_, T>
    where
        T: TernTest + 'static,
        <T::App as MigrationContext>::Executor: TestExecutor,
    {
        fn drop(&mut self) {
            let failed = std::thread::panicking();
            if failed {
                // A migration error is already in the panic message.
                if let Some(complete) = &self.complete {
                    eprintln!("{complete}");
                }
                if self.keep_db {
                    let url: &str = self.suite.test_conn();
                    eprintln!("{TT_DB_URL}={url}");
                    return;
                }
            }
            if let Err(e) = self.rt.block_on(self.suite.drop_database()) {
                let msg = format!("failed to drop the test database: {e}");
                // Panicking again while unwinding would abort.
                if failed {
                    eprintln!("{msg}");
                } else {
                    panic!("{msg}");
                }
            }
        }
    }
}
