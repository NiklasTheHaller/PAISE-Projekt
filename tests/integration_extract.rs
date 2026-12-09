mod common;

use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use docupulse::{
    api::extract::MAX_UPLOAD_BYTES,
    build_app, build_app_with_services,
    config::AppConfig,
    domain::response::{ErrorResponse, ExtractionResponse, ExtractionSource},
    error::{AppError, ErrorCode},
    extractor::llm::{LlmClient, LlmExtractionInput},
    pdf::PureRustPdfParser,
};
use http_body_util::BodyExt;
use serde_json::json;
use tower::ServiceExt;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

struct MockLlmClient {
    calls: AtomicUsize,
    last_input: Mutex<Option<LlmExtractionInput>>,
    response: Result<String, AppError>,
}

impl MockLlmClient {
    fn returning(raw: &str) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            last_input: Mutex::new(None),
            response: Ok(raw.to_string()),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn captured_input(&self) -> Option<LlmExtractionInput> {
        self.last_input.lock().expect("lock").clone()
    }
}

impl LlmClient for MockLlmClient {
    fn extract<'a>(
        &'a self,
        input: LlmExtractionInput,
    ) -> Pin<Box<dyn Future<Output = Result<String, AppError>> + Send + 'a>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            *self.last_input.lock().expect("lock") = Some(input);
            self.response.clone()
        })
    }
}

fn multipart_extract_request(
    filename: &str,
    pdf_bytes: &[u8],
    extra_fields: &[(&str, &str)],
) -> Request<Body> {
    let boundary = "DOCUPULSEBOUNDARY123";
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: application/pdf\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(pdf_bytes);
    body.extend_from_slice(b"\r\n");

    for (k, v) in extra_fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes(),
        );
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

    Request::builder()
        .method("POST")
        .uri("/api/v1/extract")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .expect("request builds")
}

async fn send_extract(
    app: Router,
    filename: &str,
    pdf_bytes: &[u8],
    fields: &[(&str, &str)],
) -> (StatusCode, Vec<u8>) {
    let resp = app
        .oneshot(multipart_extract_request(filename, pdf_bytes, fields))
        .await
        .expect("router responds");
    let status = resp.status();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(
        content_type.starts_with("application/json"),
        "expected application/json, got {content_type:?}"
    );
    let bytes = resp
        .into_body()
        .collect()
        .await
        .expect("body collects")
        .to_bytes()
        .to_vec();
    (status, bytes)
}

