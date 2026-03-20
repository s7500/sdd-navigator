// @req SCS-SCAN-001
// @req SCS-SCAN-002
// @req SCS-SCAN-003
// @req SCS-SCAN-004
// @req SCS-SCAN-005
// @req SCS-SCAN-006
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use chrono::Utc;
use regex::Regex;
use tracing::warn;
use walkdir::WalkDir;

use crate::{
    error::AppError,
    model::{
        Annotation, AnnotationStats, AnnotationType, CoverageStatus, Requirement, RequirementSeed,
        RequirementStats, RequirementType, ScanData, Stats, Task, TaskSeed, TaskStats, TaskStatus,
    },
};

#[derive(Debug, Clone)]
pub struct ScanConfig {
    pub repo_root: PathBuf,
    pub requirements_path: PathBuf,
    pub tasks_path: PathBuf,
    pub source_dir: PathBuf,
    pub tests_dir: PathBuf,
    pub rules: ScanRules,
}

impl ScanConfig {
    pub fn new(
        requirements_path: PathBuf,
        tasks_path: PathBuf,
        source_dir: PathBuf,
        tests_dir: PathBuf,
    ) -> Self {
        let repo_root = requirements_path
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);

        Self {
            repo_root,
            requirements_path,
            tasks_path,
            source_dir,
            tests_dir,
            rules: ScanRules::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ScanRules {
    pub annotation_pattern: &'static str,
    pub supported_extensions: &'static [&'static str],
    pub test_directory_markers: &'static [&'static str],
    pub test_file_prefixes: &'static [&'static str],
    pub test_file_infixes: &'static [&'static str],
}

impl Default for ScanRules {
    fn default() -> Self {
        Self {
            annotation_pattern: r"@req\s+([A-Za-z0-9\-_]+)",
            supported_extensions: &["rs", "ts", "js", "py", "dart", "go"],
            test_directory_markers: &["/tests/", "tests/"],
            test_file_prefixes: &["test_"],
            test_file_infixes: &["_test.", ".test."],
        }
    }
}

impl ScanRules {
    fn annotation_regex(self) -> Result<Regex, AppError> {
        Regex::new(self.annotation_pattern)
            .map_err(|error| AppError::internal(format!("invalid annotation regex: {error}")))
    }

    fn is_supported_source_file(self, path: &Path) -> bool {
        let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
            return false;
        };
        self.supported_extensions.contains(&extension)
    }

    fn is_test_path(self, path: &str) -> bool {
        let lowered = path.to_ascii_lowercase();
        let file_name = Path::new(path)
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();

        self.test_directory_markers
            .iter()
            .any(|marker| lowered.contains(marker))
            || self
                .test_file_prefixes
                .iter()
                .any(|prefix| file_name.starts_with(prefix))
            || self
                .test_file_infixes
                .iter()
                .any(|infix| file_name.contains(infix))
    }
}

pub fn default_tasks_path(requirements_path: &Path) -> PathBuf {
    requirements_path.parent().map_or_else(
        || PathBuf::from("tasks.yaml"),
        |parent| parent.join("tasks.yaml"),
    )
}

pub fn scan_project(config: &ScanConfig) -> Result<ScanData, AppError> {
    let scan_time = Utc::now();

    let mut requirements = load_requirements(&config.requirements_path, scan_time)?;
    let tasks = load_tasks(&config.tasks_path, scan_time)?;

    let annotation_regex = config.rules.annotation_regex()?;

    let mut annotations = Vec::new();
    scan_directory(
        &config.source_dir,
        &config.repo_root,
        &config.rules,
        Some(AnnotationType::Impl),
        &annotation_regex,
        &mut annotations,
    );
    scan_directory(
        &config.tests_dir,
        &config.repo_root,
        &config.rules,
        Some(AnnotationType::Test),
        &annotation_regex,
        &mut annotations,
    );

    annotations.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then_with(|| left.line.cmp(&right.line))
    });

    apply_coverage(&mut requirements, &annotations);
    requirements.sort_by(|left, right| left.id.cmp(&right.id));

    let stats = build_stats(&requirements, &annotations, &tasks, scan_time);

    Ok(ScanData {
        requirements,
        annotations,
        tasks,
        stats,
    })
}

pub fn strict_failures(data: &ScanData) -> Vec<String> {
    let requirement_ids: HashSet<&str> = data
        .requirements
        .iter()
        .map(|item| item.id.as_str())
        .collect();

    let mut violations = Vec::new();

    for requirement in &data.requirements {
        if requirement.status != CoverageStatus::Covered {
            violations.push(format!(
                "requirement '{}' is not covered ({:?})",
                requirement.id, requirement.status
            ));
        }
    }

    for annotation in &data.annotations {
        if !requirement_ids.contains(annotation.req_id.as_str()) {
            violations.push(format!(
                "orphan annotation '{}' at {}:{}",
                annotation.req_id, annotation.file, annotation.line
            ));
        }
    }

    for task in &data.tasks {
        if !requirement_ids.contains(task.requirement_id.as_str()) {
            violations.push(format!(
                "orphan task '{}' references '{}'",
                task.id, task.requirement_id
            ));
        }
    }

    violations
}

