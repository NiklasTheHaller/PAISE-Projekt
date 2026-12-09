use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::{
    domain::request::LocalExtractionDraft,
    extractor::local::normalizer::{normalize_amount, normalize_currency, normalize_date},
};

static INVOICE_NUMBER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)(?:rechnungs?(?:-?\s*nr\.?|nummer)|beleg(?:-?\s*nr\.?|nummer)|invoice\s*(?:no\.?|nr\.?|number|#))\s*:?\s*([A-Z0-9][A-Z0-9/_-]{2,31})",
    )
    .expect("valid regex")
});

static SPECIFIC_INVOICE_DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)(?:rechnungsdatum|belegdatum|invoice\s*date|issue\s*date)\s*:?\s*([^\r\n]{6,40})",
    )
    .expect("valid regex")
});

static GENERIC_DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)\b(?:datum|date)\s*:?\s*([^\r\n]{6,40})").expect("valid regex")
});

static VENDOR_LABELED_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^(?:aussteller|lieferant|rechnungssteller|vendor|supplier|from)\s*:\s*(.+)$")
        .expect("valid regex")
});

static TOTAL_PRIMARY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)^.*(?:gesamtbetrag|rechnungsbetrag|endbetrag|bruttobetrag|zahlbetrag|zu\s+zahlen|total\s+amount|grand\s+total|total\s+due|amount\s+due).*$",
    )
    .expect("valid regex")
});

static TOTAL_FALLBACK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^\s*(?:gesamt|summe|total)\s*:?\s*(.+)$").expect("valid regex")
});

static TAX_LINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^.*(?:mwst\.?|mehrwertsteuer|ust\.?|umsatzsteuer|\bvat\b|\btax\b).*$")
        .expect("valid regex")
});

static TAX_EXCLUDED_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:ust-?id|steuernummer|tax\s*id|vat\s*id|vat\s*no|kleinunternehmer)")
        .expect("valid regex")
});

static COMPANY_SUFFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:gmbh|ag|ug|kg|ohg|gbr|mbh|e\.k\.|inc\.?|llc|ltd\.?|corp\.?|services|solutions|systems|consulting)\b",
    )
    .expect("valid regex")
});

/// Extracts structured invoice fields from raw PDF text (Iteration 4a: headers + amounts).
pub fn extract_invoice_draft(raw_text: &str) -> LocalExtractionDraft {
    let text = raw_text.replace('\u{00A0}', " ");

    let invoice_number = extract_invoice_number(&text);
    let date = extract_invoice_date(&text);
    let vendor = extract_vendor(&text);
    let (total_amount, total_line_currency) = extract_total_and_currency(&text);
    let tax_amount = extract_tax_amount(&text);
    let currency = total_line_currency.or_else(|| normalize_currency(&text));

    let mut data = Map::new();
    let mut missing = Vec::new();

    match &invoice_number {
        Some(v) => {
            data.insert("invoice_number".to_string(), json!(v));
        }
        None => missing.push("invoice_number".to_string()),
    }
    match &date {
        Some(v) => {
            data.insert("date".to_string(), json!(v));
        }
        None => missing.push("date".to_string()),
    }
    match &vendor {
        Some(v) => {
            data.insert("vendor".to_string(), json!(v));
        }
        None => missing.push("vendor".to_string()),
    }
    match &currency {
        Some(v) => {
            data.insert("currency".to_string(), json!(v));
        }
        None => missing.push("currency".to_string()),
    }
    match total_amount {
        Some(v) => {
            data.insert("total_amount".to_string(), json!(v));
        }
        None => missing.push("total_amount".to_string()),
    }

    data.insert(
        "tax_amount".to_string(),
        tax_amount.map_or(Value::Null, |v| json!(v)),
    );
    data.insert("line_items".to_string(), json!([]));

    let plausible_tax = match (tax_amount, total_amount) {
        (Some(tax), Some(total)) => tax >= 0.0 && tax <= total,
        _ => true,
    };

    let is_complete_and_plausible = missing.is_empty() && plausible_tax;

    LocalExtractionDraft {
        partial_data: Value::Object(data),
        missing_required_fields: missing,
        is_complete_and_plausible,
    }
}

