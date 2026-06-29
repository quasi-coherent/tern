//! Migration iterators.
use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::context::MigrationContext;
use crate::error::{TernError, TernResult};
use crate::migration::MigrationId;
use crate::migration::boxed::{BoxMigration, DownMigration, UpMigration};

/// A `MigrationSet` is an iterable collection of `BoxMigration`.
pub struct MigrationSet<Ctx> {
    inner: BTreeMap<i64, BoxMigration<Ctx>>,
}

impl<Ctx> Default for MigrationSet<Ctx> {
    fn default() -> Self {
        Self { inner: BTreeMap::new() }
    }
}

impl<Ctx> MigrationSet<Ctx> {
    fn new(inner: BTreeMap<i64, BoxMigration<Ctx>>) -> Self {
        Self { inner }
    }

    /// Return the number of migrations in this migration set.
    pub fn size(&self) -> usize {
        self.inner.len()
    }

    /// Return the latest version added.
    ///
    /// `None` if this migration set has no migrations.
    pub fn version(&self) -> Option<i64> {
        self.inner.last_key_value().map(|(k, _)| *k)
    }

    /// Return an iterator of up migrations.
    pub fn iter_up(self) -> MigrateUpIter<Ctx>
    where
        Ctx: MigrationContext,
    {
        MigrateUpIter::new(self.inner)
    }

    /// Return an iterator of down migrations.
    pub fn iter_down(self) -> MigrateDownIter<Ctx>
    where
        Ctx: MigrationContext,
    {
        MigrateDownIter::new(self.inner)
    }

    /// Return a double-ended iterator of up/down pairs.
    pub fn iter_up_down(self) -> MigrateUpDownIter<Ctx>
    where
        Ctx: MigrationContext,
    {
        MigrateUpDownIter::new(self.inner)
    }
}

impl<Ctx: MigrationContext> IntoIterator for MigrationSet<Ctx> {
    type IntoIter = MigrateUpDownIter<Ctx>;
    type Item = (UpMigration<Ctx>, DownMigration<UpMigration<Ctx>>);

    fn into_iter(self) -> Self::IntoIter {
        self.iter_up_down()
    }
}

/// Builder for a [`MigrationSet`].
pub struct MigrationSetBuilder<Ctx> {
    inner: Vec<(i64, BoxMigration<Ctx>)>,
    simple: bool,
}

impl<Ctx> Default for MigrationSetBuilder<Ctx> {
    fn default() -> Self {
        Self { inner: Vec::new(), simple: false }
    }
}

impl<Ctx: MigrationContext> MigrationSetBuilder<Ctx> {
    /// Append the given migration to the builder.
    pub fn with(mut self, m: BoxMigration<Ctx>) -> Self {
        let version = m.version();
        self.simple = self.simple || !m.is_invertible();
        self.inner.push((version, m));
        self
    }

    /// Build the `MigrationSet` from this configuration.
    ///
    /// # Errors
    ///
    /// This validates according to the following expectations, and returns an
    /// error if any do not hold:
    ///
    /// * The migrations' versions are a contiguous sequence of integers
    ///   starting with 1.
    /// * All migrations are up/down pairs or none of them are.
    pub fn build(self) -> TernResult<MigrationSet<Ctx>> {
        let Self { mut inner, simple } = self;

        inner.sort_by_key(|(v, _)| *v);

        (1..)
            .zip(inner)
            .map(|(x, (v, m))| {
                if m.is_invertible() && simple {
                    return Err(TernError::MixedType);
                }
                match v.cmp(&x) {
                    Ordering::Less => Err(TernError::Duplicate(v)),
                    Ordering::Greater => {
                        Err(TernError::Invalid(format!("missing v{x}")))
                    },
                    _ => Ok((v, m)),
                }
            })
            .collect::<TernResult<_>>()
            .map(MigrationSet::new)
    }
}

/// Iterator of [`UpMigration`].
pub struct MigrateUpIter<Ctx> {
    inner: BTreeMap<i64, BoxMigration<Ctx>>,
}

impl<Ctx> MigrateUpIter<Ctx> {
    fn new(inner: BTreeMap<i64, BoxMigration<Ctx>>) -> Self {
        Self { inner }
    }
}

impl<Ctx> Iterator for MigrateUpIter<Ctx> {
    type Item = UpMigration<Ctx>;

    fn next(&mut self) -> Option<Self::Item> {
        let (_, m) = self.inner.pop_first()?;
        Some(m.into_up())
    }
}

/// Iterator of migration ID and [`DownMigration`] tuples.
pub struct MigrateDownIter<Ctx> {
    inner: BTreeMap<i64, BoxMigration<Ctx>>,
}

impl<Ctx: MigrationContext> MigrateDownIter<Ctx> {
    fn new(inner: BTreeMap<i64, BoxMigration<Ctx>>) -> Self {
        Self { inner }
    }
}

impl<Ctx: MigrationContext> Iterator for MigrateDownIter<Ctx> {
    type Item = (MigrationId, DownMigration<UpMigration<Ctx>>);

    fn next(&mut self) -> Option<Self::Item> {
        let (_, m) = self.inner.pop_last()?;
        let id = m.migration_id();
        Some((id.clone(), m.into_down()?))
    }
}

/// Double-ended iterator of up/down tuples.
pub struct MigrateUpDownIter<Ctx> {
    inner: BTreeMap<i64, BoxMigration<Ctx>>,
}

impl<Ctx> MigrateUpDownIter<Ctx> {
    fn new(inner: BTreeMap<i64, BoxMigration<Ctx>>) -> Self {
        Self { inner }
    }
}

impl<Ctx: MigrationContext> Iterator for MigrateUpDownIter<Ctx> {
    type Item = (UpMigration<Ctx>, DownMigration<UpMigration<Ctx>>);

    fn next(&mut self) -> Option<Self::Item> {
        let (_, m) = self.inner.pop_first()?;
        let BoxMigration::UpDown(u, d) = m else {
            return None;
        };
        Some((u, d))
    }
}

impl<Ctx: MigrationContext> DoubleEndedIterator for MigrateUpDownIter<Ctx> {
    fn next_back(&mut self) -> Option<Self::Item> {
        let (_, m) = self.inner.pop_last()?;
        let BoxMigration::UpDown(u, d) = m else {
            return None;
        };
        Some((u, d))
    }
}
