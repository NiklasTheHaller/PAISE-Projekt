use chrono::NaiveDate;
use serde_json::Value;

use crate::{
    domain::{
        invoice::{Invoice, LineItem},
        request::{ExtractionProfile, ExtractionTarget},
    },
    error::AppError,
};

/// Maximum accepted raw JSON schema size (64 KiB).
pub const MAX_SCHEMA_BYTES: usize = 64 * 1024;

/// Parses and compiles a client-supplied JSON Schema (Draft 7 / 2020-12) offline.
pub fn compile_custom_schema(raw: &str) -> Result<(Value, jsonschema::Validator), AppError> {
    if raw.len() > MAX_SCHEMA_BYTES {
        return Err(AppError::invalid_schema(format!(
            "schema exceeds maximum allowed size of {MAX_SCHEMA_BYTES} bytes"
        )));
    }

    let schema: Value = serde_json::from_str(raw)
        .map_err(|err| AppError::invalid_schema(format!("schema is not valid JSON: {err}")))?;

    let obj = schema.as_object().ok_or_else(|| {
        AppError::invalid_schema("schema root must be a JSON object with \"type\": \"object\"")
    })?;

    match obj.get("type").and_then(Value::as_str) {
        Some("object") => {}
        _ => {
            return Err(AppError::invalid_schema(
                "schema root must declare \"type\": \"object\"",
            ));
        }
    }

    if !jsonschema::meta::is_valid(&schema) {
        return Err(AppError::invalid_schema(
            "schema does not conform to a supported JSON Schema meta-schema",
        ));
    }

    let validator = jsonschema::validator_for(&schema)
        .map_err(|err| AppError::invalid_schema(format!("schema could not be compiled: {err}")))?;

    Ok((schema, validator))
}

/// Strips optional Markdown code fences (e.g. ```` ```json ... ``` ````) around JSON text.
pub fn strip_markdown_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    let Some(after_open) = trimmed.strip_prefix("```") else {
        return trimmed;
    };

    let body = match after_open.find('\n') {
        Some(idx) => {
            let lang_tag = after_open[..idx].trim();
            if lang_tag.is_empty()
                || lang_tag
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                &after_open[idx + 1..]
            } else {
                after_open
            }
        }
        None => return trimmed,
    };

    body.trim_end().strip_suffix("```").unwrap_or(body).trim()
}

/// Dual validator verifying both static `Invoice` invariants and dynamic JSON Schemas.
pub struct OutputValidator;

impl OutputValidator {
    /// Parses raw JSON (stripping optional markdown fences) and validates it against `target`.
    pub fn parse_and_validate(
        target: &ExtractionTarget,
        raw_json: &str,
    ) -> Result<Value, AppError> {
        let cleaned = strip_markdown_fences(raw_json);
        let value: Value = serde_json::from_str(cleaned).map_err(|err| {
            AppError::schema_validation_failed(format!("output is not valid JSON: {err}"))
        })?;
        Self::validate_value(target, value)
    }

    /// Validates an already-parsed JSON `Value` against `target`.
    pub fn validate_value(target: &ExtractionTarget, value: Value) -> Result<Value, AppError> {
        match target {
            ExtractionTarget::Profile(ExtractionProfile::Invoice) => {
                let invoice = Self::validate_invoice_value(value)?;
                serde_json::to_value(invoice).map_err(|err| {
                    AppError::internal_error(format!(
                        "failed to serialize validated invoice: {err}"
                    ))
                })
            }
            ExtractionTarget::CustomSchema(schema) => {
                Self::validate_custom_schema_value(schema, value)
            }
        }
    }

    /// Deserializes and validates an `Invoice` value.
    pub fn validate_invoice_value(value: Value) -> Result<Invoice, AppError> {
        let invoice: Invoice = serde_json::from_value(value).map_err(|err| {
            AppError::schema_validation_failed(format!("invoice schema mismatch: {err}"))
        })?;

        if invoice.invoice_number.trim().is_empty() {
            return Err(AppError::schema_validation_failed(
                "invoice_number must not be empty",
            ));
        }
        if !is_valid_iso_date_syntax(&invoice.date) {
            return Err(AppError::schema_validation_failed(
                "date must follow YYYY-MM-DD format",
            ));
        }
        if invoice.vendor.trim().is_empty() {
            return Err(AppError::schema_validation_failed(
                "vendor must not be empty",
            ));
        }
        if !is_valid_currency_code(&invoice.currency) {
            return Err(AppError::schema_validation_failed(
                "currency must be a 3-letter uppercase ISO-4217 code",
            ));
        }
        if !invoice.total_amount.is_finite() || invoice.total_amount < 0.0 {
            return Err(AppError::schema_validation_failed(
                "total_amount must be a finite number >= 0",
            ));
        }
        if let Some(tax) = invoice.tax_amount
            && (!tax.is_finite() || tax < 0.0)
        {
            return Err(AppError::schema_validation_failed(
                "tax_amount must be null or a finite number >= 0",
            ));
        }
        for (idx, item) in invoice.line_items.iter().enumerate() {
            validate_line_item(idx, item)?;
        }

        Ok(invoice)
    }

