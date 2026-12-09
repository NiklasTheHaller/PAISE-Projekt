use bytes::Bytes;

/// Built-in extraction profiles supported by DocuPulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractionProfile {
    Invoice,
}

impl ExtractionProfile {
    /// Parses a profile name string (case-sensitive `"invoice"`).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim() {
            "invoice" => Some(Self::Invoice),
            _ => None,
        }
    }
}

/// Target schema or built-in profile requested by the caller.
#[derive(Debug, Clone, PartialEq)]
pub enum ExtractionTarget {
    Profile(ExtractionProfile),
    CustomSchema(serde_json::Value),
}

/// In-memory extraction request passed from HTTP adapter into the pipeline.
#[derive(Debug, Clone)]
pub struct ExtractionRequest {
    pub filename: String,
    pub pdf_bytes: Bytes,
    pub target: ExtractionTarget,
}

/// Output produced by Stage 1 local semantic extraction.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalExtractionDraft {
    pub partial_data: serde_json::Value,
    pub missing_required_fields: Vec<String>,
    pub is_complete_and_plausible: bool,
}
