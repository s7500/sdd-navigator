// @req SCS-API-001
// @req SCS-API-002
// @req SCS-API-003
// @req SCS-ERR-001
// @req SCS-ERR-002
// @req SCS-TEST-001
// @req SCS-TEST-002
// @req SCS-SCAN-001
// @req SCS-SCAN-002
// @req SCS-SCAN-003
// @req SCS-SCAN-004
// @req SCS-SCAN-005
// @req SCS-SCAN-006
// @req SCS-CLI-001
// @req SCS-CLI-002
mod common;
use std::path::PathBuf;

use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use sdd_coverage::{
    api,
    scanner::{scan_project, strict_failures, ScanConfig},
    service::ScanService,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tower::ServiceExt;

async fn test_app() -> axum::Router {
    let dir = common::fixture("valid_project");
    let config = ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        dir.join("tests"),
    );
    let service = ScanService::new(config, "3.0.0");
    service.run_scan_now().await.expect("initial scan");
    api::router(service)
}

async fn json_body<T: DeserializeOwned>(resp: axum::response::Response) -> T {
    let bytes = to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("read body");
    serde_json::from_slice::<T>(&bytes).expect("deserialize json")
}

fn get(uri: &str) -> Request<Body> {
    Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("request")
}

fn post(uri: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .body(Body::empty())
        .expect("request")
}

// ─── Healthcheck ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_healthcheck() {
    // @req SCS-API-001
    let app = test_app().await;
    let resp = app.oneshot(get("/healthcheck")).await.expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    assert_eq!(body["status"], "healthy");
    assert!(body["version"].is_string());
}

// ─── Stats ────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_stats() {
    // @req SCS-API-003
    let app = test_app().await;
    let resp = app.oneshot(get("/stats")).await.expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    assert_eq!(body["requirements"]["total"], 5);
    assert_eq!(body["annotations"]["orphans"], 1);
    assert_eq!(body["tasks"]["orphans"], 1);
}

// ─── Requirements list ────────────────────────────────────────────────────────

#[tokio::test]
async fn test_list_requirements_no_filter() {
    // @req SCS-API-001
    let app = test_app().await;
    let resp = app.oneshot(get("/requirements")).await.expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    assert_eq!(body.as_array().map(Vec::len), Some(5));
}

#[tokio::test]
async fn test_list_requirements_filter_type_fr() {
    // @req SCS-API-001
    let app = test_app().await;
    let resp = app
        .oneshot(get("/requirements?type=FR"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    let arr = body.as_array().expect("array");
    assert_eq!(arr.len(), 4);
    assert!(arr.iter().all(|r| r["type"] == "FR"));
}

#[tokio::test]
async fn test_list_requirements_filter_status_missing() {
    // @req SCS-API-001
    let app = test_app().await;
    let resp = app
        .oneshot(get(
            "/requirements?type=FR&status=missing&sort=id&order=asc",
        ))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    let arr = body.as_array().expect("array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], "FR-MISC-004");
}

#[tokio::test]
async fn test_list_requirements_sort_desc() {
    // @req SCS-API-001
    let app = test_app().await;
    let resp = app
        .oneshot(get("/requirements?sort=id&order=desc"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    let ids: Vec<&str> = body
        .as_array()
        .expect("array")
        .iter()
        .filter_map(|r| r["id"].as_str())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.reverse();
    assert_eq!(ids, sorted, "must be sorted descending");
}

// ─── Requirement detail ───────────────────────────────────────────────────────

#[tokio::test]
async fn test_get_requirement_found() {
    // @req SCS-API-002
    let app = test_app().await;
    let resp = app
        .oneshot(get("/requirements/FR-AUTH-001"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    assert_eq!(body["id"], "FR-AUTH-001");
    assert!(body["annotations"].is_array());
    assert!(body["tasks"].is_array());
}

#[tokio::test]
async fn test_get_requirement_not_found() {
    // @req SCS-API-002
    // @req SCS-ERR-001
    let app = test_app().await;
    let resp = app
        .oneshot(get("/requirements/FR-UNKNOWN-000"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let body: Value = json_body(resp).await;
    assert!(body["error"].is_string());
    assert!(body["message"].is_string());
}

// ─── Annotations ─────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_annotations_orphan_filter() {
    // @req SCS-API-001
    // @req SCS-SCAN-003
    let app = test_app().await;
    let resp = app
        .oneshot(get("/annotations?orphans=true"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    let arr = body.as_array().expect("array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["reqId"], "FR-ORPHAN-777");
}

#[tokio::test]
async fn test_annotations_type_filter() {
    // @req SCS-API-001
    let app = test_app().await;
    let resp = app
        .oneshot(get("/annotations?type=test"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    let arr = body.as_array().expect("array");
    assert!(!arr.is_empty());
    assert!(arr.iter().all(|a| a["type"] == "test"));
}

// ─── Tasks ────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn test_tasks_orphan_filter() {
    // @req SCS-API-001
    // @req SCS-SCAN-003
    let app = test_app().await;
    let resp = app
        .oneshot(get("/tasks?orphans=true"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    let arr = body.as_array().expect("array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], "TASK-003");
}

#[tokio::test]
async fn test_tasks_status_filter() {
    // @req SCS-API-001
    let app = test_app().await;
    let resp = app
        .oneshot(get("/tasks?status=done"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value = json_body(resp).await;
    let arr = body.as_array().expect("array");
    assert!(!arr.is_empty());
    assert!(arr.iter().all(|t| t["status"] == "done"));
}

// ─── Bad query params ─────────────────────────────────────────────────────────

#[tokio::test]
async fn test_bad_query_param_task_status() {
    // @req SCS-API-003
    // @req SCS-ERR-002
    let app = test_app().await;
    let resp = app
        .oneshot(get("/tasks?status=invalid"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body: Value = json_body(resp).await;
    assert_eq!(body["error"], "bad_request");
}

#[tokio::test]
async fn test_bad_query_param_sort() {
    // @req SCS-API-003
    let app = test_app().await;
    let resp = app
        .oneshot(get("/requirements?sort=bogus"))
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

// ─── Scan trigger and poll ────────────────────────────────────────────────────

#[tokio::test]
async fn test_scan_trigger_and_poll() {
    // @req SCS-API-002
    // @req SCS-SCAN-005
    let app = test_app().await;

    let resp = app.clone().oneshot(post("/scan")).await.expect("response");
    assert_eq!(resp.status(), StatusCode::ACCEPTED);

    for _ in 0..40 {
        let resp = app.clone().oneshot(get("/scan")).await.expect("response");
        assert_eq!(resp.status(), StatusCode::OK);
        let body: Value = json_body(resp).await;
        let status = body["status"].as_str().unwrap_or_default();
        if status == "completed" || status == "failed" {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }

    panic!("scan did not complete in time");
}

// ─── Self-hosting traceability ────────────────────────────────────────────────

#[test]
fn test_every_requirement_annotated() {
    // @req SCS-SCAN-006
    // @req SCS-TEST-001
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let config = ScanConfig::new(
        root.join("requirements.yaml"),
        root.join("tasks.yaml"),
        root.join("src"),
        root.join("tests"),
    );
    let data = scan_project(&config).expect("scan failed");
    let failures = strict_failures(&data);
    assert!(
        failures.is_empty(),
        "self-hosting violations:\n{}",
        failures.join("\n")
    );
}