    /// Validates an instance value against a client-supplied JSON Schema.
    pub fn validate_custom_schema_value(schema: &Value, value: Value) -> Result<Value, AppError> {
        let validator = jsonschema::validator_for(schema).map_err(|err| {
            AppError::invalid_schema(format!("schema could not be compiled: {err}"))
        })?;

        let errors: Vec<String> = validator
            .iter_errors(&value)
            .take(3)
            .map(|err| err.to_string())
            .collect();

        if !errors.is_empty() {
            return Err(AppError::schema_validation_failed(format!(
                "output violates target schema: {}",
                errors.join("; ")
            )));
        }

        Ok(value)
    }
}

fn validate_line_item(index: usize, item: &LineItem) -> Result<(), AppError> {
    if item.description.trim().is_empty() {
        return Err(AppError::schema_validation_failed(format!(
            "line_items[{index}].description must not be empty"
        )));
    }
    if !item.quantity.is_finite() || item.quantity <= 0.0 {
        return Err(AppError::schema_validation_failed(format!(
            "line_items[{index}].quantity must be a finite number > 0"
        )));
    }
    if !item.unit_price.is_finite() {
        return Err(AppError::schema_validation_failed(format!(
            "line_items[{index}].unit_price must be a finite number"
        )));
    }
    if !item.total.is_finite() {
        return Err(AppError::schema_validation_failed(format!(
            "line_items[{index}].total must be a finite number"
        )));
    }
    Ok(())
}

/// Checks strict `YYYY-MM-DD` calendar date validity using `chrono::NaiveDate`.
pub fn is_valid_iso_date_syntax(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return false;
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

/// Checks 3-letter uppercase ASCII ISO-4217 currency syntax.
pub fn is_valid_currency_code(s: &str) -> bool {
    s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use serde_json::json;

    #[test]
    fn compiles_valid_custom_schema() {
        let raw = r#"{
            "type": "object",
            "properties": {
                "recipient": { "type": "string" },
                "grade": { "type": "number" }
            },
            "required": ["recipient"]
        }"#;
        let (schema, validator) = compile_custom_schema(raw).expect("schema should compile");
        assert!(validator.is_valid(&json!({"recipient": "Max", "grade": 1.3})));
        assert!(!validator.is_valid(&json!({"grade": 1.3})));
        assert_eq!(schema["type"], "object");
    }

    #[test]
    fn rejects_invalid_or_non_object_custom_schema() {
        let non_json = compile_custom_schema("{not json");
        assert_eq!(non_json.unwrap_err().code, ErrorCode::InvalidSchema);

        let non_object = compile_custom_schema(r#"{"type": "string"}"#);
        assert_eq!(non_object.unwrap_err().code, ErrorCode::InvalidSchema);

        let bad_meta =
            compile_custom_schema(r#"{"type": "object", "properties": {"x": {"minLength": -5}}}"#);
        assert_eq!(bad_meta.unwrap_err().code, ErrorCode::InvalidSchema);

        let oversized = format!(
            r#"{{"type":"object","description":"{}"}}"#,
            "a".repeat(MAX_SCHEMA_BYTES)
        );
        let too_big = compile_custom_schema(&oversized);
        assert_eq!(too_big.unwrap_err().code, ErrorCode::InvalidSchema);
    }

    #[test]
    fn strips_markdown_code_fences_from_llm_output() {
        let fenced = "```json\n{\"recipient\":\"Max\"}\n```";
        assert_eq!(strip_markdown_fences(fenced), r#"{"recipient":"Max"}"#);

        let plain = r#"  {"recipient":"Max"}  "#;
        assert_eq!(strip_markdown_fences(plain), r#"{"recipient":"Max"}"#);
    }

    #[test]
    fn validates_invoice_and_rejects_invalid_fields() {
        let valid = json!({
            "invoice_number": "RE-2026-9812",
            "date": "2026-10-14",
            "vendor": "Acme GmbH",
            "currency": "EUR",
            "total_amount": 1190.0,
            "tax_amount": 190.0,
            "line_items": [
                {
                    "description": "Hosting",
                    "quantity": 1.0,
                    "unit_price": 1000.0,
                    "total": 1000.0
                }
            ]
        });
        let target = ExtractionTarget::Profile(ExtractionProfile::Invoice);
        let parsed = OutputValidator::validate_value(&target, valid).expect("valid invoice");
        assert_eq!(parsed["currency"], "EUR");

        let bad_currency = json!({
            "invoice_number": "RE-1",
            "date": "2026-10-14",
            "vendor": "Acme GmbH",
            "currency": "euro",
            "total_amount": 100.0,
            "tax_amount": null,
            "line_items": []
        });
        let err = OutputValidator::validate_value(&target, bad_currency).unwrap_err();
        assert_eq!(err.code, ErrorCode::SchemaValidationFailed);

        let bad_calendar_date = json!({
            "invoice_number": "RE-1",
            "date": "2026-02-31",
            "vendor": "Acme GmbH",
            "currency": "EUR",
            "total_amount": 100.0,
            "tax_amount": null,
            "line_items": []
        });
        let date_err = OutputValidator::validate_value(&target, bad_calendar_date).unwrap_err();
        assert_eq!(date_err.code, ErrorCode::SchemaValidationFailed);
    }
}
