// @req SCS-SCAN-001
// @req SCS-SCAN-002
// @req SCS-ERR-001
// @req SCS-ERR-002
// @req SCS-TEST-001
// @req SCS-TEST-002
use std::{fs, path::PathBuf};

use sdd_coverage::{
    error::AppError,
    scanner::{is_test_path, scan_project, ScanConfig},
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

// ─── Requirements parsing ────────────────────────────────────────────────────

#[test]
fn test_load_requirements_valid() {
    // @req SCS-SCAN-001
    let data = scan_project(&valid_config()).expect("valid project must scan");
    assert_eq!(data.requirements.len(), 5);
    let ids: Vec<&str> = data.requirements.iter().map(|r| r.id.as_str()).collect();
    assert!(ids.contains(&"FR-AUTH-001"));
    assert!(ids.contains(&"FR-MISC-004"));
}

#[test]
fn test_load_requirements_missing_file() {
    // @req SCS-SCAN-001
    // @req SCS-ERR-001
    let dir = fixture("valid_project");
    let config = ScanConfig::new(
        dir.join("nonexistent.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        dir.join("tests"),
    );
    let err = scan_project(&config).expect_err("missing file must fail");
    assert!(
        matches!(err, AppError::Io { .. }),
        "expected Io error, got: {err:?}"
    );
}

#[test]
fn test_load_requirements_malformed_yaml() {
    // @req SCS-SCAN-001
    // @req SCS-ERR-001
    let dir = fixture("malformed_yaml");
    let temp = tempfile::tempdir().expect("temp dir");
    let src = temp.path().join("src");
    let tests_dir = temp.path().join("tests");
    fs::create_dir_all(&src).expect("create src");
    fs::create_dir_all(&tests_dir).expect("create tests");

    let config = ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        src,
        tests_dir,
    );
    let err = scan_project(&config).expect_err("malformed YAML must fail");
    match err {
        AppError::Yaml { message, .. } => {
            assert!(
                message.contains("line"),
                "expected line info in error message, got: {message}"
            );
        }
        other => panic!("expected YAML error, got: {other:?}"),
    }
}

// ─── Annotation scanning ─────────────────────────────────────────────────────

#[test]
fn test_scan_annotations_all_languages() {
    // @req SCS-SCAN-002
    // @req SCS-TEST-002
    let dir = fixture("mixed_languages");
    let config = ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        dir.join("src"), // scan same dir as both — no test dir
    );
    let data = scan_project(&config).expect("mixed languages scan");
    // 6 files × 1 annotation each = 6 impl + 6 from "tests" scan of same dir
    // but since same dir, deduplication doesn't happen — we get 12
    // Actually: each scan pass is independent, so 6+6 but from same files.
    // The test dir here is same as src, so all will be classified as Test (by path type detection).
    // Let's just assert ≥ 6 unique req refs to FR-MIX-001.
    let mix_annotations: Vec<_> = data
        .annotations
        .iter()
        .filter(|a| a.req_id == "FR-MIX-001")
        .collect();
    assert!(
        !mix_annotations.is_empty(),
        "must have FR-MIX-001 annotations"
    );

    // Verify all 6 extensions were detected
    let extensions: std::collections::HashSet<&str> = mix_annotations
        .iter()
        .filter_map(|a| std::path::Path::new(&a.file).extension()?.to_str())
        .collect();

    for ext in &["rs", "ts", "js", "py", "go", "dart"] {
        assert!(extensions.contains(ext), "missing extension: {ext}");
    }
}

#[test]
fn test_scan_annotations_only_src_dir() {
    // @req SCS-SCAN-002
    // @req SCS-TEST-002
    let dir = fixture("mixed_languages");
    let temp = tempfile::tempdir().expect("temp dir");
    let empty_tests = temp.path().join("tests");
    fs::create_dir_all(&empty_tests).expect("create empty tests");

    let config = ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        empty_tests,
    );
    let data = scan_project(&config).expect("mixed languages scan");
    assert_eq!(
        data.annotations.len(),
        6,
        "exactly 6 annotations from 6 files"
    );
    assert!(
        data.annotations
            .iter()
            .all(|a| a.annotation_type == sdd_coverage::model::AnnotationType::Impl),
        "all from src/ should be impl"
    );
}

// ─── Test path classification ─────────────────────────────────────────────────

#[test]
fn test_is_test_path() {
    // @req SCS-SCAN-002
    assert!(is_test_path("tests/api_test.rs"), "tests/ dir");
    assert!(is_test_path("src/tests/thing.rs"), "src/tests/ dir");
    assert!(is_test_path("src/test_auth.rs"), "test_ prefix");
    assert!(is_test_path("src/auth_test.go"), "_test. infix");
    assert!(is_test_path("src/auth.test.ts"), ".test. infix");
    assert!(is_test_path("src/auth_spec.ts"), "_spec. infix");
    assert!(!is_test_path("src/auth.rs"), "plain impl file");
    assert!(
        !is_test_path("src/testing_utils.rs"),
        "does not start with test_"
    );
}
