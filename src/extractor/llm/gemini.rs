use std::{
    future::Future,
    pin::Pin,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    error::AppError,
    extractor::llm::{LlmClient, LlmExtractionInput, build_extraction_prompts, target_json_schema},
};

const API_REVISION_HEADER: &str = "2026-05-20";
const DEFAULT_RETRY_DELAYS_MS: [u64; 2] = [400, 1000];
const MIN_ATTEMPT_BUDGET: Duration = Duration::from_millis(250);

/// HTTP adapter calling Google Gemini's modern Interactions API (`POST /v1beta/interactions`).
#[derive(Clone)]
pub struct GeminiClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
    base_url: String,
    timeout: Duration,
    retry_delays: Vec<Duration>,
}

impl std::fmt::Debug for GeminiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeminiClient")
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl GeminiClient {
    /// Creates a new `GeminiClient` configured with rustls and a strict request timeout.
    pub fn new(
        api_key: String,
        model: String,
        base_url: String,
        timeout_secs: u64,
    ) -> Result<Self, AppError> {
        let timeout = Duration::from_secs(timeout_secs.max(1));
        let retry_delays = DEFAULT_RETRY_DELAYS_MS
            .into_iter()
            .map(Duration::from_millis)
            .collect();
        Self::with_retry_delays(api_key, model, base_url, timeout, retry_delays)
    }

    fn with_retry_delays(
        api_key: String,
        model: String,
        base_url: String,
        timeout: Duration,
        retry_delays: Vec<Duration>,
    ) -> Result<Self, AppError> {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|err| {
                AppError::internal_error(format!("failed to initialize Gemini HTTP client: {err}"))
            })?;

        Ok(Self {
            http,
            api_key,
            model,
            base_url: base_url.trim_end_matches('/').to_string(),
            timeout,
            retry_delays,
        })
    }
}

impl LlmClient for GeminiClient {
    fn extract<'a>(
        &'a self,
        input: LlmExtractionInput,
    ) -> Pin<Box<dyn Future<Output = Result<String, AppError>> + Send + 'a>> {
        Box::pin(async move {
            let endpoint = format!("{}/v1beta/interactions", self.base_url);
            let (system_instruction, user_input) = build_extraction_prompts(&input);
            let schema = target_json_schema(&input.target);

            let payload = json!({
                "model": self.model,
                "system_instruction": system_instruction,
                "input": user_input,
                "store": false,
                "response_format": {
                    "type": "text",
                    "mime_type": "application/json",
                    "schema": schema
                }
            });

            let deadline = Instant::now() + self.timeout;
            let total_attempts = self.retry_delays.len() + 1;

            for attempt in 1..=total_attempts {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    tracing::warn!(attempt, "Gemini API total timeout budget exhausted");
                    return Err(AppError::upstream_ai_timeout(
                        "Gemini API fallback request timed out",
                    ));
                }

                let response = match self
                    .http
                    .post(&endpoint)
                    .timeout(remaining)
                    .header("x-goog-api-key", &self.api_key)
                    .header("Content-Type", "application/json")
                    .header("Api-Revision", API_REVISION_HEADER)
                    .json(&payload)
                    .send()
                    .await
                {
                    Ok(resp) => resp,
                    Err(err) => return Err(map_reqwest_error(err)),
                };

                let status = response.status();
                if status.is_success() {
                    let body: Value = response.json().await.map_err(|err| {
                        AppError::upstream_ai_error(format!("invalid JSON from Gemini API: {err}"))
                    })?;

                    return extract_text_from_interaction(&body).ok_or_else(|| {
                        AppError::upstream_ai_error(
                            "Gemini API response contained no model output text",
                        )
                    });
                }

                let status_code = status.as_u16();
                let raw_error_body = response.text().await.unwrap_or_default();
                let upstream_error = safe_upstream_error_summary(&raw_error_body);
                tracing::warn!(
                    upstream_status = status_code,
                    attempt,
                    upstream_error = %upstream_error,
                    "Gemini API returned error status"
                );

                let is_retryable = matches!(status_code, 429 | 503);
                if is_retryable && let Some(delay) = self.retry_delays.get(attempt - 1).copied() {
                    let remaining_after = deadline.saturating_duration_since(Instant::now());
                    if remaining_after > delay + MIN_ATTEMPT_BUDGET {
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                }

                return Err(AppError::upstream_ai_error(format!(
                    "Gemini API returned HTTP {status_code}"
                )));
            }

            Err(AppError::upstream_ai_error(
                "Gemini API fallback failed after retries",
            ))
        })
    }
}

fn safe_upstream_error_summary(raw_body: &str) -> String {
    let trimmed = raw_body.trim();
    if trimmed.is_empty() {
        return "empty error body".to_string();
    }

    if let Ok(json_val) = serde_json::from_str::<Value>(trimmed) {
        let code = json_val
            .pointer("/error/code")
            .and_then(Value::as_str)
            .or_else(|| json_val.pointer("/error/status").and_then(Value::as_str));
        let msg = json_val
            .pointer("/error/message")
            .and_then(Value::as_str)
            .or_else(|| json_val.get("message").and_then(Value::as_str));

        let combined = match (code, msg) {
            (Some(c), Some(m)) => format!("{c}: {m}"),
            (None, Some(m)) => m.to_string(),
            (Some(c), None) => c.to_string(),
            (None, None) => trimmed.to_string(),
        };
        return truncate_single_line(&combined, 200);
    }

    truncate_single_line(trimmed, 200)
}

fn truncate_single_line(input: &str, max_chars: usize) -> String {
    let single_line: String = input
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max_chars)
        .collect();
    single_line.trim().to_string()
}

