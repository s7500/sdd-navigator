// @req SCS-SCAN-001
// @req SCS-ERR-001
use std::{fs, path::Path};

use chrono::{DateTime, Utc};

use crate::{
    error::AppError,
    model::{CoverageStatus, Requirement, RequirementSeed, RequirementType, RequirementsFile},
};

pub fn load_requirements(path: &Path, now: DateTime<Utc>) -> Result<Vec<Requirement>, AppError> {
    let yaml = fs::read_to_string(path).map_err(|source| AppError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    let parsed: RequirementsFile =
        serde_yaml::from_str(&yaml).map_err(|err| AppError::from_yaml(path.to_path_buf(), err))?;

    Ok(parsed
        .requirements
        .into_iter()
        .map(|seed| from_seed(seed, now))
        .collect())
}

fn from_seed(seed: RequirementSeed, now: DateTime<Utc>) -> Requirement {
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
