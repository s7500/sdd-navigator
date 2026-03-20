// @req SCS-API-001
// @req SCS-API-002
// @req SCS-API-003
// @req SCS-ERR-001
// @req SCS-ERR-002
use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;

use crate::{
    error::AppError,
    model::{
        AnnotationType, CoverageStatus, Requirement, RequirementType, ScanStatus, Task, TaskStatus,
    },
    scanner::{filter_orphan_annotations, filter_orphan_tasks},
};

use super::{
    models::{Healthcheck, RequirementDetail},
    AppState,
};

pub async fn healthcheck(State(state): State<AppState>) -> Result<Json<Healthcheck>, AppError> {
    Ok(Json(Healthcheck {
        status: state.health_status().await,
        version: state.version().to_string(),
        timestamp: Utc::now(),
    }))
}

pub async fn stats(State(state): State<AppState>) -> Result<Json<crate::model::Stats>, AppError> {
    Ok(Json(state.snapshot().await?.stats))
}

pub async fn list_requirements(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Requirement>>, AppError> {
    let req_type = parse_requirement_type(params.get("type"))?;
    let status = parse_coverage_status(params.get("status"))?;
    let sort = parse_sort_field(params.get("sort"))?;
    let order = parse_order(params.get("order"))?;

    let mut items = state.snapshot().await?.requirements;

    if let Some(t) = req_type {
        items.retain(|r| r.requirement_type == t);
    }
    if let Some(s) = status {
        items.retain(|r| r.status == s);
    }

    sort_items(&mut items, sort, order, |r| &r.id, |r| r.updated_at);

    Ok(Json(items))
}

pub async fn get_requirement(
    State(state): State<AppState>,
    Path(requirement_id): Path<String>,
) -> Result<Json<RequirementDetail>, AppError> {
    let data = state.snapshot().await?;

    let requirement = data
        .requirements
        .iter()
        .find(|r| r.id == requirement_id)
        .cloned()
        .ok_or_else(|| AppError::not_found(format!("Requirement '{requirement_id}' not found")))?;

    let annotations = data
        .annotations
        .into_iter()
        .filter(|a| a.req_id == requirement_id)
        .collect();

    let tasks = data
        .tasks
        .into_iter()
        .filter(|t| t.requirement_id == requirement_id)
        .collect();

    Ok(Json(RequirementDetail {
        requirement,
        annotations,
        tasks,
    }))
}

pub async fn list_annotations(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<crate::model::Annotation>>, AppError> {
    let ann_type = parse_annotation_type(params.get("type"))?;
    let only_orphans = parse_bool(params.get("orphans"))?.unwrap_or(false);

    let data = state.snapshot().await?;

    let mut items = if only_orphans {
        filter_orphan_annotations(&data.annotations, &data.requirements)
    } else {
        data.annotations
    };

    if let Some(t) = ann_type {
        items.retain(|a| a.annotation_type == t);
    }

    items.sort_by(|a, b| a.file.cmp(&b.file).then_with(|| a.line.cmp(&b.line)));

    Ok(Json(items))
}

pub async fn list_tasks(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<Vec<Task>>, AppError> {
    let task_status = parse_task_status(params.get("status"))?;
    let only_orphans = parse_bool(params.get("orphans"))?.unwrap_or(false);
    let sort = parse_sort_field(params.get("sort"))?;
    let order = parse_order(params.get("order"))?;

    let data = state.snapshot().await?;

    let mut items = if only_orphans {
        filter_orphan_tasks(&data.tasks, &data.requirements)
    } else {
        data.tasks
    };

    if let Some(s) = task_status {
        items.retain(|t| t.status == s);
    }

    sort_items(&mut items, sort, order, |t| &t.id, |t| t.updated_at);

    Ok(Json(items))
}

pub async fn trigger_scan(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<ScanStatus>), AppError> {
    let status = state.trigger_scan().await;
    Ok((StatusCode::ACCEPTED, Json(status)))
}

pub async fn scan_status(State(state): State<AppState>) -> Result<Json<ScanStatus>, AppError> {
    Ok(Json(state.current_status().await))
}

// ─── Query param parsers ────────────────────────────────────────────────────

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

fn sort_items<T, K, D>(
    items: &mut [T],
    sort: SortField,
    order: SortOrder,
    id_key: impl Fn(&T) -> &K,
    date_key: impl Fn(&T) -> D,
) where
    K: Ord,
    D: Ord,
{
    match sort {
        SortField::Id => items.sort_by(|a, b| id_key(a).cmp(id_key(b))),
        SortField::UpdatedAt => items.sort_by_key(|a| date_key(a)),
    }
    if order == SortOrder::Desc {
        items.reverse();
    }
}

fn parse_requirement_type(value: Option<&String>) -> Result<Option<RequirementType>, AppError> {
    let allowed = RequirementType::ALL
        .iter()
        .map(|t| t.as_str())
        .collect::<Vec<_>>()
        .join("|");
    match value.map(String::as_str) {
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
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join("|");
    match value.map(String::as_str) {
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
        .map(|t| t.as_str())
        .collect::<Vec<_>>()
        .join("|");
    match value.map(String::as_str) {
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
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join("|");
    match value.map(String::as_str) {
        None => Ok(None),
        Some(raw) => TaskStatus::parse(raw).map(Some).ok_or_else(|| {
            AppError::bad_request(format!("invalid task status '{raw}', expected {allowed}"))
        }),
    }
}

fn parse_sort_field(value: Option<&String>) -> Result<SortField, AppError> {
    match value.map(String::as_str) {
        None | Some("id") => Ok(SortField::Id),
        Some("updatedAt") => Ok(SortField::UpdatedAt),
        Some(other) => Err(AppError::bad_request(format!(
            "invalid sort '{other}', expected id|updatedAt"
        ))),
    }
}

fn parse_order(value: Option<&String>) -> Result<SortOrder, AppError> {
    match value.map(String::as_str) {
        None | Some("asc") => Ok(SortOrder::Asc),
        Some("desc") => Ok(SortOrder::Desc),
        Some(other) => Err(AppError::bad_request(format!(
            "invalid order '{other}', expected asc|desc"
        ))),
    }
}

fn parse_bool(value: Option<&String>) -> Result<Option<bool>, AppError> {
    match value.map(String::as_str) {
        None => Ok(None),
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(other) => Err(AppError::bad_request(format!(
            "invalid boolean '{other}', expected true|false"
        ))),
    }
}
