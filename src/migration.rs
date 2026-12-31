//! Migration types.
//!
//! A [`Migration`] in `tern` is a future returning a [`Query`], defined with
//! respect to the user-defined migration context.  A collection of these is
//! turned into a [`MigrationSet`] by `migration_source`.
//!
//! This module contains the `Migration` abstraction, concrete implementations,
//! metadata types, and helpers for constructing migrations and migration sets.
//!
//! # Usage
//!
//! The migration source is a directory in the Rust source comprised of `.sql`
//! and `.rs` files.  The `migration_source` macro represents each migration
//! file as a `Migration` and then collects them into a `MigrationSet`.
//!
//! ## SQL migrations
//!
//! A migration can be an ordinary `.sql` file containing the query to run.
//! Additionally, `tern` understands certain annotations to influence how the
//! migration source is interpreted and sent to a backend:
//! - `tern:noTransaction`, somewhere in a comment on the first line, causes the
//!   migration to be broken into individual statements and ran serially instead
//!   of as a single prepared statement.
//!   - Note that such a migration is considered "applied" when all statements
//!     ran successfully, so it is possible to partially apply it in this case.
//!     Care should be taken to make sure individual statements can be ran again
//!     safely.
//! - A SQL dialect hint like `tern:postgres` or `tern:noTransaction,mysql` can
//!   be used in rare cases where dialect-specific syntax prevents a query from
//!   being correctly parsed into statements.
//!
//! ```sql
//! -- tern:noTransaction
//! -- The file now is treated as groups of statements ran sequentially outside
//! -- of a transaction.
//! CREATE TABLE IF NOT EXISTS whatever (
//!   we_id serial PRIMARY KEY,
//!   created_at timestamptz(3) NOT NULL DEFAULT now(),
//!   user_id uuid NOT NULL DEFAULT uuid_generate_v1mc(),
//! );
//!
//! -- You can run parts of the migration file in a transaction:
//! BEGIN;
//! CREATE TABLE IF NOT EXISTS whatever_whatever (
//!   wewe_id serial PRIMARY KEY,
//!   we_created_at timestamptz(3) REFERENCES whatever(we_id),
//!   last_login_at timestamptz(3),
//!   user_name text,
//! );
//!
//! CREATE INDEX IF NOT EXISTS i_do_what_i_want
//!   ON whatever_whatever (we_created_at);
//! COMMIT;
//!
//! SELECT 'comme ci, comme ca';
//! ```
//!
//! ## Rust migrations
//!
//! A migration may also be defined dynamically by a type of Rust value for the
//! user-defined migration context.
//!
//! The derive macro `Migration` can turn a Rust type into a `Migration`, as
//! long as this value can provide the migration query.
//!
//! The `Migration` macro supplies metadata, but to finish the implementation of
//! the trait, the user needs to supply the `Query`.  The [`ResolveQuery`] trait
//! is designed for this purpose:
//!
//! ```rust,ignore
#![doc = include_str!("_docs/migrations/V2__create_another_table.rs")]
//! ```
//! # Migration types
//!
//! A "simple" migration starts with 'V', for example `V1__example.sql`. A
//! simple migration does not have a way to revert it.
//!
//! Previous versions did not support reverting migrations. In the author's
//! personal experience, having a down migration available never once was useful
//! and in fact on occasion was the exact opposite. It's easy to think there is
//! less danger when a down migration can always save the day.
//!
//! But this is a false sense. Consider: when would a down migration run? It
//! would run when something unexpected happened during the up migration, where
//! the database was left in a state that is bad enough to want to roll things
//! back.
//!
//! In this case, how safe is that down migration? After all, it was written
//! with the idea of only how "up" could _successfully_ have been applied. We
//! couldn't possibly have accounted for what led to the unexpected state for
//! the mere fact that it was not expected. So how can we really have any more
//! confidence in the down migration than we do in its associated up migration?
//!
//! Anyway, an invertible set of migrations consists of pairs, for example
//! `U1__example.sql` and `D1__example.rs`. An up/down pair may be of any
//! combination of `.sql` and `.rs`. In this case, `U1` implements `Migration`
//! and `D1` implements [`MigrationInverse`] for the migration `U1` defines.
//!
//! A set of up/down migrations has additional operations exposed for the
//! runnable app that can revert the state of the database.
pub use tern_core::migration::boxed::{
    BoxMigration, DownMigration, UpMigration,
};
pub use tern_core::migration::migration_set::{self, MigrationSet};
pub use tern_core::migration::resolve::ResolveQuery;
pub use tern_core::migration::{Migration, MigrationId, MigrationInverse};
pub use tern_core::query::{Query, QueryBuilder};
