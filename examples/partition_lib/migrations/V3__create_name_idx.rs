use tern::error::TernResult;
use tern::migration::ResolveQuery;
use tern::{Migration, Query};

use super::{Partition, PartitionExample};

const PARENT_IDX_NAME: &str = "part_eg_name_idx";

#[derive(Migration)]
pub struct CreateNameIdx;

impl CreateNameIdx {
    fn only_parent_idx(&self) -> String {
        format!(
            "
CREATE INDEX IF NOT EXISTS {PARENT_IDX_NAME}
  ON ONLY examples.partition_example (username);
"
        )
    }

    fn child_idx(&self, child: &Partition) -> String {
        let idx_name = child.idx_name(PARENT_IDX_NAME);
        format!(
            "
CREATE INDEX CONCURRENTLY IF NOT EXISTS {idx_name} ON {child} (username);
ALTER INDEX examples.{PARENT_IDX_NAME} ATTACH PARTITION examples.{idx_name};
"
        )
    }
}

impl ResolveQuery for CreateNameIdx {
    type Ctx = PartitionExample;

    async fn init(_: &mut Self::Ctx) -> TernResult<Self> {
        Ok(Self)
    }

    async fn resolve(&self, ctx: &mut Self::Ctx) -> TernResult<Query> {
        let partitions = ctx.get_child_partitions().await?;
        let mut builder = Query::builder().no_tx();
        builder.push_sql(self.only_parent_idx());
        for partition in &partitions {
            builder.push_sql(self.child_idx(partition));
        }
        builder.build()
    }
}
