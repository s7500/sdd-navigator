// @req SCS-API-001
// @req SCS-API-002
// @req SCS-API-003
use std::{collections::HashMap, sync::Arc};

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use chrono::Utc;

use crate::{
    error::AppError,
    model::{
        Annotation, AnnotationType, CoverageStatus, Healthcheck, Requirement, RequirementDetail,
        RequirementType, ScanStatus, Task, TaskStatus,
    },
    scanner::{filter_orphan_annotations, filter_orphan_tasks},
    service::ScanService,
};

#[derive(Clone)]
pub struct ApiState {
    service: Arc<ScanService>,
}

pub fn router(service: Arc<ScanService>) -> Router {
    let state = ApiState { service };

    Router::new()
        .route("/healthcheck", get(healthcheck_handler))
        .route("/stats", get(stats_handler))
        .route("/requirements", get(requirements_handler))
        .route(
            "/requirements/{requirementId}",
            get(requirement_detail_handler),
        )
        .route("/annotations", get(annotations_handler))
        .route("/tasks", get(tasks_handler))
        .route("/scan", post(trigger_scan_handler).get(scan_status_handler))
        .with_state(state)
}

async fn healthcheck_handler(State(state): State<ApiState>) -> Result<Json<Healthcheck>, AppError> {
    Ok(Json(Healthcheck {
        status: state.service.health_status().await,
        version: state.service.version().to_string(),
        timestamp: Utc::now(),
    }))
}

async fn stats_handler(
    State(state): State<ApiState>,
) -> Result<Json<crate::model::Stats>, AppError> {
    Ok(Json(state.service.snapshot().await?.stats))
}

async fn requirements_handler(
    State(state): State<ApiState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Requirement>>, AppError> {
    let requirement_type = parse_requirement_type(params.get("type"))?;
    let status = parse_coverage_status(params.get("status"))?;
    let sort = parse_sort_field(params.get("sort"))?;
    let order = parse_order(params.get("order"))?;

    let mut items = state.service.snapshot().await?.requirements;

    if let Some(required_type) = requirement_type {
        items.retain(|item| item.requirement_type == required_type);
    }

    if let Some(required_status) = status {
        items.retain(|item| item.status == required_status);
    }

    match sort {
        SortField::Id => items.sort_by(|left, right| left.id.cmp(&right.id)),
        SortField::UpdatedAt => items.sort_by(|left, right| left.updated_at.cmp(&right.updated_at)),
    }

    if order == SortOrder::Desc {
        items.reverse();
    }

    Ok(Json(items))
}

async fn requirement_detail_handler(
    State(state): State<ApiState>,
    Path(requirement_id): Path<String>,
) -> Result<Json<RequirementDetail>, AppError> {
    let data = state.service.snapshot().await?;

    let requirement = data
        .requirements
        .iter()
        .find(|item| item.id == requirement_id)
        .cloned()
        .ok_or_else(|| AppError::not_found(format!("Requirement '{requirement_id}' not found")))?;

    let annotations = data
        .annotations
        .into_iter()
        .filter(|item| item.req_id == requirement_id)
        .collect();

    let tasks = data
        .tasks
        .into_iter()
        .filter(|item| item.requirement_id == requirement_id)
        .collect();

    Ok(Json(RequirementDetail {
        requirement,
        annotations,
        tasks,
    }))
}

async fn annotations_handler(
    State(state): State<ApiState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Annotation>>, AppError> {
    let annotation_type = parse_annotation_type(params.get("type"))?;
    let only_orphans = parse_bool(params.get("orphans"))?.unwrap_or(false);

    let data = state.service.snapshot().await?;

    let mut annotations = if only_orphans {
        filter_orphan_annotations(&data.annotations, &data.requirements)
    } else {
        data.annotations
    };

    if let Some(required_type) = annotation_type {
        annotations.retain(|item| item.annotation_type == required_type);
    }

    annotations.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then_with(|| left.line.cmp(&right.line))
    });

    Ok(Json(annotations))
}

