use std::{future::Future, pin::Pin, time::Duration};

use serde_json::{Value, json};

use crate::{
    error::AppError,
    extractor::llm::{LlmClient, LlmExtractionInput, build_extraction_prompts, target_json_schema},
};

const API_REVISION_HEADER: &str = "2026-05-20";

/// HTTP adapter calling Google Gemini's modern Interactions API (`POST /v1beta/interactions`).
#[derive(Clone)]
pub struct GeminiClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
    base_url: String,
}

impl std::fmt::Debug for GeminiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeminiClient")
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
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
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs.max(1)))
            .build()
            .map_err(|err| {
                AppError::internal_error(format!("failed to initialize Gemini HTTP client: {err}"))
            })?;

        Ok(Self {
            http,
            api_key,
            model,
            base_url: base_url.trim_end_matches('/').to_string(),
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

            let response = self
                .http
                .post(&endpoint)
                .header("x-goog-api-key", &self.api_key)
                .header("Content-Type", "application/json")
                .header("Api-Revision", API_REVISION_HEADER)
                .json(&payload)
                .send()
                .await
                .map_err(map_reqwest_error)?;

            let status = response.status();
            if !status.is_success() {
                tracing::warn!(
                    upstream_status = status.as_u16(),
                    "Gemini API returned error status"
                );
                return Err(AppError::upstream_ai_error(format!(
                    "Gemini API returned HTTP {}",
                    status.as_u16()
                )));
            }

            let body: Value = response.json().await.map_err(|err| {
                AppError::upstream_ai_error(format!("invalid JSON from Gemini API: {err}"))
            })?;

            extract_text_from_interaction(&body).ok_or_else(|| {
                AppError::upstream_ai_error("Gemini API response contained no model output text")
            })
        })
    }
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
    async fn maps_upstream_http_errors_to_502() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/v1beta/interactions"))
            .respond_with(ResponseTemplate::new(429).set_body_string("rate limited"))
            .mount(&server)
            .await;

        let client = GeminiClient::new(
            "test-api-key".to_string(),
            "gemini-3.5-flash-lite".to_string(),
            server.uri(),
            5,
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