fn extract_invoice_number(text: &str) -> Option<String> {
    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.contains("kundennummer")
            || lower.contains("customer id")
            || lower.contains("steuernummer")
            || lower.contains("ust-id")
            || lower.contains("bestellnummer")
        {
            continue;
        }
        if let Some(caps) = INVOICE_NUMBER_RE.captures(line) {
            let candidate = caps[1].trim_end_matches(['.', ',', ';']).trim();
            if candidate.len() >= 3 && candidate.chars().any(|c| c.is_ascii_digit()) {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

fn extract_invoice_date(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(caps) = SPECIFIC_INVOICE_DATE_RE.captures(line)
            && let Some(date) = normalize_date(&caps[1])
        {
            return Some(date);
        }
    }

    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.contains("fälligkeitsdatum")
            || lower.contains("faelligkeitsdatum")
            || lower.contains("due date")
            || lower.contains("lieferdatum")
            || lower.contains("leistungsdatum")
        {
            continue;
        }
        if let Some(caps) = GENERIC_DATE_RE.captures(line)
            && let Some(date) = normalize_date(&caps[1])
        {
            return Some(date);
        }
    }
    None
}

fn extract_vendor(text: &str) -> Option<String> {
    if let Some(caps) = VENDOR_LABELED_RE.captures(text) {
        let candidate = caps[1].trim();
        if !candidate.is_empty() {
            return Some(candidate.to_string());
        }
    }

    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(8)
    {
        let lower = line.to_lowercase();
        if lower == "rechnung"
            || lower == "invoice"
            || lower.starts_with("an:")
            || lower.starts_with("bill to")
            || lower.contains("rechnungsnummer")
            || lower.contains("invoice number")
        {
            continue;
        }
        if COMPANY_SUFFIX_RE.is_match(line) {
            return Some(line.to_string());
        }
    }
    None
}

fn extract_total_and_currency(text: &str) -> (Option<f64>, Option<String>) {
    let mut best: Option<(f64, Option<String>)> = None;

    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.contains("zwischensumme")
            || lower.contains("subtotal")
            || lower.contains("nettobetrag")
            || lower.contains("net amount")
        {
            continue;
        }
        if TOTAL_PRIMARY_RE.is_match(line)
            && let Some(amount) = extract_trailing_amount(line)
        {
            best = Some((amount, normalize_currency(line)));
        }
    }

    if let Some((amount, curr)) = best {
        return (Some(amount), curr);
    }

    for line in text.lines() {
        if let Some(caps) = TOTAL_FALLBACK_RE.captures(line)
            && let Some(amount) = extract_trailing_amount(&caps[1])
        {
            return (Some(amount), normalize_currency(line));
        }
    }

    (None, None)
}

fn extract_tax_amount(text: &str) -> Option<f64> {
    for line in text.lines() {
        if TAX_EXCLUDED_RE.is_match(line) || !TAX_LINE_RE.is_match(line) {
            continue;
        }
        let search_slice = match line.rfind('%') {
            Some(idx) => &line[idx + 1..],
            None => line,
        };
        if let Some(amount) = extract_trailing_amount(search_slice) {
            return Some(amount);
        }
    }
    None
}

fn extract_trailing_amount(line: &str) -> Option<f64> {
    let mut last_amount = None;
    for token in line.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']'));
        if trimmed.ends_with('%') || !trimmed.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Some(val) = normalize_amount(trimmed) {
            last_amount = Some(val);
        }
    }
    last_amount
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_german_invoice_headers_and_ignores_customer_id() {
        let text = "\
Acme Cloud Services GmbH
Rechnung
Kundennummer: KD-99881
Rechnungsnummer: RE-2026-9812
Rechnungsdatum: 14.10.2026
Fälligkeitsdatum: 28.10.2026
Zwischensumme: 1.000,00 EUR
MwSt. 19%: 190,00 EUR
Gesamtbetrag: 1.190,00 EUR
";
        let draft = extract_invoice_draft(text);
        assert!(draft.is_complete_and_plausible, "draft: {draft:?}");
        assert_eq!(draft.partial_data["invoice_number"], "RE-2026-9812");
        assert_eq!(draft.partial_data["date"], "2026-10-14");
        assert_eq!(draft.partial_data["vendor"], "Acme Cloud Services GmbH");
        assert_eq!(draft.partial_data["currency"], "EUR");
        assert_eq!(draft.partial_data["total_amount"], 1190.0);
        assert_eq!(draft.partial_data["tax_amount"], 190.0);
    }

    #[test]
    fn extracts_english_invoice_without_tax() {
        let text = "\
Vendor: Northwind Logistics LLC
Invoice No.: INV-4402
Invoice Date: October 14, 2026
Subtotal: $500.00
Total Amount: $500.00
";
        let draft = extract_invoice_draft(text);
        assert!(draft.is_complete_and_plausible);
        assert_eq!(draft.partial_data["invoice_number"], "INV-4402");
        assert_eq!(draft.partial_data["date"], "2026-10-14");
        assert_eq!(draft.partial_data["vendor"], "Northwind Logistics LLC");
        assert_eq!(draft.partial_data["currency"], "USD");
        assert_eq!(draft.partial_data["total_amount"], 500.0);
        assert!(draft.partial_data["tax_amount"].is_null());
    }

    #[test]
    fn triggers_incomplete_when_only_customer_number_is_present() {
        let text = "\
Acme Cloud Services GmbH
Kundennummer: KD-1002
Datum: 14.10.2026
Gesamtbetrag: 500,00 EUR
";
        let draft = extract_invoice_draft(text);
        assert!(!draft.is_complete_and_plausible);
        assert_eq!(draft.missing_required_fields, vec!["invoice_number"]);
    }
}