async fn tasks_handler(
    State(state): State<ApiState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Task>>, AppError> {
    let task_status = parse_task_status(params.get("status"))?;
    let only_orphans = parse_bool(params.get("orphans"))?.unwrap_or(false);
    let sort = parse_sort_field(params.get("sort"))?;
    let order = parse_order(params.get("order"))?;

    let data = state.service.snapshot().await?;

    let mut tasks = if only_orphans {
        filter_orphan_tasks(&data.tasks, &data.requirements)
    } else {
        data.tasks
    };

    if let Some(required_status) = task_status {
        tasks.retain(|item| item.status == required_status);
    }

    match sort {
        SortField::Id => tasks.sort_by(|left, right| left.id.cmp(&right.id)),
        SortField::UpdatedAt => tasks.sort_by(|left, right| left.updated_at.cmp(&right.updated_at)),
    }

    if order == SortOrder::Desc {
        tasks.reverse();
    }

    Ok(Json(tasks))
}

async fn trigger_scan_handler(
    State(state): State<ApiState>,
) -> Result<(StatusCode, Json<ScanStatus>), AppError> {
    let status = state.service.trigger_scan().await;
    Ok((StatusCode::ACCEPTED, Json(status)))
}

async fn scan_status_handler(State(state): State<ApiState>) -> Result<Json<ScanStatus>, AppError> {
    Ok(Json(state.service.current_status().await))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortField {
    Id,
    UpdatedAt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortOrder {
    Asc,
    Desc,
}

fn parse_requirement_type(value: Option<&String>) -> Result<Option<RequirementType>, AppError> {
    let allowed = RequirementType::ALL
        .iter()
        .map(|item| item.as_str())
        .collect::<Vec<_>>()
        .join("|");

    match value.map(|item| item.as_str()) {
        None => Ok(None),
        Some(raw) => RequirementType::parse(raw).map(Some).ok_or_else(|| {
            AppError::bad_request(format!(
                "invalid requirement type '{raw}', expected {allowed}"
            ))
        }),
    }
}

fn parse_coverage_status(value: Option<&String>) -> Result<Option<CoverageStatus>, AppError> {
    let allowed = CoverageStatus::ALL
        .iter()
        .map(|item| item.as_str())
        .collect::<Vec<_>>()
        .join("|");

    match value.map(|item| item.as_str()) {
        None => Ok(None),
        Some(raw) => CoverageStatus::parse(raw).map(Some).ok_or_else(|| {
            AppError::bad_request(format!(
                "invalid coverage status '{raw}', expected {allowed}"
            ))
        }),
    }
}

fn parse_annotation_type(value: Option<&String>) -> Result<Option<AnnotationType>, AppError> {
    let allowed = AnnotationType::ALL
        .iter()
        .map(|item| item.as_str())
        .collect::<Vec<_>>()
        .join("|");

    match value.map(|item| item.as_str()) {
        None => Ok(None),
        Some(raw) => AnnotationType::parse(raw).map(Some).ok_or_else(|| {
            AppError::bad_request(format!(
                "invalid annotation type '{raw}', expected {allowed}"
            ))
        }),
    }
}

fn parse_task_status(value: Option<&String>) -> Result<Option<TaskStatus>, AppError> {
    let allowed = TaskStatus::ALL
        .iter()
        .map(|item| item.as_str())
        .collect::<Vec<_>>()
        .join("|");

    match value.map(|item| item.as_str()) {
        None => Ok(None),
        Some(raw) => TaskStatus::parse(raw).map(Some).ok_or_else(|| {
            AppError::bad_request(format!("invalid task status '{raw}', expected {allowed}"))
        }),
    }
}

fn parse_sort_field(value: Option<&String>) -> Result<SortField, AppError> {
    match value.map(|item| item.as_str()) {
        None | Some("id") => Ok(SortField::Id),
        Some("updatedAt") => Ok(SortField::UpdatedAt),
        Some(other) => Err(AppError::bad_request(format!(
            "invalid sort '{other}', expected id|updatedAt"
        ))),
    }
}

fn parse_order(value: Option<&String>) -> Result<SortOrder, AppError> {
    match value.map(|item| item.as_str()) {
        None | Some("asc") => Ok(SortOrder::Asc),
        Some("desc") => Ok(SortOrder::Desc),
        Some(other) => Err(AppError::bad_request(format!(
            "invalid order '{other}', expected asc|desc"
        ))),
    }
}

fn parse_bool(value: Option<&String>) -> Result<Option<bool>, AppError> {
    match value.map(|item| item.as_str()) {
        None => Ok(None),
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(other) => Err(AppError::bad_request(format!(
            "invalid boolean '{other}', expected true|false"
        ))),
    }
}
