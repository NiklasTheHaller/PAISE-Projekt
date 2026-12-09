pub mod extract;
pub mod health;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use tower::limit::ConcurrencyLimitLayer;
use tower_http::trace::TraceLayer;

use crate::{
    api::extract::ExtractionService, config::AppConfig, domain::response::ErrorResponse,
    error::ErrorCode,
};

/// Shared application state injected into HTTP handlers.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub extraction_service: Arc<dyn ExtractionService>,
}

/// Builds the HTTP router with middleware layers, endpoints, and JSON error fallbacks.
pub fn build_router(state: AppState) -> Router {
    let concurrency_limit = state.config.max_concurrent_requests.max(1);

    let extract_router = Router::new()
        .route("/api/v1/extract", post(extract::extract_handler))
        .layer(ConcurrencyLimitLayer::new(concurrency_limit))
        .layer(DefaultBodyLimit::disable());

    Router::new()
        .route("/health", get(health::health_handler))
        .merge(extract_router)
        .fallback(not_found_handler)
        .method_not_allowed_fallback(method_not_allowed_handler)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn not_found_handler() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorResponse {
            status: "error".to_string(),
            error_code: ErrorCode::InvalidParameters,
            message: "endpoint not found".to_string(),
        }),
    )
}

async fn method_not_allowed_handler() -> impl IntoResponse {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(ErrorResponse {
            status: "error".to_string(),
            error_code: ErrorCode::InvalidParameters,
            message: "HTTP method not allowed for this endpoint".to_string(),
        }),
    )
}
