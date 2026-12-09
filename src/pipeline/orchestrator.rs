use std::{future::Future, pin::Pin, sync::Arc, time::Instant};

use crate::{
    api::extract::ExtractionService,
    domain::{
        request::ExtractionRequest,
        response::{DocumentMeta, ExtractionResponse, ExtractionSource},
    },
    error::AppError,
    extractor::{
        llm::{LlmClient, LlmExtractionInput},
        local::SemanticEngine,
    },
    pdf::PdfParser,
    validation::OutputValidator,
};

/// Two-stage local-first hybrid extraction orchestrator.
pub struct Orchestrator {
    pdf_parser: Arc<dyn PdfParser>,
    semantic_engine: Arc<SemanticEngine>,
    llm_client: Arc<dyn LlmClient>,
}

impl Orchestrator {
    pub fn new(
        pdf_parser: Arc<dyn PdfParser>,
        semantic_engine: Arc<SemanticEngine>,
        llm_client: Arc<dyn LlmClient>,
    ) -> Self {
        Self {
            pdf_parser,
            semantic_engine,
            llm_client,
        }
    }
}

impl ExtractionService for Orchestrator {
    fn extract<'a>(
        &'a self,
        request: ExtractionRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractionResponse, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let started = Instant::now();
            let ExtractionRequest {
                filename,
                pdf_bytes,
                target,
            } = request;

            // Stage 0: CPU-bound PDF validation and text extraction in spawn_blocking;
            // `pdf_bytes` is moved in and dropped immediately once parsing finishes.
            let pdf_parser = Arc::clone(&self.pdf_parser);
            let parsed_doc =
                tokio::task::spawn_blocking(move || pdf_parser.parse(filename, pdf_bytes))
                    .await
                    .map_err(|err| {
                        AppError::internal_error(format!("PDF parser task failed: {err}"))
                    })??;

            let doc_meta = DocumentMeta {
                filename: parsed_doc.filename.clone(),
                pages: parsed_doc.page_count,
            };

            // Stage 1: Local in-memory semantic extraction in spawn_blocking.
            let semantic_engine = Arc::clone(&self.semantic_engine);
            let parsed_for_local = parsed_doc.clone();
            let target_for_local = target.clone();
            let draft = tokio::task::spawn_blocking(move || {
                semantic_engine.extract(&parsed_for_local, &target_for_local)
            })
            .await
            .map_err(|err| {
                AppError::internal_error(format!("local semantic extraction task failed: {err}"))
            })?;

            // Short-circuit locally if complete, plausible, and strictly valid.
            if draft.is_complete_and_plausible
                && let Ok(validated) =
                    OutputValidator::validate_value(&target, draft.partial_data.clone())
            {
                let processing_time_ms = started.elapsed().as_millis().max(1) as u64;
                tracing::info!(
                    pages = doc_meta.pages,
                    extraction_source = "local",
                    processing_time_ms = processing_time_ms,
                    "document extracted"
                );
                return Ok(ExtractionResponse {
                    status: "success".to_string(),
                    extraction_source: ExtractionSource::Local,
                    document: doc_meta,
                    data: validated,
                    processing_time_ms,
                });
            }

            // Stage 2: Cloud AI fallback via LlmClient.
            let llm_raw = self
                .llm_client
                .extract(LlmExtractionInput {
                    raw_text: parsed_doc.raw_text,
                    target: target.clone(),
                    partial_local_data: draft.partial_data,
                    missing_fields: draft.missing_required_fields,
                })
                .await?;

            let validated = OutputValidator::parse_and_validate(&target, &llm_raw)?;
            let processing_time_ms = started.elapsed().as_millis().max(1) as u64;

            tracing::info!(
                pages = doc_meta.pages,
                extraction_source = "cloud_ai",
                processing_time_ms = processing_time_ms,
                "document extracted"
            );

            Ok(ExtractionResponse {
                status: "success".to_string(),
                extraction_source: ExtractionSource::CloudAi,
                document: doc_meta,
                data: validated,
                processing_time_ms,
            })
        })
    }
}