fn load_requirements(
    path: &Path,
    scan_time: chrono::DateTime<Utc>,
) -> Result<Vec<Requirement>, AppError> {
    let yaml = fs::read_to_string(path).map_err(|source| AppError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    let parsed: crate::model::RequirementsFile = serde_yaml::from_str(&yaml)
        .map_err(|error| AppError::from_yaml(path.to_path_buf(), error))?;

    let mut requirements = Vec::with_capacity(parsed.requirements.len());

    for seed in parsed.requirements {
        requirements.push(requirement_from_seed(seed, scan_time));
    }

    Ok(requirements)
}

fn load_tasks(path: &Path, scan_time: chrono::DateTime<Utc>) -> Result<Vec<Task>, AppError> {
    let yaml = fs::read_to_string(path).map_err(|source| AppError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    let parsed: crate::model::TasksFile = serde_yaml::from_str(&yaml)
        .map_err(|error| AppError::from_yaml(path.to_path_buf(), error))?;

    let mut tasks = Vec::with_capacity(parsed.tasks.len());

    for seed in parsed.tasks {
        tasks.push(task_from_seed(seed, scan_time));
    }

    tasks.sort_by(|left, right| left.id.cmp(&right.id));

    Ok(tasks)
}

fn requirement_from_seed(seed: RequirementSeed, now: chrono::DateTime<Utc>) -> Requirement {
    let req_type = seed
        .requirement_type
        .unwrap_or_else(|| RequirementType::from_requirement_id(&seed.id));

    Requirement {
        id: seed.id,
        requirement_type: req_type,
        title: seed.title,
        description: seed.description,
        status: CoverageStatus::Missing,
        created_at: seed.created_at.unwrap_or(now),
        updated_at: seed.updated_at.unwrap_or(now),
    }
}

fn task_from_seed(seed: TaskSeed, now: chrono::DateTime<Utc>) -> Task {
    Task {
        id: seed.id,
        requirement_id: seed.requirement_id,
        title: seed.title,
        status: seed.status,
        assignee: seed.assignee,
        created_at: seed.created_at.unwrap_or(now),
        updated_at: seed.updated_at.unwrap_or(now),
    }
}

fn scan_directory(
    root: &Path,
    repo_root: &Path,
    rules: &ScanRules,
    default_type: Option<AnnotationType>,
    annotation_regex: &Regex,
    annotations: &mut Vec<Annotation>,
) {
    if !root.exists() {
        warn!(path = %root.display(), "scan directory does not exist, skipping");
        return;
    }

    for entry in WalkDir::new(root) {
        let entry = match entry {
            Ok(ok) => ok,
            Err(error) => {
                warn!("walkdir error: {error}");
                continue;
            }
        };

        let path = entry.path();
        if !entry.file_type().is_file() || !rules.is_supported_source_file(path) {
            continue;
        }

        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) => {
                warn!(path = %path.display(), "file read skipped: {error}");
                continue;
            }
        };

        let relative = relative_to_repo(path, repo_root);
        scan_file(
            &relative,
            &content,
            rules,
            default_type,
            annotation_regex,
            annotations,
        );
    }
}

fn scan_file(
    relative_file: &str,
    content: &str,
    rules: &ScanRules,
    default_type: Option<AnnotationType>,
    annotation_regex: &Regex,
    annotations: &mut Vec<Annotation>,
) {
    let lines: Vec<&str> = content.lines().collect();

    for (index, line) in lines.iter().enumerate() {
        for captures in annotation_regex.captures_iter(line) {
            let req_id = captures
                .get(1)
                .map(|value| value.as_str().to_string())
                .unwrap_or_default();

            let snippet_end = usize::min(index + 1, lines.len().saturating_sub(1));
            let snippet = lines[index..=snippet_end].join("\n");
            let annotation_type = if rules.is_test_path(relative_file) {
                AnnotationType::Test
            } else {
                default_type.unwrap_or(AnnotationType::Impl)
            };

            annotations.push(Annotation {
                file: relative_file.to_string(),
                line: index + 1,
                req_id,
                annotation_type,
                snippet,
            });
        }
    }
}

fn apply_coverage(requirements: &mut [Requirement], annotations: &[Annotation]) {
    let mut counts: HashMap<String, (usize, usize)> = HashMap::new();

    for annotation in annotations {
        let entry = counts.entry(annotation.req_id.clone()).or_default();
        match annotation.annotation_type {
            AnnotationType::Impl => entry.0 += 1,
            AnnotationType::Test => entry.1 += 1,
        }
    }

    for requirement in requirements {
        let (impl_count, test_count) = counts.get(&requirement.id).copied().unwrap_or((0, 0));
        requirement.status = if impl_count > 0 && test_count > 0 {
            CoverageStatus::Covered
        } else if impl_count > 0 {
            CoverageStatus::Partial
        } else {
            CoverageStatus::Missing
        };
    }
}

