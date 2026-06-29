use chrono::Utc;
use tern_core::context::{MigrationContext, MigrationExecutor as _};
use tern_core::error::TernError;
use tern_core::migration::{MigrationData, MigrationInverse};

use crate::migration::MigrationSet;
use crate::operation::Operation;
use crate::operation::result::{CollectOp, OpResult, PushErr as _};

/// Arguments for the `Revert` operation.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "cli", derive(clap::Args))]
pub struct RevertArgs {
    /// Revert migrations through this version.
    ///
    /// Runs each associated down migration query through this version, then
    /// removes the version from history.  Defaults to the current version.
    #[cfg_attr(feature = "cli", arg(short = 'T', long))]
    to: Option<i64>,
    /// Do a "soft revert" operation.
    ///
    /// This will delete the historical record for a migration, as if the down
    /// migration ran, but without actually running the down migration query.
    #[cfg_attr(feature = "cli", arg(long))]
    soft_revert: bool,
    /// Return the migrations that the operation would apply to.
    #[cfg_attr(feature = "cli", arg(long))]
    dryrun: bool,
}

impl RevertArgs {
    /// Returns default options for the `Revert` operation.
    pub fn new() -> Self {
        Self::default()
    }

    /// Revert through this version.
    pub fn to(self, version: i64) -> Self {
        Self { to: Some(version), ..self }
    }

    /// Do a "soft revert" operation.
    pub fn soft_revert(self) -> Self {
        Self { soft_revert: true, ..self }
    }

    /// Do a dry run of the operation.
    pub fn dryrun(self) -> Self {
        Self { dryrun: true, ..self }
    }
}

/// The `Revert` operation.
pub struct Revert<Ctx> {
    set: MigrationSet<Ctx>,
    args: RevertArgs,
}

impl<Ctx: MigrationContext> Revert<Ctx> {
    /// New `Revert` operation.
    pub fn new(args: RevertArgs, set: MigrationSet<Ctx>) -> Self {
        Self { set, args }
    }
}

impl<Ctx: MigrationContext> Operation<Ctx> for Revert<Ctx> {
    async fn exec(self, ctx: &mut Ctx) -> OpResult {
        let Revert { set, args } = self;

        let history = ctx.history_table();

        // If there have been no migrations applied, this operation doesn't make
        // sense and we return an error.
        let fromv = ctx
            .executor_mut()
            .current_version(history)
            .await?
            .map(|data| data.version())
            .ok_or_else(|| TernError::Invalid("no version to revert".into()))?;
        // By default, equal to the latest version `fromv`.
        let tov = args.to.unwrap_or(fromv);

        let mut results = CollectOp::new();
        let migrations = set.iter_down().filter(|(id, _)| {
            let ver = id.version();
            ver <= fromv && tov <= ver
        });

        for (id, m) in migrations {
            let desc = id.description();
            let v = id.version();

            let start = Utc::now();

            let q = m.inverse_query(ctx).await.push_err(&mut results)?;
            let mut data = MigrationData::new(v, desc, &q);

            if args.dryrun {
                data.finished(start);
                results.push(data);
                continue;
            }
            if !args.soft_revert {
                ctx.executor_mut().send(&q).await.push_err(&mut results)?;
                tracing::debug!(%id, "reverted migration");
            }

            data.finished(start);
            ctx.executor_mut()
                .delete_from(history, v)
                .await
                .push_err(&mut results)?;
            tracing::debug!(%id, "deleted applied");
            results.push(data);
        }

        results.ok()
    }
}
