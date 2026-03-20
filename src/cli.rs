// @req SCS-CLI-001
// @req SCS-CLI-002
use std::{net::SocketAddr, path::PathBuf};

use clap::{Parser, Subcommand};

use crate::{
    api::{self, models::ScanCliOutput},
    error::AppError,
    scanner::{default_tasks_path, scan_project, strict_failures, ScanConfig},
    service::ScanService,
};

#[derive(Debug, Parser)]
#[command(name = "sdd-coverage")]
#[command(about = "Specification-Driven Development coverage scanner")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Run a one-shot scan and print JSON.
    Scan {
        #[arg(long)]
        requirements: PathBuf,
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        tests: PathBuf,
        #[arg(long)]
        tasks: Option<PathBuf>,
        #[arg(long, default_value_t = false)]
        strict: bool,
    },
    /// Start HTTP server with scan endpoints.
    Serve {
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 4010)]
        port: u16,
        #[arg(long, default_value = "requirements.yaml")]
        requirements: PathBuf,
        #[arg(long)]
        tasks: Option<PathBuf>,
        #[arg(long, default_value = "./src")]
        source: PathBuf,
        #[arg(long, default_value = "./tests")]
        tests: PathBuf,
    },
}

pub async fn run(cli: Cli, version: &str) -> Result<i32, AppError> {
    match cli.command {
        Commands::Scan {
            requirements,
            source,
            tests,
            tasks,
            strict,
        } => {
            let tasks_path = tasks.unwrap_or_else(|| default_tasks_path(&requirements));
            let config = ScanConfig::new(requirements, tasks_path, source, tests);
            let data = scan_project(&config)?;
            let violations = strict_failures(&data);
            let strict_passed = violations.is_empty();

            let output = ScanCliOutput {
                requirements: data.requirements,
                annotations: data.annotations,
                tasks: data.tasks,
                stats: data.stats,
                strict_passed,
            };

            let rendered = serde_json::to_string_pretty(&output).map_err(|err| {
                AppError::internal(format!("failed to render JSON output: {err}"))
            })?;
            println!("{rendered}");

            if strict && !strict_passed {
                for violation in violations {
                    eprintln!("strict violation: {violation}");
                }
                Ok(2)
            } else {
                Ok(0)
            }
        }
        Commands::Serve {
            host,
            port,
            requirements,
            tasks,
            source,
            tests,
        } => {
            let tasks_path = tasks.unwrap_or_else(|| default_tasks_path(&requirements));
            let config = ScanConfig::new(requirements, tasks_path, source, tests);
            let service = ScanService::new(config, version.to_string());

            if let Err(err) = service.run_scan_now().await {
                tracing::warn!("initial scan failed: {err}");
            }

            let app = api::router(service);
            let addr: SocketAddr = format!("{host}:{port}")
                .parse()
                .map_err(|err| AppError::bad_request(format!("invalid bind address: {err}")))?;

            let listener = tokio::net::TcpListener::bind(addr)
                .await
                .map_err(|err| AppError::internal(format!("failed to bind listener: {err}")))?;

            tracing::info!("server listening on {addr}");

            axum::serve(listener, app)
                .with_graceful_shutdown(shutdown_signal())
                .await
                .map_err(|err| AppError::internal(format!("server failed: {err}")))?;

            Ok(0)
        }
    }
}

async fn shutdown_signal() {
    if let Err(err) = tokio::signal::ctrl_c().await {
        tracing::warn!("failed to install CTRL+C signal handler: {err}");
    }
}
