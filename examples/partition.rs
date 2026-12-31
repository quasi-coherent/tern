use simplelog::{Config, LevelFilter, SimpleLogger};
use tern::TernCli;

pub mod partition_lib;
use partition_lib::PartitionOptions;

#[tokio::main]
async fn main() {
    let _ = SimpleLogger::init(LevelFilter::Debug, Config::default());

    let app =
        TernCli::new::<PartitionOptions>().await.expect("could not create app");

    match app.run().await {
        Ok(completed) => completed.into_iter().for_each(|v| println!("{v}")),
        Err(e) => {
            println!("{e}");
            std::process::exit(1);
        },
    }
}
