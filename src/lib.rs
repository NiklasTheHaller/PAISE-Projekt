pub mod api;
pub mod config;
pub mod domain;
pub mod error;
pub mod extractor;
pub mod pdf;
pub mod pipeline;
pub mod validation;

use std::sync::Arc;

use axum::Router;

use crate::{
    api::{AppState, extract::ExtractionService},
    config::AppConfig,
    extractor::{
        llm::{GeminiClient, LlmClient, UnconfiguredLlmClient},
        local::SemanticEngine,
    },
    pdf::{PdfParser, PureRustPdfParser},
    pipeline::Orchestrator,
};

/// Constructs the runnable DocuPulse Axum application with production adapters.
pub fn build_app(config: AppConfig) -> Router {
    let pdf_parser: Arc<dyn PdfParser> = Arc::new(PureRustPdfParser::new());
    let llm_client: Arc<dyn LlmClient> = match &config.gemini_api_key {
        Some(api_key) => match GeminiClient::new(
            api_key.clone(),
            config.gemini_model.clone(),
            config.gemini_api_base_url.clone(),
            config.gemini_timeout_secs,
        ) {
            Ok(client) => Arc::new(client),
            Err(err) => {
                tracing::error!(error = %err, "falling back to UnconfiguredLlmClient");
                Arc::new(UnconfiguredLlmClient)
            }
        },
        None => Arc::new(UnconfiguredLlmClient),
    };

    build_app_with_services(config, pdf_parser, llm_client)
}

/// Constructs the router with injected `PdfParser` and `LlmClient` ports (for offline tests).
pub fn build_app_with_services(
    config: AppConfig,
    pdf_parser: Arc<dyn PdfParser>,
    llm_client: Arc<dyn LlmClient>,
) -> Router {
    let orchestrator: Arc<dyn ExtractionService> = Arc::new(Orchestrator::new(
        pdf_parser,
        Arc::new(SemanticEngine::new()),
        llm_client,
    ));
    build_app_with_extraction_service(config, orchestrator)
}

/// Constructs the router with a custom `ExtractionService`.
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
