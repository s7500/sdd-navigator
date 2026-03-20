// @req SCS-SCAN-004
// @req SCS-SCAN-003
use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Utc};

use crate::model::{
    Annotation, AnnotationStats, AnnotationType, CoverageStatus, Requirement, RequirementStats,
    RequirementType, Stats, Task, TaskStats, TaskStatus,
};

pub fn apply_coverage(requirements: &mut [Requirement], annotations: &[Annotation]) {
    let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
    for ann in annotations {
        let entry = counts.entry(ann.req_id.as_str()).or_default();
        match ann.annotation_type {
            AnnotationType::Impl => entry.0 += 1,
            AnnotationType::Test => entry.1 += 1,
        }
    }

    for req in requirements {
        let (impl_count, test_count) = counts.get(req.id.as_str()).copied().unwrap_or((0, 0));
        req.status = if impl_count > 0 && test_count > 0 {
            CoverageStatus::Covered
        } else if impl_count > 0 {
            CoverageStatus::Partial
        } else {
            CoverageStatus::Missing
        };
    }
}

pub fn build_stats(
    requirements: &[Requirement],
    annotations: &[Annotation],
    tasks: &[Task],
    scan_time: DateTime<Utc>,
) -> Stats {
    let req_ids: HashSet<&str> = requirements.iter().map(|r| r.id.as_str()).collect();

    let mut by_type: BTreeMap<String, usize> = RequirementType::ALL
        .into_iter()
        .map(|t| (t.as_str().to_string(), 0))
        .collect();

    let mut by_status: BTreeMap<String, usize> = CoverageStatus::ALL
        .into_iter()
        .map(|s| (s.as_str().to_string(), 0))
        .collect();

    let mut covered = 0usize;
    for req in requirements {
        *by_type
            .entry(req.requirement_type.as_str().to_string())
            .or_default() += 1;
        *by_status
            .entry(req.status.as_str().to_string())
            .or_default() += 1;
        if req.status == CoverageStatus::Covered {
            covered += 1;
        }
    }

    let mut task_by_status: BTreeMap<String, usize> = TaskStatus::ALL
        .into_iter()
        .map(|s| (s.as_str().to_string(), 0))
        .collect();
    let mut task_orphans = 0usize;
    for task in tasks {
        *task_by_status
            .entry(task.status.as_str().to_string())
            .or_default() += 1;
        if !req_ids.contains(task.requirement_id.as_str()) {
            task_orphans += 1;
        }
    }

    let mut impl_count = 0usize;
    let mut test_count = 0usize;
    let mut ann_orphans = 0usize;
    for ann in annotations {
        match ann.annotation_type {
            AnnotationType::Impl => impl_count += 1,
            AnnotationType::Test => test_count += 1,
        }
        if !req_ids.contains(ann.req_id.as_str()) {
            ann_orphans += 1;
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
            orphans: ann_orphans,
        },
        tasks: TaskStats {
            total: tasks.len(),
            by_status: task_by_status,
            orphans: task_orphans,
        },
        coverage,
        last_scan_at: scan_time,
    }
}
