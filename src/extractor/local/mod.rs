pub mod invoice;
pub mod normalizer;

use crate::{
    domain::request::{ExtractionProfile, ExtractionTarget, LocalExtractionDraft},
    pdf::ParsedDocument,
};

/// Local Stage 1 semantic extraction engine operating purely in memory.
#[derive(Debug, Default, Clone, Copy)]
pub struct SemanticEngine;

impl SemanticEngine {
    pub fn new() -> Self {
        Self
    }

    /// Runs deterministic DE/EN heuristics and normalizers against the extracted PDF text.
    pub fn extract(&self, doc: &ParsedDocument, target: &ExtractionTarget) -> LocalExtractionDraft {
        match target {
            ExtractionTarget::Profile(ExtractionProfile::Invoice) => {
                invoice::extract_invoice_draft(&doc.raw_text)
            }
            ExtractionTarget::CustomSchema(_) => LocalExtractionDraft {
                partial_data: serde_json::json!({}),
                missing_required_fields: vec!["custom_schema".to_string()],
                is_complete_and_plausible: false,
            },
        }
    }
}
