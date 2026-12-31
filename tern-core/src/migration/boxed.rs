//! Dynamically-typed migrations.
use futures_core::future::BoxFuture;

use crate::context::MigrationContext;
use crate::error::TernResult;
use crate::migration::{Migration, MigrationId, MigrationInverse};
use crate::query::Query;

/// A `BoxMigration` is either an up migration or an up/down pair of migrations.
pub enum BoxMigration<Ctx> {
    /// An `UpMigration` without an inverse.
    Simple(UpMigration<Ctx>),
    /// An `UpMigration` and its inverse `DownMigration`.
    UpDown(UpMigration<Ctx>, DownMigration<UpMigration<Ctx>>),
}

impl<Ctx> BoxMigration<Ctx> {
    /// A simple up migration.
    pub fn simple<M: Migration<Ctx = Ctx> + 'static>(inner: M) -> Self {
        let up = UpMigration::new(inner);
        Self::Simple(up)
    }

    /// An up migration and its corresponding down migration.
    pub fn up_down<U, D>(up: U, down: D) -> Self
    where
        U: Migration<Ctx = Ctx> + 'static,
        D: MigrationInverse<Up = UpMigration<Ctx>> + 'static,
    {
        let up = UpMigration::new(up);
        let down = DownMigration::new(down);
        Self::UpDown(up, down)
    }

    /// Returns a reference to the up migration.
    pub fn get_up(&self) -> &UpMigration<Ctx> {
        match self {
            Self::Simple(v) => v,
            Self::UpDown(v, _) => v,
        }
    }

    /// Returns a reference to the down migration, or `None` if there is no down
    /// migration.
    pub fn get_down(&self) -> Option<&DownMigration<UpMigration<Ctx>>> {
        let BoxMigration::UpDown(_, v) = self else {
            return None;
        };
        Some(v)
    }

    /// Consume this type, returning its up migration.
    pub fn into_up(self) -> UpMigration<Ctx> {
        match self {
            Self::Simple(v) => v,
            Self::UpDown(v, _) => v,
        }
    }

    /// Consume this type, returning its down migration, or `None` if there is
    /// no down migration.
    pub fn into_down(self) -> Option<DownMigration<UpMigration<Ctx>>> {
        let BoxMigration::UpDown(_, v) = self else {
            return None;
        };
        Some(v)
    }

    /// Return the ID of the migration.
    pub fn migration_id(&self) -> &MigrationId
    where
        Ctx: MigrationContext,
    {
        self.get_up().migration_id()
    }

    /// Return this migration's version.
    pub fn version(&self) -> i64
    where
        Ctx: MigrationContext,
    {
        self.get_up().version()
    }

    /// Returns whether this migration carries its inverse.
    pub fn is_invertible(&self) -> bool {
        matches!(self, Self::UpDown(_, _))
    }
}

/// A dynamically-typed [`Migration`].
///
/// [`Migration`]: crate::migration::Migration
pub struct UpMigration<Ctx>(Box<dyn Migration<Ctx = Ctx>>);

impl<Ctx> UpMigration<Ctx> {
    pub(super) fn new<M: Migration<Ctx = Ctx> + 'static>(inner: M) -> Self {
        Self(Box::new(inner))
    }
}

impl<Ctx: MigrationContext> Migration for UpMigration<Ctx> {
    type Ctx = Ctx;

    fn migration_id(&self) -> &MigrationId {
        self.0.migration_id()
    }

    fn query<'a>(
        &'a self,
        ctx: &'a mut Self::Ctx,
    ) -> BoxFuture<'a, TernResult<Query>> {
        self.0.query(ctx)
    }

    fn show_query(&self) -> TernResult<Query> {
        self.0.show_query()
    }
}

/// A dynamically-typed [`MigrationInverse`].
///
/// [`MigrationInverse`]: crate::migration::MigrationInverse
pub struct DownMigration<U>(Box<dyn MigrationInverse<Up = U>>);

impl<U> DownMigration<U> {
    pub(super) fn new<M: MigrationInverse<Up = U> + 'static>(inner: M) -> Self {
        Self(Box::new(inner))
    }
}

impl<U: Migration> MigrationInverse for DownMigration<U> {
    type Up = U;

    fn inverse_query<'a>(
        &'a self,
        ctx: &'a mut U::Ctx,
    ) -> BoxFuture<'a, TernResult<Query>> {
        self.0.inverse_query(ctx)
    }

    fn show_inverse_query(&self) -> TernResult<Query> {
        self.0.show_inverse_query()
    }
}
