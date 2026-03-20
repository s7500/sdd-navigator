// @req SCS-API-001
// @req SCS-API-002
// @req SCS-API-003
pub mod handlers;
pub mod models;
pub mod routes;

use std::sync::Arc;

use crate::service::ScanService;

pub use routes::router;

pub type AppState = Arc<ScanService>;
