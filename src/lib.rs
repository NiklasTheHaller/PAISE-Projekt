pub mod api;
pub mod config;
pub mod domain;
pub mod error;
pub mod extractor;
pub mod pdf;
pub mod validation;

use std::sync::Arc;

use axum::Router;

use crate::{
    api::{
        AppState,
        extract::{ExtractionService, StubExtractionService},
    },
    config::AppConfig,
};

/// Constructs the runnable DocuPulse Axum application from the given configuration.
pub fn build_app(config: AppConfig) -> Router {
    let extraction_service: Arc<dyn ExtractionService> = Arc::new(StubExtractionService);
    build_app_with_extraction_service(config, extraction_service)
}

/// Constructs the router with a custom `ExtractionService` (used for tests and pipeline wiring).
pub fn build_app_with_extraction_service(
    config: AppConfig,
    extraction_service: Arc<dyn ExtractionService>,
) -> Router {
    let state = AppState {
        config: Arc::new(config),
        extraction_service,
    };
    api::build_router(state)
}
