use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use docupulse::{api::health::HealthResponse, build_app, config::AppConfig};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn health_reports_unconfigured_fallback_by_default() {
    let app = build_app(AppConfig::default());

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("service should respond");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        content_type.starts_with("application/json"),
        "expected application/json content-type, got {content_type:?}"
    );

    let body_bytes = response
        .into_body()
        .collect()
        .await
        .expect("body should collect")
        .to_bytes();
    let parsed: HealthResponse =
        serde_json::from_slice(&body_bytes).expect("body should parse as HealthResponse");

    assert_eq!(
        parsed,
        HealthResponse {
            status: "ok".to_string(),
            service: "docupulse".to_string(),
            version: "0.1.0".to_string(),
            llm_fallback_configured: false,
        }
    );
}

#[tokio::test]
async fn health_reports_configured_fallback_without_leaking_key() {
    let config = AppConfig {
        gemini_api_key: Some("secret-test-key".to_string()),
        ..AppConfig::default()
    };
    let app = build_app(config);

    let response = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .expect("request should build"),
        )
        .await
        .expect("service should respond");

    assert_eq!(response.status(), StatusCode::OK);

    let body_bytes = response
        .into_body()
        .collect()
        .await
        .expect("body should collect")
        .to_bytes();
    let body_text = String::from_utf8(body_bytes.to_vec()).expect("utf8 body");
    assert!(!body_text.contains("secret-test-key"));

    let parsed: HealthResponse =
        serde_json::from_slice(&body_bytes).expect("body should parse as HealthResponse");
    assert!(parsed.llm_fallback_configured);
}
