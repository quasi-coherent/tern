use tern::migration::ResolveQuery;
use tern::{Migration, Query, TernError, TernResult};

// The user-defined migration context:
use crate::MyTernApp;

// The type that will produce a `Query` when applying this migration.
#[derive(Migration)]
pub struct CreateAnotherTable(Option<String>);

impl CreateAnotherTable {
    // Add a suffix to the column name.
    // This is a contrived example of how some side effect can be used to
    // dynamically create migration queries.
    fn suffixed_col(&self) -> String {
        self.0
            .as_deref()
            .map(|v| format!("user_{v}"))
            .unwrap_or("user_default".into())
    }
}

impl ResolveQuery for CreateAnotherTable {
    type Ctx = MyTernApp;

    // If the migration itself needs a side effect to initialize.
    async fn init(_ctx: &mut Self::Ctx) -> TernResult<Self> {
        let sfx = std::env::var("USER_COLUMN_SUFFIX").ok();

        // Minor validation:
        if !sfx.as_ref().is_none_or(|v| v.chars().all(|c| c.is_alphabetic())) {
            return Err(TernError::Invalid(
                "contains invalid characters".into(),
            ));
        }

        Ok(Self(sfx))
    }

    async fn resolve(&self, _ctx: &mut Self::Ctx) -> TernResult<Query> {
        // This method can make use of `Self::Ctx` and `self` to construct the
        // query to apply.
        let col = self.suffixed_col();

        // `Query::builder()` returns a type that can build a query from
        // statements.
        let mut builder = Query::builder();

        builder.push_sql(format!(
            r#"
            CREATE TABLE another (
              "id" serial PRIMARY KEY,
              "{col}" text NOT NULL
            );
            "#
        ));

        builder.build()
    }
}
