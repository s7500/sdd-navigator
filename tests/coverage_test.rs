// @req SCS-SCAN-003
// @req SCS-SCAN-004
// @req SCS-SCAN-005
// @req SCS-CLI-001
// @req SCS-CLI-002
// @req SCS-TEST-001
use std::{collections::HashMap, path::PathBuf};

use sdd_coverage::{
    model::CoverageStatus,
    scanner::{scan_project, strict_failures, ScanConfig},
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn valid_config() -> ScanConfig {
    let dir = fixture("valid_project");
    ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        dir.join("tests"),
    )
}

#[test]
fn test_coverage_statuses() {
    // @req SCS-SCAN-004
    // @req SCS-TEST-001
    let data = scan_project(&valid_config()).expect("scan valid_project");

    let statuses: HashMap<String, CoverageStatus> = data
        .requirements
        .iter()
        .map(|r| (r.id.clone(), r.status))
        .collect();

    // impl + test annotation → Covered
    assert_eq!(statuses.get("FR-AUTH-001"), Some(&CoverageStatus::Covered));
    assert_eq!(statuses.get("FR-AUTH-002"), Some(&CoverageStatus::Covered));
    // impl only → Partial
    assert_eq!(statuses.get("FR-API-003"), Some(&CoverageStatus::Partial));
    assert_eq!(statuses.get("AR-PERF-001"), Some(&CoverageStatus::Partial));
    // no annotations → Missing
    assert_eq!(statuses.get("FR-MISC-004"), Some(&CoverageStatus::Missing));
}

#[test]
fn test_annotation_counts() {
    // @req SCS-SCAN-004
    let data = scan_project(&valid_config()).expect("scan valid_project");
    assert_eq!(data.stats.annotations.total, 8);
    assert_eq!(data.stats.annotations.r#impl, 6);
    assert_eq!(data.stats.annotations.test, 2);
    assert_eq!(data.stats.annotations.orphans, 1);
}

#[test]
fn test_coverage_percentage() {
    // @req SCS-SCAN-004
    let data = scan_project(&valid_config()).expect("scan valid_project");
    // 2 covered / 5 total = 40%
    assert!((data.stats.coverage - 40.0).abs() < f64::EPSILON);
}

#[test]
fn test_orphan_annotations_detected() {
    // @req SCS-SCAN-003
    let dir = fixture("orphan_annotations");
    let temp = tempfile::tempdir().expect("temp dir");
    let empty_tests = temp.path().join("tests");
    std::fs::create_dir_all(&empty_tests).expect("create empty tests");
    let config = ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        empty_tests,
    );
    let data = scan_project(&config).expect("scan orphan_annotations");
    assert_eq!(data.stats.annotations.orphans, 1);
    let orphan = data
        .annotations
        .iter()
        .find(|a| a.req_id == "FR-DELETED-999")
        .expect("orphan annotation must exist");
    assert_eq!(orphan.req_id, "FR-DELETED-999");
}

#[test]
fn test_orphan_tasks_detected() {
    // @req SCS-SCAN-003
    let data = scan_project(&valid_config()).expect("scan valid_project");
    assert_eq!(data.stats.tasks.total, 3);
    assert_eq!(data.stats.tasks.orphans, 1);
    let orphan_task = data
        .tasks
        .iter()
        .find(|t| t.requirement_id == "FR-UNKNOWN-999")
        .expect("orphan task must exist");
    assert_eq!(orphan_task.id, "TASK-003");
}

#[test]
fn test_strict_failures_valid_project() {
    // @req SCS-CLI-002
    let data = scan_project(&valid_config()).expect("scan valid_project");
    let failures = strict_failures(&data);
    assert!(
        !failures.is_empty(),
        "valid_project must have strict failures"
    );
    // Should contain uncovered requirements and orphan refs
    let text = failures.join("\n");
    assert!(text.contains("FR-MISC-004"), "missing req must appear");
    assert!(
        text.contains("FR-ORPHAN-777"),
        "orphan annotation must appear"
    );
    assert!(text.contains("TASK-003"), "orphan task must appear");
}

#[test]
fn test_empty_project_all_missing() {
    // @req SCS-SCAN-004
    let dir = fixture("empty_project");
    let config = ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        dir.join("src"),
    );
    let data = scan_project(&config).expect("scan empty_project");
    assert_eq!(data.requirements.len(), 1);
    assert_eq!(data.requirements[0].status, CoverageStatus::Missing);
    assert_eq!(data.stats.coverage, 0.0);
}

#[test]
fn test_requirement_stats_totals() {
    // @req SCS-SCAN-004
    let data = scan_project(&valid_config()).expect("scan valid_project");
    assert_eq!(data.stats.requirements.total, 5);
    assert_eq!(data.stats.requirements.by_status.get("covered"), Some(&2));
    assert_eq!(data.stats.requirements.by_status.get("partial"), Some(&2));
    assert_eq!(data.stats.requirements.by_status.get("missing"), Some(&1));
}