#[tokio::test]
async fn extracts_standard_invoice_locally_without_calling_llm() {
    let mock_llm = Arc::new(MockLlmClient::returning("{}"));
    let app = build_app_with_services(
        AppConfig::default(),
        Arc::new(PureRustPdfParser::new()),
        mock_llm.clone(),
    );

    let pdf = common::build_text_pdf(&[&[
        "Acme Cloud Services GmbH",
        "Rechnung",
        "Rechnungsnummer: RE-2026-9812",
        "Rechnungsdatum: 14.10.2026",
        "Pos Beschreibung Menge Einzelpreis Gesamt",
        "1 Server Hosting Q4 1 Stk 1.000,00 EUR 1.000,00 EUR",
        "Zwischensumme: 1.000,00 EUR",
        "MwSt. 19%: 190,00 EUR",
        "Gesamtbetrag: 1.190,00 EUR",
    ]]);

    let (status, bytes) = send_extract(app, "rechnung.pdf", &pdf, &[("profile", "invoice")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mock_llm.call_count(), 0);

    let parsed: ExtractionResponse = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed.status, "success");
    assert_eq!(parsed.extraction_source, ExtractionSource::Local);
    assert_eq!(parsed.document.filename, "rechnung.pdf");
    assert_eq!(parsed.document.pages, 1);
    assert!(parsed.processing_time_ms >= 1);
    assert_eq!(parsed.data["invoice_number"], "RE-2026-9812");
    assert_eq!(parsed.data["date"], "2026-10-14");
    assert_eq!(parsed.data["vendor"], "Acme Cloud Services GmbH");
    assert_eq!(parsed.data["currency"], "EUR");
    assert_eq!(parsed.data["total_amount"], 1190.0);
    assert_eq!(parsed.data["tax_amount"], 190.0);
    assert_eq!(parsed.data["line_items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn falls_back_to_cloud_ai_when_invoice_is_incomplete() {
    let llm_payload = r#"```json
    {
      "invoice_number": "RE-2026-777",
      "date": "2026-10-14",
      "vendor": "Unconventional Studio",
      "currency": "EUR",
      "total_amount": 450.0,
      "tax_amount": null,
      "line_items": []
    }
    ```"#;
    let mock_llm = Arc::new(MockLlmClient::returning(llm_payload));
    let app = build_app_with_services(
        AppConfig::default(),
        Arc::new(PureRustPdfParser::new()),
        mock_llm.clone(),
    );

    // Missing vendor suffix/label and missing invoice_number -> forces Stage 2 fallback.
    let pdf = common::build_text_pdf(&[&[
        "Unconventional Studio",
        "Honorarabrechnung fuer Workshop",
        "Datum: 14.10.2026",
        "Gesamtbetrag: 450,00 EUR",
    ]]);

    let (status, bytes) = send_extract(app, "studio.pdf", &pdf, &[("profile", "invoice")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mock_llm.call_count(), 1);

    let captured = mock_llm.captured_input().unwrap();
    assert_eq!(captured.partial_local_data["total_amount"], 450.0);
    assert!(
        captured
            .missing_fields
            .contains(&"invoice_number".to_string())
    );

    let parsed: ExtractionResponse = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed.extraction_source, ExtractionSource::CloudAi);
    assert_eq!(parsed.data["invoice_number"], "RE-2026-777");
    assert!(parsed.processing_time_ms >= 1);
}

#[tokio::test]
async fn returns_503_when_fallback_needed_and_api_key_missing() {
    let app = build_app(AppConfig::default());
    let pdf = common::build_text_pdf(&[&[
        "Freitext Dokument ohne Rechnungsnummer oder Tabellenstruktur",
        "Gesamtbetrag: 200,00 EUR",
    ]]);

    let (status, bytes) =
        send_extract(app, "incomplete.pdf", &pdf, &[("profile", "invoice")]).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let err: ErrorResponse = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(err.error_code, ErrorCode::LlmFallbackUnavailable);
}

#[tokio::test]
async fn extracts_custom_schema_locally_and_via_cloud_fallback() {
    let schema_str = r#"{
        "type": "object",
        "properties": {
            "recipient": { "type": "string" },
            "course_name": { "type": "string" },
            "grade": { "type": "number" }
        },
        "required": ["recipient", "course_name"]
    }"#;

    // 1) Local KV success
    let mock_llm_unused = Arc::new(MockLlmClient::returning("{}"));
    let app_local = build_app_with_services(
        AppConfig::default(),
        Arc::new(PureRustPdfParser::new()),
        mock_llm_unused.clone(),
    );
    let pdf_kv = common::build_text_pdf(&[&[
        "Zertifikat",
        "Recipient: Max Mustermann",
        "Course Name: AI-Driven Software Engineering",
        "Grade: 1.3",
    ]]);
    let (status, bytes) = send_extract(
        app_local,
        "zertifikat.pdf",
        &pdf_kv,
        &[("schema", schema_str)],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mock_llm_unused.call_count(), 0);
    let parsed: ExtractionResponse = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed.extraction_source, ExtractionSource::Local);
    assert_eq!(parsed.data["recipient"], "Max Mustermann");
    assert_eq!(parsed.data["grade"], 1.3);

    // 2) Prose document triggers Cloud AI fallback
    let mock_llm_used = Arc::new(MockLlmClient::returning(
        r#"{"recipient":"Erika Muster","course_name":"Rust Systems","grade":1.0}"#,
    ));
    let app_cloud = build_app_with_services(
        AppConfig::default(),
        Arc::new(PureRustPdfParser::new()),
        mock_llm_used.clone(),
    );
    let pdf_prose = common::build_text_pdf(&[&[
        "Hiermit bestaetigen wir, dass Erika Muster den Kurs Rust Systems mit 1.0 abgeschlossen hat.",
    ]]);
    let (status, bytes) = send_extract(
        app_cloud,
        "prose.pdf",
        &pdf_prose,
        &[("schema", schema_str)],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mock_llm_used.call_count(), 1);
    let parsed: ExtractionResponse = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(parsed.extraction_source, ExtractionSource::CloudAi);
    assert_eq!(parsed.data["recipient"], "Erika Muster");
}

#[tokio::test]
async fn returns_422_when_llm_output_violates_schema() {
    let mock_llm = Arc::new(MockLlmClient::returning(r#"{"recipient": 12345}"#));
    let app = build_app_with_services(
        AppConfig::default(),
        Arc::new(PureRustPdfParser::new()),
        mock_llm,
    );
    let pdf = common::build_text_pdf(&[&[
        "Dieses Zertifikat enthaelt nur Fliesstext ohne Key-Value-Muster.",
    ]]);
    let schema = r#"{"type":"object","properties":{"recipient":{"type":"string"}},"required":["recipient"]}"#;
    let (status, bytes) = send_extract(app, "bad.pdf", &pdf, &[("schema", schema)]).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let err: ErrorResponse = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(err.error_code, ErrorCode::SchemaValidationFailed);
}

#[tokio::test]
async fn covers_pdf_and_upstream_error_codes_end_to_end() {
    // INVALID_PDF
    let (status, bytes) = send_extract(
        build_app(AppConfig::default()),
        "bad.txt",
        b"not a pdf",
        &[("profile", "invoice")],
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        serde_json::from_slice::<ErrorResponse>(&bytes)
            .unwrap()
            .error_code,
        ErrorCode::InvalidPdf
    );

    // ENCRYPTED_PDF
    let (status, bytes) = send_extract(
        build_app(AppConfig::default()),
        "enc.pdf",
        &common::build_encrypted_marker_pdf(),
        &[("profile", "invoice")],
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        serde_json::from_slice::<ErrorResponse>(&bytes)
            .unwrap()
            .error_code,
        ErrorCode::EncryptedPdf
    );

    // FILE_TOO_LARGE
    let too_big = vec![b'0'; MAX_UPLOAD_BYTES + 1];
    let (status, bytes) = send_extract(
        build_app(AppConfig::default()),
        "big.pdf",
        &too_big,
        &[("profile", "invoice")],
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        serde_json::from_slice::<ErrorResponse>(&bytes)
            .unwrap()
            .error_code,
        ErrorCode::FileTooLarge
    );

    // PAGE_LIMIT_EXCEEDED
    let six_pages = common::build_text_pdf(&[
        &["Page 1 with enough printable text"],
        &["Page 2"],
        &["Page 3"],
        &["Page 4"],
        &["Page 5"],
        &["Page 6"],
    ]);
    let (status, bytes) = send_extract(
        build_app(AppConfig::default()),
        "six.pdf",
        &six_pages,
        &[("profile", "invoice")],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        serde_json::from_slice::<ErrorResponse>(&bytes)
            .unwrap()
            .error_code,
        ErrorCode::PageLimitExceeded
    );

    // EMPTY_TEXT_LAYER
    let scan_pdf = common::build_text_pdf(&[&[]]);
    let (status, bytes) = send_extract(
        build_app(AppConfig::default()),
        "scan.pdf",
        &scan_pdf,
        &[("profile", "invoice")],
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        serde_json::from_slice::<ErrorResponse>(&bytes)
            .unwrap()
            .error_code,
        ErrorCode::EmptyTextLayer
    );

    // Real GeminiClient -> wiremock UPSTREAM_AI_ERROR (502) and UPSTREAM_AI_TIMEOUT (504)
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "internal"})))
        .mount(&server)
        .await;

    let cfg_502 = AppConfig {
        gemini_api_key: Some("fake-key".to_string()),
        gemini_api_base_url: server.uri(),
        gemini_timeout_secs: 2,
        ..AppConfig::default()
    };
    let prose = common::build_text_pdf(&[&["Unstructured text forcing cloud fallback call"]]);
    let (status, bytes) = send_extract(
        build_app(cfg_502),
        "p.pdf",
        &prose,
        &[("profile", "invoice")],
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(
        serde_json::from_slice::<ErrorResponse>(&bytes)
            .unwrap()
            .error_code,
        ErrorCode::UpstreamAiError
    );

    let slow_server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_secs(3))
                .set_body_json(json!({})),
        )
        .mount(&slow_server)
        .await;

    let cfg_504 = AppConfig {
        gemini_api_key: Some("fake-key".to_string()),
        gemini_api_base_url: slow_server.uri(),
        gemini_timeout_secs: 1,
        ..AppConfig::default()
    };
    let (status, bytes) = send_extract(
        build_app(cfg_504),
        "p.pdf",
        &prose,
        &[("profile", "invoice")],
    )
    .await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT);
    assert_eq!(
        serde_json::from_slice::<ErrorResponse>(&bytes)
            .unwrap()
            .error_code,
        ErrorCode::UpstreamAiTimeout
    );
}
