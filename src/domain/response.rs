use serde::{Deserialize, Serialize};

use crate::error::ErrorCode;

/// Origin of the extracted structured payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionSource {
    Local,
    CloudAi,
}

/// Metadata about the processed PDF document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentMeta {
    pub filename: String,
    pub pages: u32,
}

/// Standard success envelope returned by `POST /api/v1/extract`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractionResponse {
    pub status: String,
    pub extraction_source: ExtractionSource,
    pub document: DocumentMeta,
    pub data: serde_json::Value,
    pub processing_time_ms: u64,
}

/// Standard error envelope returned on all `4xx` and `5xx` responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub status: String,
    pub error_code: ErrorCode,
    pub message: String,
}