fn map_reqwest_error(err: reqwest::Error) -> AppError {
    if err.is_timeout() {
        tracing::warn!("Gemini API request timed out");
        AppError::upstream_ai_timeout("Gemini API fallback request timed out")
    } else {
        tracing::warn!("Gemini API request failed");
        AppError::upstream_ai_error("Gemini API fallback request failed")
    }
}

/// Extracts model output text from an Interactions API JSON response (`steps` or fallback `outputs`).
pub fn extract_text_from_interaction(body: &Value) -> Option<String> {
    if let Some(steps) = body.get("steps").and_then(Value::as_array) {
        for step in steps.iter().rev() {
            if step.get("type").and_then(Value::as_str) != Some("model_output") {
                continue;
            }
            if let Some(content) = step.get("content").and_then(Value::as_array) {
                let text: String = content
                    .iter()
                    .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|block| block.get("text").and_then(Value::as_str))
                    .collect();
                if !text.trim().is_empty() {
                    return Some(text);
                }
            }
        }
    }

    if let Some(outputs) = body.get("outputs").and_then(Value::as_array) {
        for output in outputs.iter().rev() {
            if let Some(text) = output.get("text").and_then(Value::as_str)
                && !text.trim().is_empty()
            {
                return Some(text.to_string());
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::request::{ExtractionProfile, ExtractionTarget},
        error::ErrorCode,
    };
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, header, method, path},
    };

    #[tokio::test]
    async fn sends_interactions_request_with_store_false_and_parses_steps() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1beta/interactions"))
            .and(header("x-goog-api-key", "test-api-key"))
            .and(header("Api-Revision", "2026-05-20"))
            .and(body_partial_json(json!({
                "model": "gemini-3.5-flash-lite",
                "store": false,
                "response_format": {
                    "type": "text",
                    "mime_type": "application/json"
                }
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "int_123",
                "status": "completed",
                "steps": [
                    {
                        "type": "model_output",
                        "content": [
                            { "type": "text", "text": "{\"recipient\":\"Max Mustermann\"}" }
                        ]
                    }
                ]
            })))
            .mount(&server)
            .await;

        let client = GeminiClient::new(
            "test-api-key".to_string(),
            "gemini-3.5-flash-lite".to_string(),
            server.uri(),
            5,
        )
        .expect("client builds");

        let schema = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": { "recipient": { "type": "string" } },
            "required": ["recipient"]
        });

        let raw = client
            .extract(LlmExtractionInput {
                raw_text: "Certificate for Max Mustermann".to_string(),
                target: ExtractionTarget::CustomSchema(schema),
                partial_local_data: json!({}),
                missing_fields: vec!["recipient".to_string()],
            })
            .await
            .expect("Gemini mock should succeed");

        assert_eq!(raw, r#"{"recipient":"Max Mustermann"}"#);
    }

    #[tokio::test]
    async fn retries_transient_503_and_succeeds() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1beta/interactions"))
            .respond_with(ResponseTemplate::new(503).set_body_json(json!({
                "error": { "code": "UNAVAILABLE", "message": "model overloaded" }
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/v1beta/interactions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "int_retry_ok",
                "status": "completed",
                "steps": [
                    {
                        "type": "model_output",
                        "content": [
                            { "type": "text", "text": "{\"recipient\":\"Retry Success\"}" }
                        ]
                    }
                ]
            })))
            .mount(&server)
            .await;

        let client = GeminiClient::with_retry_delays(
            "test-api-key".to_string(),
            "gemini-3.5-flash-lite".to_string(),
            server.uri(),
            Duration::from_secs(5),
            vec![Duration::from_millis(10)],
        )
        .unwrap();

        let raw = client
            .extract(LlmExtractionInput {
                raw_text: "Invoice text".to_string(),
                target: ExtractionTarget::Profile(ExtractionProfile::Invoice),
                partial_local_data: json!({}),
                missing_fields: vec!["invoice_number".to_string()],
            })
            .await
            .expect("retry after transient 503 should succeed");

        assert_eq!(raw, r#"{"recipient":"Retry Success"}"#);
    }

    #[tokio::test]
    async fn maps_upstream_http_errors_to_502() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1beta/interactions"))
            .respond_with(ResponseTemplate::new(429).set_body_string("rate limited"))
            .mount(&server)
            .await;

        let client = GeminiClient::with_retry_delays(
            "test-api-key".to_string(),
            "gemini-3.5-flash-lite".to_string(),
            server.uri(),
            Duration::from_secs(5),
            vec![Duration::from_millis(10)],
        )
        .unwrap();

        let err = client
            .extract(LlmExtractionInput {
                raw_text: "Invoice text".to_string(),
                target: ExtractionTarget::Profile(ExtractionProfile::Invoice),
                partial_local_data: json!({}),
                missing_fields: vec!["invoice_number".to_string()],
            })
            .await
            .unwrap_err();

        assert_eq!(err.code, ErrorCode::UpstreamAiError);
    }

    #[tokio::test]
    async fn maps_upstream_timeout_to_504() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1beta/interactions"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_delay(Duration::from_secs(3))
                    .set_body_json(json!({})),
            )
            .mount(&server)
            .await;

        let client = GeminiClient::new(
            "test-api-key".to_string(),
            "gemini-3.5-flash-lite".to_string(),
            server.uri(),
            1,
        )
        .unwrap();

        let err = client
            .extract(LlmExtractionInput {
                raw_text: "Invoice text".to_string(),
                target: ExtractionTarget::Profile(ExtractionProfile::Invoice),
                partial_local_data: json!({}),
                missing_fields: vec!["invoice_number".to_string()],
            })
            .await
            .unwrap_err();

        assert_eq!(err.code, ErrorCode::UpstreamAiTimeout);
    }
}
