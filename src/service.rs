// @req SCS-SCAN-005
// @req SCS-API-002
use std::sync::Arc;

use chrono::Utc;
use tokio::sync::RwLock;

use crate::{
    error::AppError,
    model::{HealthStatus, ScanData, ScanLifecycleStatus, ScanStatus},
    scanner::{ScanConfig, scan_project},
};

#[derive(Debug)]
struct ServiceState {
    status: ScanStatus,
    data: Option<ScanData>,
}

#[derive(Debug)]
pub struct ScanService {
    config: ScanConfig,
    version: String,
    state: RwLock<ServiceState>,
}

impl ScanService {
    pub fn new(config: ScanConfig, version: impl Into<String>) -> Arc<Self> {
        let now = Utc::now();
        Arc::new(Self {
            config,
            version: version.into(),
            state: RwLock::new(ServiceState {
                status: ScanStatus {
                    status: ScanLifecycleStatus::Idle,
                    started_at: now,
                    completed_at: None,
                    duration: None,
                },
                data: None,
            }),
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub async fn run_scan_now(&self) -> Result<ScanData, AppError> {
        let started_at = self.mark_scanning().await;
        let result = self.execute_scan().await;
        self.finish_scan(started_at, result).await
    }

    pub async fn trigger_scan(self: &Arc<Self>) -> ScanStatus {
        let mut should_spawn = false;

        {
            let mut state = self.state.write().await;
            if state.status.status != ScanLifecycleStatus::Scanning {
                let started_at = Utc::now();
                state.status = ScanStatus {
                    status: ScanLifecycleStatus::Scanning,
                    started_at,
                    completed_at: None,
                    duration: None,
                };
                should_spawn = true;
            }
        }

        if should_spawn {
            let service = Arc::clone(self);
            tokio::spawn(async move {
                let started_at = service.current_status().await.started_at;
                let result = service.execute_scan().await;
                let _ = service.finish_scan(started_at, result).await;
            });
        }

        self.current_status().await
    }

    pub async fn current_status(&self) -> ScanStatus {
        self.state.read().await.status.clone()
    }

    pub async fn health_status(&self) -> HealthStatus {
        let status = self.current_status().await;
        if status.status == ScanLifecycleStatus::Failed {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        }
    }

    pub async fn snapshot(&self) -> Result<ScanData, AppError> {
        self.state
            .read()
            .await
            .data
            .clone()
            .ok_or_else(|| AppError::internal("scan data is not available yet"))
    }

    async fn mark_scanning(&self) -> chrono::DateTime<Utc> {
        let started_at = Utc::now();
        let mut state = self.state.write().await;
        state.status = ScanStatus {
            status: ScanLifecycleStatus::Scanning,
            started_at,
            completed_at: None,
            duration: None,
        };

        started_at
    }

    async fn execute_scan(&self) -> Result<ScanData, AppError> {
        let config = self.config.clone();
        tokio::task::spawn_blocking(move || scan_project(&config))
            .await
            .map_err(|error| AppError::internal(format!("scan task join error: {error}")))?
    }

    async fn finish_scan(
        &self,
        started_at: chrono::DateTime<Utc>,
        result: Result<ScanData, AppError>,
    ) -> Result<ScanData, AppError> {
        let completed_at = Utc::now();
        let duration = completed_at
            .signed_duration_since(started_at)
            .num_milliseconds();

        let mut state = self.state.write().await;

        match result {
            Ok(data) => {
                state.status = ScanStatus {
                    status: ScanLifecycleStatus::Completed,
                    started_at,
                    completed_at: Some(completed_at),
                    duration: Some(duration),
                };
                state.data = Some(data.clone());
                Ok(data)
            }
            Err(error) => {
                state.status = ScanStatus {
                    status: ScanLifecycleStatus::Failed,
                    started_at,
                    completed_at: Some(completed_at),
                    duration: Some(duration),
                };
                Err(error)
            }
        }
    }
}
