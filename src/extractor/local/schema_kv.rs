use serde_json::{Map, Value, json};

use crate::{
    domain::request::LocalExtractionDraft,
    extractor::local::normalizer::{normalize_date, parse_numeric_token},
    validation::OutputValidator,
};

/// Generic local key-value extraction for `CustomSchema` targets.
pub fn extract_custom_schema_draft(raw_text: &str, schema: &Value) -> LocalExtractionDraft {
    let text = raw_text.replace('\u{00A0}', " ");
    let Some(schema_obj) = schema.as_object() else {
        return LocalExtractionDraft {
            partial_data: json!({}),
            missing_required_fields: vec!["$root".to_string()],
            is_complete_and_plausible: false,
        };
    };

    let properties = schema_obj
        .get("properties")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let required_fields: Vec<String> = schema_obj
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    let mut extracted = Map::new();
    let mut matched_count = 0usize;

    for (prop_name, prop_schema) in &properties {
        let Some(prop_type) = primary_schema_type(prop_schema) else {
            continue;
        };
        if matches!(prop_type, "object" | "array") {
            continue;
        }

        let labels = candidate_labels(prop_name);
        if let Some(raw_value) = find_kv_value(&text, &labels)
            && let Some(typed_value) = coerce_value(prop_name, prop_type, &raw_value)
        {
            extracted.insert(prop_name.clone(), typed_value);
            matched_count += 1;
        }
    }

    let missing_required_fields: Vec<String> = required_fields
        .iter()
        .filter(|req| !extracted.contains_key(*req))
        .cloned()
        .collect();

    let partial_data = Value::Object(extracted);

    let has_minimum_coverage = if required_fields.is_empty() {
        matched_count > 0
    } else {
        missing_required_fields.is_empty()
    };

    let is_complete_and_plausible = has_minimum_coverage
        && OutputValidator::validate_custom_schema_value(schema, partial_data.clone()).is_ok();

    LocalExtractionDraft {
        partial_data,
        missing_required_fields,
        is_complete_and_plausible,
    }
}

fn primary_schema_type(prop_schema: &Value) -> Option<&str> {
    match prop_schema.get("type") {
        Some(Value::String(s)) => Some(s.as_str()),
        Some(Value::Array(arr)) => arr.iter().filter_map(Value::as_str).find(|t| *t != "null"),
        _ => None,
    }
}

fn candidate_labels(prop_name: &str) -> Vec<String> {
    let mut labels = Vec::new();
    let lower = prop_name.to_lowercase();
    let spaced = lower.replace(['_', '-'], " ");
    labels.push(spaced.clone());
    if lower != spaced {
        labels.push(lower.clone());
    }

    let synonyms: &[&str] = match lower.as_str() {
        "recipient" => &[
            "empfänger",
            "empfaenger",
            "teilnehmer",
            "teilnehmerin",
            "name",
        ],
        "course_name" => &["course", "kurs", "kursname", "lehrgang", "seminar"],
        "grade" => &["note", "bewertung", "ergebnis"],
        "date" => &["datum", "ausstellungsdatum", "issue date"],
        "email" => &["e-mail", "mail"],
        "phone" => &["telefon", "tel", "rufnummer"],
        "title" => &["titel"],
        "vendor" => &["aussteller", "lieferant", "provider"],
        "total_amount" => &["gesamtbetrag", "betrag", "total"],
        _ => &[],
    };

    for syn in synonyms {
        labels.push((*syn).to_string());
    }
    labels
}

fn find_kv_value(text: &str, labels: &[String]) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((key, val)) = split_kv_line(trimmed) {
            let normalized_key = key.trim().to_lowercase();
            if labels.contains(&normalized_key) {
                let value = val.trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn split_kv_line(line: &str) -> Option<(&str, &str)> {
    line.split_once(':').or_else(|| line.split_once(" - "))
}

fn coerce_value(prop_name: &str, prop_type: &str, raw: &str) -> Option<Value> {
    match prop_type {
        "string" => {
            if prop_name.to_lowercase().contains("date")
                && let Some(iso) = normalize_date(raw)
            {
                return Some(Value::String(iso));
            }
            Some(Value::String(raw.trim().to_string()))
        }
        "number" => parse_numeric_token(raw).map(|n| json!(n)),
        "integer" => {
            let n = parse_numeric_token(raw)?;
            if n.fract().abs() < 1e-9 && n >= (i64::MIN as f64) && n <= (i64::MAX as f64) {
                Some(json!(n as i64))
            } else {
                None
            }
        }
        "boolean" => match raw.trim().to_lowercase().as_str() {
            "true" | "yes" | "ja" | "1" => Some(Value::Bool(true)),
            "false" | "no" | "nein" | "0" => Some(Value::Bool(false)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_certificate_fields_for_custom_schema_locally() {
        let schema = json!({
            "type": "object",
            "properties": {
                "recipient": { "type": "string" },
                "course_name": { "type": "string" },
                "grade": { "type": "number" }
            },
            "required": ["recipient", "course_name"]
        });
        let text = "\
Zertifikat / Certificate
Recipient: Max Mustermann
Course Name: AI-Driven Software Engineering
Grade: 1,3
";
        let draft = extract_custom_schema_draft(text, &schema);
        assert!(draft.is_complete_and_plausible, "draft: {draft:?}");
        assert_eq!(draft.partial_data["recipient"], "Max Mustermann");
        assert_eq!(
            draft.partial_data["course_name"],
            "AI-Driven Software Engineering"
        );
        assert_eq!(draft.partial_data["grade"], 1.3);
    }

    #[test]
    fn falls_back_when_required_field_is_missing() {
        let schema = json!({
            "type": "object",
            "properties": {
                "recipient": { "type": "string" },
                "summary": { "type": "string" }
            },
            "required": ["recipient", "summary"]
        });
        let text = "Recipient: Max Mustermann\nFree text without explicit summary key.";
        let draft = extract_custom_schema_draft(text, &schema);
        assert!(!draft.is_complete_and_plausible);
        assert_eq!(draft.missing_required_fields, vec!["summary"]);
        assert_eq!(draft.partial_data["recipient"], "Max Mustermann");
    }

    #[test]
    fn empty_required_with_zero_matched_properties_does_not_short_circuit() {
        let schema = json!({
            "type": "object",
            "properties": {
                "topic": { "type": "string" },
                "author": { "type": "string" }
            }
        });
        let text = "This document only contains unstructured prose without key value pairs.";
        let draft = extract_custom_schema_draft(text, &schema);
        assert!(!draft.is_complete_and_plausible);
    }

    #[test]
    fn handles_multibyte_uppercase_unicode_without_panicking() {
        let schema = json!({
            "type": "object",
            "properties": {
                "recipient": { "type": "string" }
            },
            "required": ["recipient"]
        });
        // Leading 'ẞ' (3 bytes -> "ß" 2 bytes) and 'İ' (2 bytes -> "i\u{307}" 3 bytes)
        let text = "ẞ: test\nİ: test\nEmpfänger: Max Mustermann\n";
        let draft = extract_custom_schema_draft(text, &schema);
        assert!(draft.is_complete_and_plausible);
        assert_eq!(draft.partial_data["recipient"], "Max Mustermann");
    }
}
