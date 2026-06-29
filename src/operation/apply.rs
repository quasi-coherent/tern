use chrono::Utc;
use tern_core::context::{
    HistoryRelid, MigrationContext, MigrationExecutor as _,
};
use tern_core::migration::migration_set::MigrationSet;
use tern_core::migration::{Migration, MigrationData};

use crate::operation::Operation;
use crate::operation::result::{CollectOp, OpResult, PushErr as _};

/// Arguments for the `Apply` operation.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct ApplyArgs {
    /// Apply migrations up through this version.
    ///
    /// If omitted, the default is to apply the next unapplied migration.
    #[cfg_attr(feature = "cli", arg(short = 'T', long, group = "apply"))]
    to: Option<i64>,
    /// Apply all available migrations.
    #[cfg_attr(
        feature = "cli",
        arg(long, group = "apply", conflicts_with = "to")
    )]
    all: bool,
    #[cfg_attr(feature = "cli", arg(long))]
    soft_apply: bool,
    /// Return the migrations that the operation would apply to.
    #[cfg_attr(feature = "cli", arg(long))]
    dryrun: bool,
}

impl ApplyArgs {
    /// Returns default options for the `Apply` operation.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply migrations through this version.
    pub fn to(self, v: i64) -> Self {
        Self { to: Some(v), ..self }
    }

    /// Apply all available migrations.
    ///
    /// # Errors
    ///
    /// Returns an error if `to` is also set.
    pub fn all(self) -> Self {
        Self { all: true, ..self }
    }

    /// Do a "soft apply" of the operation.
    ///
    /// This means that the query for the migration will be skipped, but the
    /// migration will be inserted into the history table as if it had been
    /// applied.
    ///
    /// This is used to sync the history table and existing state, for instance
    /// if starting from an existing collection of migrations.
    pub fn soft_apply(self) -> Self {
        Self { soft_apply: true, ..self }
    }

    /// Do a dry run of the operation.
    pub fn dryrun(self) -> Self {
        Self { dryrun: true, ..self }
    }
}

/// The `Apply` operation.
pub struct Apply<Ctx> {
    set: MigrationSet<Ctx>,
    args: ApplyArgs,
    history: Option<HistoryRelid>,
}

impl<Ctx: MigrationContext> Apply<Ctx> {
    /// New `Apply` operation.
    pub fn new(args: ApplyArgs, set: MigrationSet<Ctx>) -> Self {
        Self { set, args, history: None }
    }

    #[allow(unused)]
    pub(crate) fn history(self, history: HistoryRelid) -> Self {
        Self { history: Some(history), ..self }
    }
}

impl<Ctx: MigrationContext> Operation<Ctx> for Apply<Ctx> {
    async fn exec(self, ctx: &mut Ctx) -> OpResult {
        let Apply { set, args, history } = self;

        let hist = history.unwrap_or(ctx.history_table());

        let fromv = ctx
            .executor_mut()
            .current_version(hist)
            .await?
            .map(|data| data.version())
            .unwrap_or_default();
        let tov = args.to.unwrap_or(i64::MAX);

        let mut results = CollectOp::new();
        let migrations = set.iter_up().filter(|m| {
            let ver = m.version();
            fromv < ver && (args.all || ver <= tov)
        });

        for m in migrations {
            let id = m.migration_id();
            let desc = m.description();
            let v = m.version();

            let start = Utc::now();

            let q = m.query(ctx).await.push_err(&mut results)?;
            let mut data = MigrationData::new(v, desc, &q);

            if args.dryrun {
                data.finished(start);
                results.push(data);
                continue;
            }
            if !args.soft_apply {
                ctx.executor_mut().send(&q).await.push_err(&mut results)?;
                tracing::debug!(%id, "applied migration");
            }

            data.finished(start);
            ctx.executor_mut()
                .insert_into(hist, &data)
                .await
                .push_err(&mut results)?;
            tracing::debug!(%id, "insert applied");
            results.push(data);
        }

        results.ok()
    }
}
