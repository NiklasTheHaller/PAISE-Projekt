use serde::{Deserialize, Serialize};
use serde_json::json;

/// Structured invoice model for `profile=invoice`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invoice {
    pub invoice_number: String,
    pub date: String,
    pub vendor: String,
    pub currency: String,
    pub total_amount: f64,
    pub tax_amount: Option<f64>,
    pub line_items: Vec<LineItem>,
}

/// Single line item on an invoice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineItem {
    pub description: String,
    pub quantity: f64,
    pub unit_price: f64,
    pub total: f64,
}

/// Canonical JSON Schema describing `Invoice` (used for Stage 2 structured output).
pub fn invoice_json_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {
            "invoice_number": { "type": "string" },
            "date": {
                "type": "string",
                "description": "Invoice date in ISO-8601 format YYYY-MM-DD"
            },
            "vendor": { "type": "string" },
            "currency": {
                "type": "string",
                "description": "3-letter uppercase ISO-4217 currency code, e.g. EUR, USD, CHF"
            },
            "total_amount": { "type": "number", "minimum": 0 },
            "tax_amount": { "type": ["number", "null"], "minimum": 0 },
            "line_items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "description": { "type": "string" },
                        "quantity": { "type": "number", "exclusiveMinimum": 0 },
                        "unit_price": { "type": "number" },
                        "total": { "type": "number" }
                    },
                    "required": ["description", "quantity", "unit_price", "total"],
                    "additionalProperties": false
                }
            }
        },
        "required": [
            "invoice_number",
            "date",
            "vendor",
            "currency",
            "total_amount",
            "tax_amount",
            "line_items"
        ],
        "additionalProperties": false
    })
}
