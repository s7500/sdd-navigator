#![forbid(unsafe_code)]
// @req SCS-CLI-001

use clap::Parser;
use sdd_coverage::cli::{Cli, run};

#[tokio::main]
async fn main() {
    init_tracing();

    let cli = Cli::parse();
    let exit_code = match run(cli, env!("CARGO_PKG_VERSION")).await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    };

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}

fn init_tracing() {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_target(false)
        .compact()
        .init();
}
