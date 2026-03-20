// @req SCS-TEST-001
// @req SCS-TEST-002
#![allow(dead_code)]
use std::path::PathBuf;

use sdd_coverage::scanner::ScanConfig;

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

pub fn valid_config() -> ScanConfig {
    let dir = fixture("valid_project");
    ScanConfig::new(
        dir.join("requirements.yaml"),
        dir.join("tasks.yaml"),
        dir.join("src"),
        dir.join("tests"),
    )
}
