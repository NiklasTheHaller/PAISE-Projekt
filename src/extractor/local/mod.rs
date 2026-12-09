pub mod invoice;
pub mod normalizer;
pub mod schema_kv;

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

    /// Runs deterministic DE/EN heuristics, table parsing, or custom-schema KV matching.
    pub fn extract(&self, doc: &ParsedDocument, target: &ExtractionTarget) -> LocalExtractionDraft {
        match target {
            ExtractionTarget::Profile(ExtractionProfile::Invoice) => {
                invoice::extract_invoice_draft(&doc.raw_text)
            }
            ExtractionTarget::CustomSchema(schema) => {
                schema_kv::extract_custom_schema_draft(&doc.raw_text, schema)
            }
        }
    }
}
