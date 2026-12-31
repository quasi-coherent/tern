//! CLI for `tern`.
//!
//! With the `cli` feature enabled, a `TernApp` can be turned into a [`clap`]
//! CLI program.
//!
//! # Usage
//!
//! In order for a `TernApp` to become a CLI, it needs to be constructed from
//! options on the command line.  A user can provide an implementation of the
//! [`AppOptions`] trait for this.
//!
//! ```rust,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! use tern::cli::Args;
//! use tern::executor::SqlxSqliteExecutor;
//! use tern::{AppOptions, TernApp, TernResult};
//!
//! #[derive(TernApp)]
//! #[tern(source = crate::migrations, table = "__my_app_migration_history")]
//! pub struct MyTernApp {
//!     #[tern(executor_via)]
//!     exec: SqlxSqliteExecutor,
//!     some_value: Option<String>,
//! }
//!
//! #[derive(Args, Clone, Debug)]
//! struct MyTernAppOptions {
//!     /// Some value to build `MyTernApp`
//!     #[arg(long, short = 'v')]
//!     some_value: Option<String>,
//! }
//!
//! impl AppOptions for MyTernAppOptions {
//!     type App = MyTernApp;
//!
//!     async fn connect(&self, exec: SqlxSqliteExecutor) -> TernResult<MyTernApp> {
//!         Ok(MyTernApp { exec, some_value: self.some_value.clone() })
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! Now [`TernCli`] can be used to turn the `TernApp` into a CLI:
//!
//! ```rust,no_run,standalone_crate
//! # mod migrations {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/migrations/mod.rs"));
//! # }
//! # mod my_tern_app {
//! #     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/_docs/my_tern_app.rs"));
//! # }
//! # use my_tern_app::MyTernApp;
//! use my_tern_app::MyTernAppOptions;
//! use tern::TernCli;
//!
//! #[tokio::main]
//! async fn main() {
//!     let cli = TernCli::new::<MyTernAppOptions>().await.unwrap();
//!
//!     match cli.run().await {
//!         Ok(success) => println!("{success}"),
//!         Err(e) => {
//!             println!("error: {e}");
//!             std::process::exit(1);
//!         }
//!     }
//! }
//! ```
//!
//! The compiled binary's command line interface explains usage in its help
//! menu:
//!
//! ```console
//! > $ my-tern-app --help
//! tern
//!
//! Usage: my-tern-app [OPTIONS] <COMMAND>
//!
//! Commands:
//!   migrate  Operations to migrate the state of the database
//!   history  Operate on or with the migration history table
//!   source   Metadata-only operations with the migration source
//!   help     Print this message or the help of the given subcommand(s)
//!
//! Options:
//!   -D, --database-url <DATABASE_URL>  The full database URL [env: DATABASE_URL=]
//!   -v, --some-value <SOME_VALUE>      Some value to build the `MyTernApp` runner
//!   -h, --help                         Print help
//! ```
//!
//! [`clap`]: https://docs.rs/clap/latest/clap
//! [`AppOptions`]: tern_core::AppOptions
#![allow(missing_docs)]
use clap::builder::styling::{AnsiColor, Styles};
use std::fmt::{self, Formatter};
use tern_core::context::ConnStr;
use tern_core::error::{TernError, TernResult};
use tern_core::{AppOptions, TernApp};

use crate::operation::{self as op, OpResult};
use crate::run::Tern;

pub use clap::{ArgGroup, Args, Command, Parser, Subcommand, ValueEnum};

// _Not_ CARGO_PKG_NAME, which is _this_ crate.
//
// Unfortunately there isn't a way to get author, version, etc. for the
// other things that a clap parser can display in help menus and so on...
// At least as far as I can tell.  There are proc macro crates in varying forms
// of "abandoned toy project" but we can't use proc macros because where we're
// using this is in the proc macros from `clap`.
const USER_CRATE: &str = env!("CARGO_CRATE_NAME");

const HELP_STYLES: Styles = Styles::styled()
    .header(AnsiColor::Blue.on_default().bold())
    .usage(AnsiColor::Blue.on_default().bold())
    .literal(AnsiColor::White.on_default())
    .placeholder(AnsiColor::Green.on_default());

/// A `TernApp` in CLI form.
pub struct TernCli<T>(Tern<T>, Cmd);

