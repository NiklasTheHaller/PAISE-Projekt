use std::fmt;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use crate::domain::response::ErrorResponse;

/// Machine-readable error codes returned by the DocuPulse API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    InvalidParameters,
    UnsupportedProfile,
    InvalidSchema,
    InvalidPdf,
    EncryptedPdf,
    FileTooLarge,
    PageLimitExceeded,
    EmptyTextLayer,
    SchemaValidationFailed,
    UpstreamAiError,
    LlmFallbackUnavailable,
    UpstreamAiTimeout,
    InternalError,
}

impl ErrorCode {
    /// Returns the HTTP status code associated with this error code.
    pub fn status_code(self) -> StatusCode {
        match self {
            Self::InvalidParameters
            | Self::UnsupportedProfile
            | Self::InvalidSchema
            | Self::InvalidPdf
            | Self::EncryptedPdf => StatusCode::BAD_REQUEST,
            Self::FileTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::PageLimitExceeded | Self::EmptyTextLayer | Self::SchemaValidationFailed => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            Self::UpstreamAiError => StatusCode::BAD_GATEWAY,
            Self::LlmFallbackUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::UpstreamAiTimeout => StatusCode::GATEWAY_TIMEOUT,
            Self::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// Unified application error mapped to a JSON HTTP response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid_parameters(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidParameters, message)
    }

    pub fn unsupported_profile(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UnsupportedProfile, message)
    }

    pub fn invalid_schema(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidSchema, message)
    }

    pub fn invalid_pdf(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidPdf, message)
    }

    pub fn encrypted_pdf(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::EncryptedPdf, message)
    }

    pub fn file_too_large(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::FileTooLarge, message)
    }

    pub fn page_limit_exceeded(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::PageLimitExceeded, message)
    }

    pub fn empty_text_layer(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::EmptyTextLayer, message)
    }

    pub fn schema_validation_failed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::SchemaValidationFailed, message)
    }

    pub fn upstream_ai_error(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UpstreamAiError, message)
    }

    pub fn llm_fallback_unavailable(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::LlmFallbackUnavailable, message)
    }

    pub fn upstream_ai_timeout(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::UpstreamAiTimeout, message)
    }

    pub fn internal_error(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InternalError, message)
    }

    pub fn status_code(&self) -> StatusCode {
        self.code.status_code()
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let body = ErrorResponse {
            status: "error".to_string(),
            error_code: self.code,
            message: self.message,
        };
        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_map_to_expected_http_statuses() {
        assert_eq!(
            ErrorCode::InvalidParameters.status_code(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ErrorCode::UnsupportedProfile.status_code(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ErrorCode::InvalidSchema.status_code(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(ErrorCode::InvalidPdf.status_code(), StatusCode::BAD_REQUEST);
        assert_eq!(
            ErrorCode::EncryptedPdf.status_code(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ErrorCode::FileTooLarge.status_code(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(
            ErrorCode::PageLimitExceeded.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            ErrorCode::EmptyTextLayer.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            ErrorCode::SchemaValidationFailed.status_code(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            ErrorCode::UpstreamAiError.status_code(),
            StatusCode::BAD_GATEWAY
        );
        assert_eq!(
            ErrorCode::LlmFallbackUnavailable.status_code(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            ErrorCode::UpstreamAiTimeout.status_code(),
            StatusCode::GATEWAY_TIMEOUT
        );
        assert_eq!(
            ErrorCode::InternalError.status_code(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
