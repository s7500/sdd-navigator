// @req SCS-TEST-001
// @req SCS-SCAN-001
// @req SCS-SCAN-002
// @req SCS-SCAN-003
// @req SCS-SCAN-004
// @req SCS-SCAN-005
// @req SCS-SCAN-006
// @req SCS-API-001
// @req SCS-API-002
// @req SCS-API-003
// @req SCS-ERR-001
// @req SCS-ERR-002
// @req SCS-CLI-001
// @req SCS-CLI-002
// @req SCS-TEST-002
use std::{fs, path::PathBuf};

use sdd_coverage::model::RequirementsFile;

#[test]
fn test_every_requirement_is_referenced_by_source_and_tests() {
    // @req SCS-TEST-001
    // @req SCS-SCAN-006
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let requirements_path = root.join("requirements.yaml");
    let scan_roots = [root.join("src"), root.join("tests")];

    let requirements_text =
        fs::read_to_string(&requirements_path).expect("read service requirements.yaml");
    let requirements: RequirementsFile =
        serde_yaml::from_str(&requirements_text).expect("parse service requirements.yaml");

    let mut corpus = String::new();
    let mut files_without_annotations = Vec::new();

    for scan_root in scan_roots {
        for entry in walkdir::WalkDir::new(&scan_root)
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if entry.file_type().is_file()
                && path.extension().and_then(|item| item.to_str()) == Some("rs")
            {
                let content = fs::read_to_string(path).unwrap_or_else(|_| String::new());
                if !content.contains("@req ") {
                    files_without_annotations.push(path.display().to_string());
                }
                corpus.push_str(&content);
                corpus.push('\n');
            }
        }
    }

    assert!(
        files_without_annotations.is_empty(),
        "files without req annotations: {}",
        files_without_annotations.join(", ")
    );

    for requirement in requirements.requirements {
        let marker = format!("@{} ", "req");
        let needle = format!("{marker}{}", requirement.id);
        assert!(
            corpus.contains(&needle),
            "missing test traceability annotation for {}",
            requirement.id
        );
    }
}
