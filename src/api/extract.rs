use std::{future::Future, pin::Pin};

use axum::{
    Json,
    extract::{
        State,
        multipart::{Multipart, MultipartRejection},
    },
    http::{HeaderMap, header},
};
use bytes::{BufMut, BytesMut};

use crate::{
    api::AppState,
    domain::{
        request::{ExtractionProfile, ExtractionRequest, ExtractionTarget},
        response::ExtractionResponse,
    },
    error::AppError,
    validation::compile_custom_schema,
};

/// Maximum accepted PDF file upload size (10 MiB).
pub const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;
const MAX_TEXT_FIELD_BYTES: usize = 128 * 1024;

/// Boundary trait decoupling the HTTP adapter from the extraction pipeline.
pub trait ExtractionService: Send + Sync {
    fn extract<'a>(
        &'a self,
        request: ExtractionRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractionResponse, AppError>> + Send + 'a>>;
}

/// Temporary Milestone 2 stub service before PDF parser and pipeline are wired.
pub struct StubExtractionService;

impl ExtractionService for StubExtractionService {
    fn extract<'a>(
        &'a self,
        _request: ExtractionRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractionResponse, AppError>> + Send + 'a>> {
        Box::pin(async {
            Err(AppError::internal_error(
                "extraction pipeline is not yet initialized",
            ))
        })
    }
}

/// `POST /api/v1/extract` handler validating multipart upload, size limits, and XOR parameters.
pub async fn extract_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Json<ExtractionResponse>, AppError> {
    check_content_length_header(&headers)?;

    let multipart = multipart.map_err(|err| {
        AppError::invalid_parameters(format!("invalid multipart/form-data request: {err}"))
    })?;

    let request = parse_multipart_request(multipart).await?;
    let response = state.extraction_service.extract(request).await?;
    Ok(Json(response))
}

fn check_content_length_header(headers: &HeaderMap) -> Result<(), AppError> {
    if let Some(val) = headers.get(header::CONTENT_LENGTH)
        && let Ok(raw) = val.to_str()
        && let Ok(len) = raw.trim().parse::<u64>()
        && len > (MAX_UPLOAD_BYTES as u64) + 64 * 1024
    {
        return Err(AppError::file_too_large(format!(
            "request payload exceeds maximum PDF upload size of {MAX_UPLOAD_BYTES} bytes"
        )));
    }
    Ok(())
}

async fn parse_multipart_request(mut multipart: Multipart) -> Result<ExtractionRequest, AppError> {
    let mut filename: Option<String> = None;
    let mut pdf_bytes = None;
    let mut profile_raw: Option<String> = None;
    let mut schema_raw: Option<String> = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::invalid_parameters(format!("malformed multipart field: {err}")))?
    {
        let field_name = field.name().unwrap_or_default().to_string();
        match field_name.as_str() {
            "file" => {
                if pdf_bytes.is_some() {
                    return Err(AppError::invalid_parameters(
                        "duplicate 'file' field is not allowed",
                    ));
                }
                let raw_name = field
                    .file_name()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("document.pdf")
                    .to_string();

                let mut buf = BytesMut::new();
                while let Some(chunk) = field.chunk().await.map_err(|err| {
                    AppError::invalid_parameters(format!("failed reading 'file' upload: {err}"))
                })? {
                    if buf.len().saturating_add(chunk.len()) > MAX_UPLOAD_BYTES {
                        return Err(AppError::file_too_large(format!(
                            "PDF upload exceeds maximum allowed size of {MAX_UPLOAD_BYTES} bytes"
                        )));
                    }
                    buf.put(chunk);
                }
                filename = Some(raw_name);
                pdf_bytes = Some(buf.freeze());
            }
            "profile" => {
                if profile_raw.is_some() {
                    return Err(AppError::invalid_parameters(
                        "duplicate 'profile' field is not allowed",
                    ));
                }
                profile_raw = Some(read_text_field(field, "profile").await?);
            }
            "schema" => {
                if schema_raw.is_some() {
                    return Err(AppError::invalid_parameters(
                        "duplicate 'schema' field is not allowed",
                    ));
                }
                schema_raw = Some(read_text_field(field, "schema").await?);
            }
            _ => {
                // Drain unknown fields safely up to a small cap or reject? Ignore gracefully while bounding memory.
                let _ = read_text_field(field, "unknown").await?;
            }
        }
    }

    let pdf_bytes = pdf_bytes
        .ok_or_else(|| AppError::invalid_parameters("missing required multipart field 'file'"))?;
    let filename = filename.unwrap_or_else(|| "document.pdf".to_string());

    let target = resolve_extraction_target(profile_raw, schema_raw)?;

    Ok(ExtractionRequest {
        filename,
        pdf_bytes,
        target,
    })
}

async fn read_text_field(
    mut field: axum::extract::multipart::Field<'_>,
    name: &str,
) -> Result<String, AppError> {
    let mut buf = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(|err| {
        AppError::invalid_parameters(format!("failed reading '{name}' field: {err}"))
    })? {
        if buf.len().saturating_add(chunk.len()) > MAX_TEXT_FIELD_BYTES {
            return Err(AppError::invalid_parameters(format!(
                "field '{name}' exceeds maximum text length"
            )));
        }
        buf.extend_from_slice(&chunk);
    }
    String::from_utf8(buf)
        .map_err(|_| AppError::invalid_parameters(format!("field '{name}' must be valid UTF-8")))
}

fn resolve_extraction_target(
    profile_raw: Option<String>,
    schema_raw: Option<String>,
) -> Result<ExtractionTarget, AppError> {
    let profile_opt = profile_raw
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let schema_opt = schema_raw
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    match (profile_opt, schema_opt) {
        (Some(_), Some(_)) => Err(AppError::invalid_parameters(
            "parameters 'profile' and 'schema' are mutually exclusive; provide only one",
        )),
        (None, None) => Err(AppError::invalid_parameters(
            "either 'profile' or 'schema' must be provided",
        )),
        (Some(profile_name), None) => {
            let profile = ExtractionProfile::from_name(&profile_name).ok_or_else(|| {
                AppError::unsupported_profile(format!(
                    "unsupported profile '{profile_name}'; supported profiles: invoice"
                ))
            })?;
            Ok(ExtractionTarget::Profile(profile))
        }
        (None, Some(schema_json)) => {
            let (schema, _validator) = compile_custom_schema(&schema_json)?;
            Ok(ExtractionTarget::CustomSchema(schema))
        }
    }
}
