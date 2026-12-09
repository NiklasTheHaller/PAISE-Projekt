use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};

use crate::api::AppState;

/// Health-check response returned by `GET /health`.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub llm_fallback_configured: bool,
}

/// Returns service liveness status and whether the optional Gemini fallback is configured.
pub async fn health_handler(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        service: "docupulse".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        llm_fallback_configured: state.config.llm_fallback_configured(),
    })
}
