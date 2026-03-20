// @req SCS-TEST-001
// @req SCS-API-001
// @req SCS-API-002
// @req SCS-API-003
use std::path::PathBuf;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use sdd_coverage::{api, scanner::ScanConfig, service::ScanService};
use serde::de::DeserializeOwned;
use serde_json::Value;
use tower::ServiceExt;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample_project")
}

async fn test_app() -> axum::Router {
    let fixture = fixture_dir();
    let config = ScanConfig::new(
        fixture.join("requirements.yaml"),
        fixture.join("tasks.yaml"),
        fixture.join("src"),
        fixture.join("tests"),
    );

    let service = ScanService::new(config, "0.1.0");
    service.run_scan_now().await.expect("initial fixture scan");
    api::router(service)
}

async fn json<T: DeserializeOwned>(response: axum::response::Response) -> T {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("read body");
    serde_json::from_slice::<T>(&bytes).expect("deserialize json")
}

#[tokio::test]
async fn test_read_endpoints_and_filters() {
    // @req SCS-API-001
    // @req SCS-TEST-001
    let app = test_app().await;

    let health = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/healthcheck")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("health response");
    assert_eq!(health.status(), StatusCode::OK);

    let stats = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/stats")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("stats response");
    assert_eq!(stats.status(), StatusCode::OK);
    let stats_json: Value = json(stats).await;
    assert_eq!(stats_json["requirements"]["total"], 5);
    assert_eq!(stats_json["annotations"]["orphans"], 1);
    assert_eq!(stats_json["tasks"]["orphans"], 1);

    let requirements = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/requirements?type=FR&status=missing&sort=id&order=asc")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("requirements response");
    assert_eq!(requirements.status(), StatusCode::OK);
    let req_json: Value = json(requirements).await;
    assert_eq!(req_json.as_array().map_or(0, Vec::len), 1);
    assert_eq!(req_json[0]["id"], "FR-MISC-004");

    let annotations = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/annotations?orphans=true")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("annotations response");
    assert_eq!(annotations.status(), StatusCode::OK);
    let ann_json: Value = json(annotations).await;
    assert_eq!(ann_json.as_array().map_or(0, Vec::len), 1);
    assert_eq!(ann_json[0]["reqId"], "FR-ORPHAN-777");

    let tasks = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/tasks?orphans=true")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("tasks response");
    assert_eq!(tasks.status(), StatusCode::OK);
    let task_json: Value = json(tasks).await;
    assert_eq!(task_json.as_array().map_or(0, Vec::len), 1);
    assert_eq!(task_json[0]["id"], "TASK-003");
}

#[tokio::test]
async fn test_not_found_and_bad_query_errors() {
    // @req SCS-API-003
    // @req SCS-ERR-001
    let app = test_app().await;

    let not_found = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/requirements/FR-UNKNOWN-000")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("not found response");
    assert_eq!(not_found.status(), StatusCode::NOT_FOUND);

    let bad_query = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/tasks?status=invalid")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("bad query response");
    assert_eq!(bad_query.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_scan_trigger_and_poll() {
    // @req SCS-API-002
    // @req SCS-SCAN-005
    let app = test_app().await;

    let trigger = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/scan")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("trigger response");
    assert_eq!(trigger.status(), StatusCode::ACCEPTED);

    for _ in 0..40 {
        let status = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/scan")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("status response");

        assert_eq!(status.status(), StatusCode::OK);
        let payload: Value = json(status).await;
        let current = payload["status"].as_str().unwrap_or_default();
        if current == "completed" || current == "failed" {
            return;
        }

        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }

    panic!("scan status did not leave 'scanning' in time");
}
