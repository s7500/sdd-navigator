// @req SCS-SCAN-001
// @req SCS-SCAN-002
// @req SCS-SCAN-003
// @req SCS-SCAN-004
// @req SCS-SCAN-005
// @req SCS-CLI-001
// @req SCS-CLI-002
// @req SCS-TEST-001
// @req SCS-TEST-002
pub mod annotations;
pub mod coverage;
pub mod languages;
pub mod requirements;
pub mod tasks;

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use chrono::Utc;

use crate::{
    error::AppError,
    model::{Annotation, AnnotationType, CoverageStatus, Requirement, ScanData, Task},
};

#[derive(Debug, Clone)]
pub struct ScanConfig {
    pub repo_root: PathBuf,
    pub requirements_path: PathBuf,
    pub tasks_path: PathBuf,
    pub source_dir: PathBuf,
    pub tests_dir: PathBuf,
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
        }
    }
}

pub fn default_tasks_path(requirements_path: &Path) -> PathBuf {
    requirements_path.parent().map_or_else(
        || PathBuf::from("tasks.yaml"),
        |parent| parent.join("tasks.yaml"),
    )
}

pub(super) fn load_yaml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, AppError> {
    let yaml = fs::read_to_string(path).map_err(|source| AppError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_yaml::from_str(&yaml).map_err(|err| AppError::from_yaml(path.to_path_buf(), err))
}

pub fn scan_project(config: &ScanConfig) -> Result<ScanData, AppError> {
    let scan_time = Utc::now();

    let mut requirements = requirements::load_requirements(&config.requirements_path, scan_time)?;
    let task_list = tasks::load_tasks(&config.tasks_path, scan_time)?;

    let mut annotation_list = Vec::new();
    annotations::scan_directory(
        &config.source_dir,
        &config.repo_root,
        Some(AnnotationType::Impl),
        &mut annotation_list,
    );
    annotations::scan_directory(
        &config.tests_dir,
        &config.repo_root,
        Some(AnnotationType::Test),
        &mut annotation_list,
    );

    annotation_list.sort_by(|l, r| l.file.cmp(&r.file).then_with(|| l.line.cmp(&r.line)));

    coverage::apply_coverage(&mut requirements, &annotation_list);
    requirements.sort_by(|l, r| l.id.cmp(&r.id));

    let stats = coverage::build_stats(&requirements, &annotation_list, &task_list, scan_time);

    Ok(ScanData {
        requirements,
        annotations: annotation_list,
        tasks: task_list,
        stats,
    })
}

pub fn strict_failures(data: &ScanData) -> Vec<String> {
    let req_ids: HashSet<&str> = data.requirements.iter().map(|r| r.id.as_str()).collect();
    let mut violations = Vec::new();

    for req in &data.requirements {
        if req.status != CoverageStatus::Covered {
            violations.push(format!(
                "requirement '{}' is not covered ({:?})",
                req.id, req.status
            ));
        }
    }

    for ann in &data.annotations {
        if !req_ids.contains(ann.req_id.as_str()) {
            violations.push(format!(
                "orphan annotation '{}' at {}:{}",
                ann.req_id, ann.file, ann.line
            ));
        }
    }

    for task in &data.tasks {
        if !req_ids.contains(task.requirement_id.as_str()) {
            violations.push(format!(
                "orphan task '{}' references '{}'",
                task.id, task.requirement_id
            ));
        }
    }

    violations
}

pub fn filter_orphan_annotations(
    annotations: &[Annotation],
    requirements: &[Requirement],
) -> Vec<Annotation> {
    let req_ids: HashSet<&str> = requirements.iter().map(|r| r.id.as_str()).collect();
    annotations
        .iter()
        .filter(|a| !req_ids.contains(a.req_id.as_str()))
        .cloned()
        .collect()
}

pub fn filter_orphan_tasks(tasks: &[Task], requirements: &[Requirement]) -> Vec<Task> {
    let req_ids: HashSet<&str> = requirements.iter().map(|r| r.id.as_str()).collect();
    tasks
        .iter()
        .filter(|t| !req_ids.contains(t.requirement_id.as_str()))
        .cloned()
        .collect()
}

pub fn is_test_path(path: &str) -> bool {
    annotations::is_test_path(path)
}
