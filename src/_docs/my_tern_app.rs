use tern::cli::Args;
use tern::executor::SqlxSqliteExecutor;
use tern::{AppOptions, TernApp, TernResult};

#[derive(TernApp)]
#[tern(source = crate::migrations, table = "__my_app_migration_history")]
pub struct MyTernApp {
    #[tern(executor_via)]
    pub exec: SqlxSqliteExecutor,
    pub some_value: Option<String>,
}

impl MyTernApp {
    pub async fn new<T: Into<String>>(value: T) -> TernResult<Self> {
        Ok(Self {
            exec: SqlxSqliteExecutor::new(":memory:").await?,
            some_value: Some(value.into()),
        })
    }
}

#[derive(Args, Clone, Debug)]
pub struct MyTernAppOptions {
    #[arg(long, short = 'v')]
    pub some_value: Option<String>,
}

impl AppOptions for MyTernAppOptions {
    type App = MyTernApp;

    async fn connect(&self, exec: SqlxSqliteExecutor) -> TernResult<MyTernApp> {
        Ok(MyTernApp { exec, some_value: self.some_value.clone() })
    }
}
