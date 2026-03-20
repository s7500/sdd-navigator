// @req SCS-API-001
// @req SCS-API-002
use std::sync::Arc;

use axum::{
    routing::{get, post},
    Router,
};
use tower_http::cors::CorsLayer;

use crate::service::ScanService;

use super::{handlers, AppState};

pub fn router(service: Arc<ScanService>) -> Router {
    let state: AppState = service;

    Router::new()
        .route("/healthcheck", get(handlers::healthcheck))
        .route("/stats", get(handlers::stats))
        .route("/requirements", get(handlers::list_requirements))
        .route(
            "/requirements/{requirementId}",
            get(handlers::get_requirement),
        )
        .route("/annotations", get(handlers::list_annotations))
        .route("/tasks", get(handlers::list_tasks))
        .route(
            "/scan",
            post(handlers::trigger_scan).get(handlers::scan_status),
        )
        .layer(CorsLayer::permissive())
        .with_state(state)
}
