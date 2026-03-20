// @req SCS-API-001
// @req SCS-API-002
// @req SCS-API-003
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::model::{Annotation, HealthStatus, Requirement, Stats, Task};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Healthcheck {
    pub status: HealthStatus,
    pub version: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RequirementDetail {
    #[serde(flatten)]
    pub requirement: Requirement,
    pub annotations: Vec<Annotation>,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanCliOutput {
    pub requirements: Vec<Requirement>,
    pub annotations: Vec<Annotation>,
    pub tasks: Vec<Task>,
    pub stats: Stats,
    pub strict_passed: bool,
}
