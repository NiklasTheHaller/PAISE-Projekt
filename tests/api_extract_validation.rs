use std::{future::Future, pin::Pin, sync::Arc};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use docupulse::{
    api::extract::{ExtractionService, MAX_UPLOAD_BYTES},
    build_app_with_extraction_service,
    config::AppConfig,
    domain::{
        request::ExtractionRequest,
        response::{DocumentMeta, ErrorResponse, ExtractionResponse, ExtractionSource},
    },
    error::{AppError, ErrorCode},
};
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;

struct DummyOkService;

impl ExtractionService for DummyOkService {
    fn extract<'a>(
        &'a self,
        request: ExtractionRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractionResponse, AppError>> + Send + 'a>> {
        Box::pin(async move {
            Ok(ExtractionResponse {
                status: "success".to_string(),
                extraction_source: ExtractionSource::Local,
                document: DocumentMeta {
                    filename: request.filename,
                    pages: 1,
                },
                data: json!({"ok": true}),
                processing_time_ms: 1,
            })
        })
    }
}

fn multipart_request(boundary: &str, body: Vec<u8>) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/v1/extract")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .expect("request should build")
}

fn build_multipart_body(
    boundary: &str,
    file: Option<(&str, &[u8])>,
    fields: &[(&str, &str)],
) -> Vec<u8> {
    let mut body = Vec::new();
    if let Some((filename, bytes)) = file {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/pdf\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    for (name, value) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

async fn read_error(response: axum::response::Response) -> (StatusCode, ErrorResponse) {
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(
        content_type.starts_with("application/json"),
        "expected JSON error response, got {content_type:?}"
    );
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body should collect")
        .to_bytes();
    let parsed: ErrorResponse = serde_json::from_slice(&bytes).expect("valid ErrorResponse JSON");
    assert_eq!(parsed.status, "error");
    (status, parsed)
}

#[tokio::test]
async fn rejects_missing_file_with_invalid_parameters() {
    let app = build_app_with_extraction_service(AppConfig::default(), Arc::new(DummyOkService));
    let body = build_multipart_body("BOUNDARY1", None, &[("profile", "invoice")]);
    let resp = app
        .oneshot(multipart_request("BOUNDARY1", body))
        .await
        .unwrap();
    let (status, err) = read_error(resp).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err.error_code, ErrorCode::InvalidParameters);
}

#[tokio::test]
async fn rejects_xor_violations_on_profile_and_schema() {
    let app = build_app_with_extraction_service(AppConfig::default(), Arc::new(DummyOkService));

    // Neither profile nor schema
    let body_neither = build_multipart_body("B1", Some(("a.pdf", b"%PDF-1.4")), &[]);
    let (status, err) = read_error(
        app.clone()
            .oneshot(multipart_request("B1", body_neither))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err.error_code, ErrorCode::InvalidParameters);

    // Both profile and schema
    let body_both = build_multipart_body(
        "B2",
        Some(("a.pdf", b"%PDF-1.4")),
        &[("profile", "invoice"), ("schema", r#"{"type":"object"}"#)],
    );
    let (status, err) = read_error(
        app.oneshot(multipart_request("B2", body_both))
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err.error_code, ErrorCode::InvalidParameters);
}

#[tokio::test]
async fn rejects_unsupported_profile() {
    let app = build_app_with_extraction_service(AppConfig::default(), Arc::new(DummyOkService));
    let body = build_multipart_body(
        "B3",
        Some(("a.pdf", b"%PDF-1.4")),
        &[("profile", "receipt")],
    );
    let (status, err) = read_error(app.oneshot(multipart_request("B3", body)).await.unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err.error_code, ErrorCode::UnsupportedProfile);
}

#[tokio::test]
async fn rejects_invalid_custom_schema_with_400() {
    let app = build_app_with_extraction_service(AppConfig::default(), Arc::new(DummyOkService));
    let body = build_multipart_body(
        "B4",
        Some(("a.pdf", b"%PDF-1.4")),
        &[("schema", "{bad-json")],
    );
    let (status, err) = read_error(app.oneshot(multipart_request("B4", body)).await.unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err.error_code, ErrorCode::InvalidSchema);
}

#[tokio::test]
async fn rejects_oversized_upload_with_json_413() {
    let app = build_app_with_extraction_service(AppConfig::default(), Arc::new(DummyOkService));
    let oversized = vec![b'A'; MAX_UPLOAD_BYTES + 1];
    let body = build_multipart_body(
        "B5",
        Some(("big.pdf", &oversized)),
        &[("profile", "invoice")],
    );
    let (status, err) = read_error(app.oneshot(multipart_request("B5", body)).await.unwrap()).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(err.error_code, ErrorCode::FileTooLarge);
}

#[tokio::test]
async fn rejects_non_multipart_content_type_as_json_400() {
    let app = build_app_with_extraction_service(AppConfig::default(), Arc::new(DummyOkService));
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/extract")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .unwrap();
    let (status, err) = read_error(app.oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err.error_code, ErrorCode::InvalidParameters);
}