impl<T> TernCli<T>
where
    T: TernApp + 'static,
{
    /// Create the CLI version of a `TernApp`.
    pub async fn new<C>() -> TernResult<TernCli<T>>
    where
        C: Args + AppOptions<App = T>,
    {
        let Opt { command, conn, options } = Opt::<C>::parse();
        let conn = conn.get_db_url()?;
        let app = Tern::from_options(&conn, options).await?;
        Ok(TernCli(app, command))
    }

    /// Run the command parsed from CLI options with the given tern app.
    pub async fn run(self) -> OpResult {
        match self.1 {
            Cmd::History(hist) => hist.run_history(&self.0).await,
            Cmd::Migrate(mig) => mig.run_migrate(&self.0).await,
            Cmd::Source(src) => src.run_source(&self.0).await,
        }
    }
}

/// Option to provide a connection string for the target database.
#[derive(Clone, Args)]
pub struct ConnOpt {
    /// The full database URL.
    #[arg(long, short = 'D', env)]
    database_url: Option<ConnStr>,
}

impl ConnOpt {
    fn get_db_url(&self) -> TernResult<ConnStr> {
        self.database_url.clone().ok_or_else(|| {
            TernError::Invalid(
                "missing -D/--database-url or environment variable DATABASE_URL".into(),
            )
        })
    }
}

impl fmt::Debug for ConnOpt {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnOpt")
            .field(
                "database_url",
                &self
                    .database_url
                    .as_ref()
                    .map(|_| "REDACTED")
                    .unwrap_or("None"),
            )
            .finish()
    }
}

#[derive(Debug, Parser)]
#[clap(about = USER_CRATE, styles = HELP_STYLES)]
struct Opt<U: Args = ()> {
    #[clap(subcommand)]
    command: Cmd,
    #[clap(flatten)]
    conn: ConnOpt,
    #[clap(flatten)]
    options: U,
}

#[derive(Clone, Copy, Debug, Parser)]
enum Cmd {
    #[clap(alias = "mig")]
    Migrate(MigrateOpts),
    #[clap(alias = "hist")]
    History(HistoryOpts),
    #[clap(alias = "src")]
    Source(SourceOpts),
}

/// Operations to migrate the state of the database
#[derive(Clone, Copy, Debug, Parser)]
pub struct MigrateOpts {
    #[clap(subcommand)]
    command: MigrateCommand,
}

impl MigrateOpts {
    async fn run_migrate<T>(self, tern: &Tern<T>) -> OpResult
    where
        T: TernApp + 'static,
    {
        match self.command {
            MigrateCommand::Apply(args) => tern.apply(args).await,
            MigrateCommand::Revert(args) => tern.revert(args).await,
        }
    }
}

#[derive(Clone, Copy, Debug, Parser)]
#[non_exhaustive]
pub enum MigrateCommand {
    /// Migrate the database to a new version by applying migrations
    Apply(op::ApplyArgs),
    /// Migrate the database to a previous version by reverting migrations
    #[clap(alias = "undo")]
    Revert(op::RevertArgs),
}

/// Operate on or with the migration history table
#[derive(Clone, Copy, Debug, Parser)]
pub struct HistoryOpts {
    #[clap(subcommand)]
    command: HistoryCommand,
}

impl HistoryOpts {
    async fn run_history<T>(self, tern: &Tern<T>) -> OpResult
    where
        T: TernApp + 'static,
    {
        match self.command {
            HistoryCommand::Create => tern.create_history_table().await,
            HistoryCommand::Drop => tern.drop_history_table().await,
        }
    }
}

#[derive(Clone, Copy, Debug, Parser)]
#[non_exhaustive]
pub enum HistoryCommand {
    /// Initialize a tern application's history table
    Create,
    /// Drop a tern application's history table
    Drop,
}

/// Metadata-only operations with the migration source
#[derive(Clone, Copy, Debug, Parser)]
pub struct SourceOpts {
    #[clap(subcommand)]
    command: SourceCommand,
}

impl SourceOpts {
    async fn run_source<T>(self, tern: &Tern<T>) -> OpResult
    where
        T: TernApp + 'static,
    {
        match self.command {
            SourceCommand::List(args) => tern.list(args).await,
        }
    }
}

#[derive(Clone, Copy, Debug, Parser)]
#[non_exhaustive]
pub enum SourceCommand {
    /// List migrations in the migration set
    #[clap(alias = "ls")]
    List(op::ListArgs),
}
