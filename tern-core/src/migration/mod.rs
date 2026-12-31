//! Migration types.
use chrono::{DateTime, Utc};
use futures_core::future::BoxFuture;
use std::fmt::{self, Debug, Display, Formatter};
use std::time::Duration;

use crate::context::MigrationContext;
use crate::error::TernResult;
use crate::query::Query;

pub mod boxed;
pub mod migration_set;
pub mod resolve;

/// A database migration.
pub trait Migration: Send + Sync {
    /// The context needed in order to provide the resolved query.
    type Ctx: MigrationContext;

    /// Borrow this migration's `MigrationId`.
    fn migration_id(&self) -> &MigrationId;

    /// Get the version of the source migration.
    fn version(&self) -> i64 {
        self.migration_id().version()
    }

    /// Return the name of the source.
    fn description(&self) -> &str {
        self.migration_id().description()
    }

    /// Produce the future to resolve the query.
    fn query<'a>(
        &'a self,
        ctx: &'a mut Self::Ctx,
    ) -> BoxFuture<'a, TernResult<Query>>;

    /// Return the query statically if that is possible.
    ///
    /// By default this returns a placeholder query.  Override if the query does
    /// not need an asynchronous context to be defined.
    fn show_query(&self) -> TernResult<Query> {
        Ok(Query::pending())
    }
}

/// The inverse of a `Migration`.
///
/// A `MigrationInverse` is represented as a future that produces a query,
/// similar to [`Migration`], where the query reverts the one produced by the
/// associated [`Up`](MigrationInverse::Up) migration.
pub trait MigrationInverse: Send + Sync {
    /// The `Migration` that this is the inverse of.
    type Up: Migration;

    /// The inverse to [`query`](Migration::query).
    fn inverse_query<'a>(
        &'a self,
        ctx: &'a mut <Self::Up as Migration>::Ctx,
    ) -> BoxFuture<'a, TernResult<Query>>;

    /// Return the inverse query statically if that is possible.
    fn show_inverse_query(&self) -> TernResult<Query> {
        Ok(Query::pending())
    }
}

/// Identifier for a migration in a migration set.
#[derive(Clone, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub struct MigrationId {
    version: i64,
    description: String,
}

impl MigrationId {
    /// New `MigrationId` a version and name/description.
    pub fn new<T: Into<String>>(version: i64, description: T) -> Self {
        Self { version, description: description.into() }
    }

    /// Return the integer version.
    pub fn version(&self) -> i64 {
        self.version
    }

    /// Returns the description.
    pub fn description(&self) -> &str {
        &self.description
    }
}

impl Display for MigrationId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}__{}", self.version(), self.description())
    }
}

/// Migration metadata.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct MigrationData {
    version: i64,
    description: String,
    content: String,
    duration_ms: i64,
    applied_at: DateTime<Utc>,
}

impl MigrationData {
    /// New `MigrationData`.
    pub fn new(version: i64, description: &str, query: &Query) -> Self {
        Self {
            version,
            description: description.to_string(),
            content: query.to_string(),
            duration_ms: -1,
            applied_at: Default::default(),
        }
    }

    /// Update to reflect that the migration finished.
    pub fn finished(&mut self, started_at: DateTime<Utc>) {
        let applied_at = Utc::now();
        let duration_ms = (applied_at - started_at).num_milliseconds();
        self.applied_at = applied_at;
        self.duration_ms = duration_ms;
    }

    /// Return the integer version of the migration.
    pub fn version(&self) -> i64 {
        self.version
    }

    /// Returns a reference to the migration description or name.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns a reference to the raw content of the original migration source.
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Returns the duration in milliseconds of the migration query run.
    ///
    /// Note that this will return nonsensical results if the query did not have
    /// [`finished`](MigrationData::finished) called on it.
    pub fn duration_millis(&self) -> i64 {
        self.duration_ms
    }

    /// Returns the UTC timestamp of when the migration was applied.
    ///
    /// Note that this will return nonsensical results if the query did not have
    /// [`finished`](MigrationData::finished) called on it.
    pub fn applied_at(&self) -> DateTime<Utc> {
        self.applied_at
    }
}

impl Display for MigrationData {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let mut lines = self.content().lines().take(6).collect::<Vec<_>>();
        let truncated = lines.pop().is_some();
        let snip = lines.join("\n");
        let version = self.version;
        let description = self.description();
        let content = if truncated { format!("{snip}...") } else { snip };
        let duration = self
            .duration_ms
            .try_into()
            .map(Duration::from_millis)
            .unwrap_or_default()
            .as_secs_f64();
        let applied_at = self.applied_at();

        write!(
            f,
            r#"
{{
  "version": {version},
  "description": "{description}",
  "content": "{content}",
  "duration": "{duration}s",
  "applied_at": "{applied_at}",
}}
"#,
        )
    }
}
