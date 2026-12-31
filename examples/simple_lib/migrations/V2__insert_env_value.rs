//! # V2__insert_env_value
//!
//! This module implements the migration interface for a type we define.
//!
//! `Migration` can be implemented directly, but a likely more common approach
//! is to instead implement [`tern::migration::ResolveQuery`], which implies the
//! `Migration` impl.  `ResolveQuery` is more convenient to write; it needs only
//! to provide a context, an init method, and a query.
use tern::error::{TernError, TernResult};
use tern::migration::ResolveQuery;
use tern::{Migration, Query};

use super::SimpleExample;

#[derive(Migration)]
pub struct SimpleExampleInsertUser {
    user: String,
}

impl ResolveQuery for SimpleExampleInsertUser {
    type Ctx = SimpleExample;

    async fn init(ctx: &mut Self::Ctx) -> TernResult<Self> {
        let user = ctx.env.get_var("USER")?;
        if !user.chars().all(|c| c.is_alphabetic()) {
            return Err(TernError::Invalid(format!(
                "non-alpha chars in USER: {user}"
            )));
        }
        Ok(Self { user })
    }

    async fn resolve(&self, ctx: &mut Self::Ctx) -> TernResult<Query> {
        let user = &self.user;
        let maxx = ctx.get_max_x().await? + 1;
        let mut builder = Query::builder();
        for i in maxx..=maxx + 10 {
            builder.push_sql(format!(
                "INSERT INTO simple_example(x, y) VALUES ({i}, '{user}');"
            ));
        }
        builder.build()
    }
}