fn build_stats(
    requirements: &[Requirement],
    annotations: &[Annotation],
    tasks: &[Task],
    scan_time: chrono::DateTime<Utc>,
) -> Stats {
    let requirement_ids: HashSet<&str> = requirements.iter().map(|item| item.id.as_str()).collect();

    let mut by_type: BTreeMap<String, usize> = RequirementType::ALL
        .into_iter()
        .map(|value| (value.as_str().to_string(), 0))
        .collect();

    let mut by_status: BTreeMap<String, usize> = CoverageStatus::ALL
        .into_iter()
        .map(|value| (value.as_str().to_string(), 0))
        .collect();

    let mut covered = 0usize;

    for requirement in requirements {
        *by_type
            .entry(requirement.requirement_type.as_str().to_string())
            .or_insert(0) += 1;
        *by_status
            .entry(requirement.status.as_str().to_string())
            .or_insert(0) += 1;
        if requirement.status == CoverageStatus::Covered {
            covered += 1;
        }
    }

    let mut task_statuses: BTreeMap<String, usize> = TaskStatus::ALL
        .into_iter()
        .map(|value| (value.as_str().to_string(), 0))
        .collect();

    let mut task_orphans = 0usize;

    for task in tasks {
        *task_statuses
            .entry(task.status.as_str().to_string())
            .or_insert(0) += 1;
        if !requirement_ids.contains(task.requirement_id.as_str()) {
            task_orphans += 1;
        }
    }

    let mut impl_count = 0usize;
    let mut test_count = 0usize;
    let mut annotation_orphans = 0usize;

    for annotation in annotations {
        match annotation.annotation_type {
            AnnotationType::Impl => impl_count += 1,
            AnnotationType::Test => test_count += 1,
        }

        if !requirement_ids.contains(annotation.req_id.as_str()) {
            annotation_orphans += 1;
        }
    }

    let coverage = if requirements.is_empty() {
        0.0
    } else {
        (covered as f64 / requirements.len() as f64) * 100.0
    };

    Stats {
        requirements: RequirementStats {
            total: requirements.len(),
            by_type,
            by_status,
        },
        annotations: AnnotationStats {
            total: annotations.len(),
            r#impl: impl_count,
            test: test_count,
            orphans: annotation_orphans,
        },
        tasks: TaskStats {
            total: tasks.len(),
            by_status: task_statuses,
            orphans: task_orphans,
        },
        coverage,
        last_scan_at: scan_time,
    }
}

fn relative_to_repo(path: &Path, repo_root: &Path) -> String {
    let relative = path.strip_prefix(repo_root).unwrap_or(path);
    relative.to_string_lossy().replace('\\', "/")
}

pub fn is_supported_source_file(path: &Path) -> bool {
    ScanRules::default().is_supported_source_file(path)
}

pub fn is_test_path(path: &str) -> bool {
    ScanRules::default().is_test_path(path)
}

pub fn filter_orphan_annotations(
    annotations: &[Annotation],
    requirements: &[Requirement],
) -> Vec<Annotation> {
    let requirement_ids: HashSet<&str> = requirements.iter().map(|item| item.id.as_str()).collect();
    annotations
        .iter()
        .filter(|annotation| !requirement_ids.contains(annotation.req_id.as_str()))
        .cloned()
        .collect()
}

pub fn filter_orphan_tasks(tasks: &[Task], requirements: &[Requirement]) -> Vec<Task> {
    let requirement_ids: HashSet<&str> = requirements.iter().map(|item| item.id.as_str()).collect();
    tasks
        .iter()
        .filter(|task| !requirement_ids.contains(task.requirement_id.as_str()))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    // @req SCS-TEST-001
    // @req SCS-TEST-002
    use super::{is_supported_source_file, is_test_path};

    #[test]
    fn test_is_supported_source_file() {
        // @req SCS-TEST-002
        assert!(is_supported_source_file(std::path::Path::new("x.rs")));
        assert!(is_supported_source_file(std::path::Path::new("x.ts")));
        assert!(is_supported_source_file(std::path::Path::new("x.js")));
        assert!(is_supported_source_file(std::path::Path::new("x.py")));
        assert!(is_supported_source_file(std::path::Path::new("x.dart")));
        assert!(is_supported_source_file(std::path::Path::new("x.go")));
        assert!(!is_supported_source_file(std::path::Path::new("x.txt")));
    }

    #[test]
    fn test_is_test_path_patterns() {
        // @req SCS-SCAN-002
        assert!(is_test_path("tests/api_test.rs"));
        assert!(is_test_path("src/test_auth.rs"));
        assert!(is_test_path("src/auth_test.go"));
        assert!(is_test_path("src/auth.test.ts"));
        assert!(!is_test_path("src/auth.rs"));
    }
}
