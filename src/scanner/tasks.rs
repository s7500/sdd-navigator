// @req SCS-SCAN-003
// @req SCS-SCAN-005
use std::{fs, path::Path};

use chrono::{DateTime, Utc};

use crate::{
    error::AppError,
    model::{Task, TaskSeed, TasksFile},
};

pub fn load_tasks(path: &Path, now: DateTime<Utc>) -> Result<Vec<Task>, AppError> {
    let yaml = fs::read_to_string(path).map_err(|source| AppError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    let parsed: TasksFile =
        serde_yaml::from_str(&yaml).map_err(|err| AppError::from_yaml(path.to_path_buf(), err))?;

    let mut tasks: Vec<Task> = parsed
        .tasks
        .into_iter()
        .map(|s| from_seed(s, now))
        .collect();
    tasks.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(tasks)
}

fn from_seed(seed: TaskSeed, now: DateTime<Utc>) -> Task {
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
