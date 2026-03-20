// @req SCS-TEST-001
// @req SCS-TEST-002
use std::{collections::HashMap, fs, path::PathBuf};

use sdd_coverage::{
    error::AppError,
    model::CoverageStatus,
    scanner::{ScanConfig, scan_project, strict_failures},
};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample_project")
}

fn fixture_config() -> ScanConfig {
    let fixture = fixture_dir();
    ScanConfig::new(
        fixture.join("requirements.yaml"),
        fixture.join("tasks.yaml"),
        fixture.join("src"),
        fixture.join("tests"),
    )
}

#[test]
fn test_scan_project_counts_and_orphans() {
    // @req SCS-TEST-001
    // @req SCS-TEST-002
    // @req SCS-CLI-002
    let result = scan_project(&fixture_config()).expect("fixture scan should succeed");

    assert_eq!(result.requirements.len(), 5);
    assert_eq!(result.annotations.len(), 8);
    assert_eq!(result.tasks.len(), 3);

    let statuses: HashMap<String, CoverageStatus> = result
        .requirements
        .iter()
        .map(|item| (item.id.clone(), item.status))
        .collect();

    assert_eq!(statuses.get("FR-AUTH-001"), Some(&CoverageStatus::Covered));
    assert_eq!(statuses.get("FR-AUTH-002"), Some(&CoverageStatus::Covered));
    assert_eq!(statuses.get("FR-API-003"), Some(&CoverageStatus::Partial));
    assert_eq!(statuses.get("AR-PERF-001"), Some(&CoverageStatus::Partial));
    assert_eq!(statuses.get("FR-MISC-004"), Some(&CoverageStatus::Missing));

    assert_eq!(result.stats.annotations.total, 8);
    assert_eq!(result.stats.annotations.r#impl, 6);
    assert_eq!(result.stats.annotations.test, 2);
    assert_eq!(result.stats.annotations.orphans, 1);

    assert_eq!(result.stats.tasks.total, 3);
    assert_eq!(result.stats.tasks.orphans, 1);

    assert_eq!(result.stats.requirements.total, 5);
    assert_eq!(result.stats.requirements.by_status.get("covered"), Some(&2));
    assert_eq!(result.stats.requirements.by_status.get("partial"), Some(&2));
    assert_eq!(result.stats.requirements.by_status.get("missing"), Some(&1));

    assert!((result.stats.coverage - 40.0).abs() < f64::EPSILON);
    assert!(!strict_failures(&result).is_empty());
}

#[test]
fn test_malformed_yaml_reports_location() {
    // @req SCS-SCAN-001
    // @req SCS-ERR-001
    let temp = tempfile::tempdir().expect("temp dir");
    let requirements = temp.path().join("requirements.yaml");
    let tasks = temp.path().join("tasks.yaml");
    let src = temp.path().join("src");
    let tests = temp.path().join("tests");

    fs::create_dir_all(&src).expect("create src dir");
    fs::create_dir_all(&tests).expect("create tests dir");

    fs::write(
        &requirements,
        "requirements:\n  - id: FR-TEST-001\n    title: invalid yaml: [\n",
    )
    .expect("write malformed requirements");
    fs::write(&tasks, "tasks: []\n").expect("write tasks");

    let config = ScanConfig::new(requirements, tasks, src, tests);
    let error = scan_project(&config).expect_err("scan must fail for malformed YAML");

    match error {
        AppError::Yaml { message, .. } => {
            assert!(
                message.contains("line"),
                "expected line info in message: {message}"
            );
        }
        other => panic!("expected YAML error, got {other}"),
    }
}
