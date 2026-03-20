// @req SCS-SCAN-002
// @req SCS-SCAN-003
// @req SCS-ERR-002
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use regex::Regex;
use tracing::warn;
use walkdir::WalkDir;

use crate::model::{Annotation, AnnotationType};

use super::languages;

static REQ_ID_REGEX: OnceLock<Regex> = OnceLock::new();

fn req_id_regex() -> &'static Regex {
    REQ_ID_REGEX.get_or_init(|| Regex::new(r"@req\s+([A-Za-z0-9\-_]+)").expect("valid regex"))
}

/// Returns true if the given path string represents a test file.
pub fn is_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let file_name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    lower.contains("/tests/")
        || lower.contains("tests/")
        || lower.starts_with("tests/")
        || lower.contains("/test/")
        || file_name.starts_with("test_")
        || file_name.contains("_test.")
        || file_name.contains(".test.")
        || file_name.contains("_spec.")
}

fn is_supported_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(languages::is_supported_extension)
        .unwrap_or(false)
}

pub fn scan_directory(
    root: &Path,
    repo_root: &Path,
    default_type: Option<AnnotationType>,
    out: &mut Vec<Annotation>,
) {
    if !root.exists() {
        warn!(path = %root.display(), "scan directory does not exist, skipping");
        return;
    }

    let regex = req_id_regex();

    for entry in WalkDir::new(root) {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                warn!("walkdir error: {err}");
                continue;
            }
        };

        let path = entry.path();
        if !entry.file_type().is_file() || !is_supported_file(path) {
            continue;
        }

        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(err) => {
                warn!(path = %path.display(), "file read skipped: {err}");
                continue;
            }
        };

        let relative = relative_path(path, repo_root);
        scan_file(&relative, &content, default_type, regex, out);
    }
}

fn scan_file(
    relative: &str,
    content: &str,
    default_type: Option<AnnotationType>,
    regex: &Regex,
    out: &mut Vec<Annotation>,
) {
    let lines: Vec<&str> = content.lines().collect();
    let ann_type = if is_test_path(relative) {
        AnnotationType::Test
    } else {
        default_type.unwrap_or(AnnotationType::Impl)
    };

    for (idx, line) in lines.iter().enumerate() {
        for cap in regex.captures_iter(line) {
            let req_id = cap
                .get(1)
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            let snippet_end = usize::min(idx + 1, lines.len().saturating_sub(1));
            let snippet = lines[idx..=snippet_end].join("\n");
            out.push(Annotation {
                file: relative.to_string(),
                line: idx + 1,
                req_id,
                annotation_type: ann_type,
                snippet,
            });
        }
    }
}

fn relative_path(path: &Path, repo_root: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

pub fn scan_file_pub(
    relative: &str,
    content: &str,
    default_type: Option<AnnotationType>,
    out: &mut Vec<Annotation>,
) {
    scan_file(relative, content, default_type, req_id_regex(), out);
}

/// Return path relative to repo_root for test use.
pub fn make_relative(path: &Path, root: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}
