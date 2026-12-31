//! Dynamic migrations.
use futures_core::future::{BoxFuture, Future};
use std::marker::PhantomData;

use crate::context::MigrationContext;
use crate::error::TernResult;
use crate::migration::boxed::{BoxMigration, UpMigration};
use crate::migration::{Migration, MigrationId, MigrationInverse};
use crate::query::Query;

/// Resolve a `Query` with a migration context.
///
/// `ResolveQuery` is a helper trait to use when deriving `Migration`.  This
/// derive macro needs only the definition of a query to finish the
/// implementation of [`Migration`](crate::migration::Migration) for that type
/// and the `ResolveQuery` trait can be used to provide it.
pub trait ResolveQuery: Sized {
    /// The context associated with the migration this query is for.
    type Ctx: MigrationContext;

    /// Initialize the value that can resolve the migration query.
    fn init(
        ctx: &mut Self::Ctx,
    ) -> impl Future<Output = TernResult<Self>> + Send;

    /// Future resolving to the migration query.
    fn resolve(
        &self,
        ctx: &mut Self::Ctx,
    ) -> impl Future<Output = TernResult<Query>> + Send;

    #[doc(hidden)]
    fn show() -> TernResult<Query> {
        Ok(Query::pending())
    }
}

/// `DynamicMigration` is a `Migration` that resolves its query at apply time.
pub struct DynamicMigration<U, D = ()> {
    id: MigrationId,
    _r: PhantomData<(U, D)>,
}

impl<U> DynamicMigration<U> {
    /// A simple up migration defined dynamically.
    pub fn simple(id: MigrationId) -> DynamicMigration<U> {
        Self { id, _r: PhantomData }
    }

    /// Return a dynamically-typed simple migration.
    pub fn boxed_simple<Ctx: MigrationContext>(self) -> BoxMigration<Ctx>
    where
        U: ResolveQuery<Ctx = Ctx> + Send + Sync + 'static,
    {
        BoxMigration::simple(self)
    }

    /// Pair with the down migration `D`.
    pub fn with_down<D>(self) -> DynamicMigration<U, D> {
        DynamicMigration { id: self.id, _r: PhantomData }
    }
}

impl<U, D> DynamicMigration<U, D> {
    /// An up migration and its corresponding down migration.
    pub fn up_down(id: MigrationId) -> DynamicMigration<U, D> {
        Self { id, _r: PhantomData }
    }

    /// Return a dynamically-typed up/down migration.
    pub fn boxed_up_down<Ctx: MigrationContext + 'static>(
        self,
    ) -> BoxMigration<Ctx>
    where
        U: ResolveQuery<Ctx = Ctx> + Send + Sync + 'static,
        D: ResolveQuery<Ctx = Ctx> + Send + Sync + 'static,
    {
        let dynup = DynamicMigration::<U>::simple(self.id.clone());
        let up = UpMigration::new(dynup);
        BoxMigration::up_down(up, self)
    }
}

impl<Ctx: MigrationContext, U, D> Migration for DynamicMigration<U, D>
where
    U: ResolveQuery<Ctx = Ctx> + Send + Sync,
    D: Send + Sync,
{
    type Ctx = Ctx;

    fn migration_id(&self) -> &MigrationId {
        &self.id
    }

    fn query<'a>(
        &'a self,
        ctx: &'a mut Self::Ctx,
    ) -> BoxFuture<'a, TernResult<Query>> {
        Box::pin(async move {
            let resolver = U::init(ctx).await?;
            resolver.resolve(ctx).await
        })
    }

    fn show_query(&self) -> TernResult<Query> {
        U::show()
    }
}

impl<Ctx: MigrationContext, U, D> MigrationInverse for DynamicMigration<U, D>
where
    U: Send + Sync,
    D: ResolveQuery<Ctx = Ctx> + Send + Sync,
{
    type Up = UpMigration<Ctx>;

    fn inverse_query<'a>(
        &'a self,
        ctx: &'a mut <Self::Up as Migration>::Ctx,
    ) -> BoxFuture<'a, TernResult<Query>> {
        Box::pin(async move {
            let resolver = D::init(ctx).await?;
            resolver.resolve(ctx).await
        })
    }

    fn show_inverse_query(&self) -> TernResult<Query> {
        D::show()
    }
}
