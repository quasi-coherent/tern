//! Dynamic migration whose INSERT statements are resolved at apply time.
use tern::error::TernResult;
use tern::migration::ResolveQuery;
use tern::{Migration, Query};

use super::SqlitePlain;

#[derive(Migration)]
pub struct SqlitePlainInsertRows {
    rows: i64,
}

impl ResolveQuery for SqlitePlainInsertRows {
    type Ctx = SqlitePlain;

    async fn init(_ctx: &mut Self::Ctx) -> TernResult<Self> {
        Ok(Self { rows: 3 })
    }

    async fn resolve(&self, _ctx: &mut Self::Ctx) -> TernResult<Query> {
        let mut builder = Query::builder();
        for i in 1..=self.rows {
            builder.push_sql(format!(
                "INSERT INTO tern_sqlite_plain (x, y) VALUES ({i}, 'row{i}');"
            ));
        }
        builder.build()
    }
}
