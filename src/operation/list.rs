use chrono::Utc;
use tern_core::context::{MigrationContext, MigrationExecutor as _};
use tern_core::migration::{Migration as _, MigrationData};

use crate::migration::MigrationSet;
use crate::operation::Operation;
use crate::operation::result::{CollectOp, OpResult, PushErr as _};

/// Arguments to the `List` operation.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct ListArgs {
    /// Return results starting with this version.
    #[cfg_attr(feature = "cli", arg(short = 'F', long))]
    from: Option<i64>,
    /// Return results through this version.
    #[cfg_attr(feature = "cli", arg(short = 'T', long))]
    to: Option<i64>,
    /// List the unapplied migrations.
    #[cfg_attr(feature = "cli", arg(long, conflicts_with_all = ["from", "to"]))]
    diff: bool,
    /// Render the query of dynamically defined migrations in the output.
    ///
    /// **WARNING**: This should be used with care, since it runs the same
    /// async method needed at the time of apply, and this can have any
    /// side effect.
    #[cfg_attr(feature = "cli", arg(long))]
    render: bool,
}

impl ListArgs {
    /// Returns default options for the `List` operation.
    pub fn new() -> Self {
        Self::default()
    }

    /// Limit results to versions starting with this one.
    pub fn from(self, v: i64) -> Self {
        Self { from: Some(v), ..self }
    }

    /// Limit results to versions ending with this one.
    pub fn to(self, v: i64) -> Self {
        Self { to: Some(v), ..self }
    }

    /// Return unapplied migrations.
    pub fn diff(self) -> Self {
        Self { diff: true, ..self }
    }

    /// Render the query of dynamically defined migrations.
    pub fn render(self) -> Self {
        Self { render: true, ..self }
    }
}

/// Input to the `List` operation.
pub struct List<Ctx> {
    set: MigrationSet<Ctx>,
    args: ListArgs,
}

impl<Ctx: MigrationContext> List<Ctx> {
    /// New `List` operation.
    pub fn new(args: ListArgs, set: MigrationSet<Ctx>) -> Self {
        Self { set, args }
    }
}

impl<Ctx: MigrationContext> Operation<Ctx> for List<Ctx> {
    async fn exec(self, ctx: &mut Ctx) -> OpResult {
        let List { set, args } = self;

        let latest = if args.diff {
            let history = ctx.history_table();
            ctx.executor_mut()
                .current_version(history)
                .await?
                .map(|data| data.version())
        } else {
            None
        };

        let mut results = CollectOp::new();
        let migrations = set.iter_up().filter(|m| {
            let ver = m.version();
            latest.is_none_or(|v| v < ver)
                && args.from.is_none_or(|v| v <= ver)
                && args.to.is_none_or(|v| ver <= v)
        });

        for m in migrations {
            let desc = m.description();
            let v = m.version();

            let start = Utc::now();

            let q =
                if args.render { m.query(ctx).await } else { m.show_query() }
                    .push_err(&mut results)?;

            let mut data = MigrationData::new(v, desc, &q);
            data.finished(start);
            results.push(data);
        }

        results.ok()
    }
}
