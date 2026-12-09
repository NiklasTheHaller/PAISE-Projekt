pub mod api;
pub mod config;

use std::sync::Arc;

use axum::Router;

use crate::api::AppState;
use crate::config::AppConfig;

/// Constructs the runnable DocuPulse Axum application from the given configuration.
pub fn build_app(config: AppConfig) -> Router {
    let state = AppState {
        config: Arc::new(config),
    };
    api::build_router(state)
}
