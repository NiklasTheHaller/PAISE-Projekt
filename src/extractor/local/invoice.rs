use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use crate::{
    domain::{invoice::LineItem, request::LocalExtractionDraft},
    extractor::local::normalizer::{
        normalize_amount, normalize_currency, normalize_date, parse_numeric_token,
    },
    validation::{is_valid_currency_code, is_valid_iso_date_syntax},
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
        r"(?im)^.*(?:gesamtbetrag|gesamtsumme|rechnungsbetrag|endbetrag|bruttobetrag|zahlbetrag|zu\s+zahlen|total\s+amount|grand\s+total|total\s+due|amount\s+due).*$",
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
    Regex::new(
        r"(?i)(?:ust-?id|steuernummer|tax\s*id|vat\s*id|vat\s*no|kleinunternehmer|inkl\.?\s*(?:mwst|ust|vat|tax)|incl\.?\s*(?:vat|tax)|exkl\.?\s*(?:mwst|ust|vat|tax)|excl\.?\s*(?:vat|tax))",
    )
    .expect("valid regex")
});

static COMPANY_SUFFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:gmbh|ag|ug|kg|ohg|gbr|mbh|e\.k\.|inc\.?|llc|ltd\.?|corp\.?|services|solutions|systems|consulting)\b",
    )
    .expect("valid regex")
});

/// Extracts structured invoice fields, line items, and checks completeness/plausibility.
pub fn extract_invoice_draft(raw_text: &str) -> LocalExtractionDraft {
    let text = raw_text.replace('\u{00A0}', " ");

    let invoice_number = extract_invoice_number(&text);
    let date = extract_invoice_date(&text);
    let vendor = extract_vendor(&text);
    let (mut total_amount, mut total_line_currency) = extract_total_and_currency(&text);
    let mut tax_amount = extract_tax_amount(&text);
    if total_amount.is_none() || tax_amount.is_none() {
        let stacked = extract_stacked_summary(&text);
        if total_amount.is_none() {
            total_amount = stacked.total_amount;
        }
        if total_line_currency.is_none() {
            total_line_currency = stacked.currency;
        }
        if tax_amount.is_none() {
            tax_amount = stacked.tax_amount;
        }
    }
    let currency = total_line_currency.or_else(|| normalize_currency(&text));
    let (line_items, table_detected) = extract_line_items(&text);

    let mut data = Map::new();
    let mut missing = Vec::new();

    insert_required_string(
        &mut data,
        &mut missing,
        "invoice_number",
        invoice_number.as_deref(),
    );
    insert_required_string(&mut data, &mut missing, "date", date.as_deref());
    insert_required_string(&mut data, &mut missing, "vendor", vendor.as_deref());
    insert_required_string(&mut data, &mut missing, "currency", currency.as_deref());

    match total_amount {
        Some(v) => {
            data.insert("total_amount".to_string(), json!(v));
        }
        None => missing.push("total_amount".to_string()),
    }

    if (table_detected || has_subtotal_cue(&text)) && line_items.is_empty() {
        missing.push("line_items".to_string());
    }

    data.insert(
        "tax_amount".to_string(),
        tax_amount.map_or(Value::Null, |v| json!(v)),
    );
    data.insert("line_items".to_string(), json!(line_items));

    let is_complete_and_plausible = check_invoice_completeness_and_plausibility(
        &missing,
        date.as_deref(),
        currency.as_deref(),
        total_amount,
        tax_amount,
        &line_items,
    );

    LocalExtractionDraft {
        partial_data: Value::Object(data),
        missing_required_fields: missing,
        is_complete_and_plausible,
    }
}

fn insert_required_string(
    data: &mut Map<String, Value>,
    missing: &mut Vec<String>,
    key: &str,
    value: Option<&str>,
) {
    match value {
        Some(v) => {
            data.insert(key.to_string(), json!(v));
        }
        None => missing.push(key.to_string()),
    }
}

fn check_invoice_completeness_and_plausibility(
    missing: &[String],
    date: Option<&str>,
    currency: Option<&str>,
    total_amount: Option<f64>,
    tax_amount: Option<f64>,
    line_items: &[LineItem],
) -> bool {
    if !missing.is_empty() {
        return false;
    }

    let Some(date_str) = date else {
        return false;
    };
    if !is_valid_iso_date_syntax(date_str) {
        return false;
    }

    let Some(curr_str) = currency else {
        return false;
    };
    if !is_valid_currency_code(curr_str) {
        return false;
    }

    let Some(total) = total_amount else {
        return false;
    };
    if !total.is_finite() || total < 0.0 {
        return false;
    }

    if let Some(tax) = tax_amount
        && (!tax.is_finite() || tax < 0.0 || tax > total)
    {
        return false;
    }

    if !line_items.is_empty() {
        let items_sum: f64 = line_items.iter().map(|i| i.total).sum();
        let matches_gross = (items_sum - total).abs() <= 0.02;
        let matches_net_plus_tax =
            tax_amount.is_some_and(|tax| (items_sum + tax - total).abs() <= 0.02);
        if !matches_gross && !matches_net_plus_tax {
            return false;
        }
    }

    true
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
            || lower.starts_with("kunde:")
            || lower.starts_with("customer:")
            || lower.starts_with("client:")
            || lower.starts_with("empfänger:")
            || lower.starts_with("empfaenger:")
            || lower.starts_with("rechnungsempfänger:")
            || lower.starts_with("recipient:")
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
            || lower.contains("sub total")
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableColumnOrder {
    QtyBeforePrice,
    PriceBeforeQty,
}

#[derive(Debug, Default)]
struct StackedSummary {
    total_amount: Option<f64>,
    tax_amount: Option<f64>,
    currency: Option<String>,
}

fn extract_stacked_summary(text: &str) -> StackedSummary {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut summary = StackedSummary::default();

    let mut idx = 0usize;
    while idx < lines.len() {
        if parse_standalone_amount_line(lines[idx]).is_some() {
            let start = idx;
            while idx < lines.len() && parse_standalone_amount_line(lines[idx]).is_some() {
                idx += 1;
            }
            let count = idx - start;
            if count >= 2 && start >= count {
                let labels = &lines[start - count..start];
                let cue_matches = labels
                    .iter()
                    .filter(|l| is_summary_cue_line(&l.to_lowercase()))
                    .count();
                if cue_matches >= 2 {
                    let mut candidate = StackedSummary::default();
                    for i in 0..count {
                        let label = labels[i];
                        let lower = label.to_lowercase();
                        let Some((amount, curr)) = parse_standalone_amount_line(lines[start + i])
                        else {
                            continue;
                        };
                        if is_stacked_total_label(label, &lower) {
                            candidate.total_amount = Some(amount);
                            if curr.is_some() {
                                candidate.currency = curr;
                            }
                        } else if TAX_LINE_RE.is_match(label) && !TAX_EXCLUDED_RE.is_match(label) {
                            candidate.tax_amount = Some(amount);
                        }
                    }
                    if candidate.total_amount.is_some() || candidate.tax_amount.is_some() {
                        summary = candidate;
                    }
                }
            }
        } else {
            idx += 1;
        }
    }

    summary
}

fn parse_standalone_amount_line(line: &str) -> Option<(f64, Option<String>)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('%') {
        return None;
    }

    let mut stripped = trimmed.to_lowercase();
    for marker in [
        "eur", "euro", "usd", "chf", "gbp", "sfr.", "fr.", "€", "$", "£",
    ] {
        stripped = stripped.replace(marker, "");
    }

    let residual: String = stripped
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '+' | '-' | '.' | ','))
        .collect();
    if residual.is_empty() || !residual.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let amount = normalize_amount(trimmed)?;
    Some((amount, normalize_currency(trimmed)))
}

fn is_summary_cue_line(lower: &str) -> bool {
    lower.contains("gesamt")
        || lower.contains("summe")
        || lower.contains("total")
        || lower.contains("mwst")
        || lower.contains("ust")
        || lower.contains("vat")
        || lower.contains("tax")
        || lower.contains("versand")
        || lower.contains("shipping")
        || lower.contains("netto")
        || lower.contains("subtotal")
        || lower.contains("sub total")
        || lower.contains("zwischensumme")
}

fn is_stacked_total_label(label: &str, lower: &str) -> bool {
    if lower.contains("zwischensumme")
        || lower.contains("subtotal")
        || lower.contains("sub total")
        || lower.contains("netto")
        || lower.contains("net amount")
        || lower.contains("exkl")
        || lower.contains("excl")
        || lower.contains("gesamt der artikel")
        || lower.contains("versand")
        || lower.contains("service")
    {
        return false;
    }
    TOTAL_PRIMARY_RE.is_match(label) || TOTAL_FALLBACK_RE.is_match(label)
}

fn extract_line_items(text: &str) -> (Vec<LineItem>, bool) {
    let mut in_table = false;
    let mut table_detected = false;
    let mut column_order = TableColumnOrder::QtyBeforePrice;
    let mut items = Vec::new();
    let mut pending_row: Option<(String, usize)> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_lowercase();

        if !in_table {
            if is_table_header_line(&lower) {
                in_table = true;
                table_detected = true;
                column_order = detect_table_column_order(&lower);
            }
            continue;
        }

        if is_table_end_line(&lower) {
            break;
        }

        if line.chars().all(|c| matches!(c, '-' | '=' | '_' | '|')) {
            continue;
        }

        if let Some(item) = parse_line_item_row(line, column_order) {
            items.push(item);
            pending_row = None;
            continue;
        }

        if let Some((prev, count)) = pending_row.take() {
            let combined = format!("{prev} {line}");
            if let Some(item) = parse_line_item_row(&combined, column_order) {
                items.push(item);
            } else if count < 3 {
                pending_row = Some((combined, count + 1));
            } else {
                pending_row = Some((line.to_string(), 1));
            }
        } else {
            pending_row = Some((line.to_string(), 1));
        }
    }

    (items, table_detected)
}

fn detect_table_column_order(lower: &str) -> TableColumnOrder {
    let price_pos = [
        "stückpreis",
        "stueckpreis",
        "einzelpreis",
        "unit price",
        "rate/price",
        "rate",
    ]
    .iter()
    .filter_map(|kw| lower.find(kw))
    .min();

    let qty_pos = ["menge", "anzahl", "hrs/qty", "qty", "hrs"]
        .iter()
        .filter_map(|kw| lower.find(kw))
        .min();

    match (price_pos, qty_pos) {
        (Some(p), Some(q)) if p < q => TableColumnOrder::PriceBeforeQty,
        _ => TableColumnOrder::QtyBeforePrice,
    }
}

fn has_subtotal_cue(text: &str) -> bool {
    text.lines().any(|line| {
        let lower = line.to_lowercase();
        let has_cue = lower.contains("sub total")
            || lower.contains("subtotal")
            || lower.contains("zwischensumme")
            || lower.contains("nettobetrag")
            || lower.contains("net amount");
        has_cue && line.chars().any(|c| c.is_ascii_digit())
    })
}

fn is_table_header_line(lower: &str) -> bool {
    let has_desc = lower.contains("beschreibung")
        || lower.contains("bezeichnung")
        || lower.contains("leistung")
        || lower.contains("artikel")
        || lower.contains("position")
        || lower.contains("description")
        || lower.contains("service")
        || lower.contains("product")
        || lower.contains("produkt")
        || lower.contains("item");
    let has_price_or_qty = lower.contains("menge")
        || lower.contains("anzahl")
        || lower.contains("qty")
        || lower.contains("hrs")
        || lower.contains("stückpreis")
        || lower.contains("stueckpreis")
        || lower.contains("einzelpreis")
        || lower.contains("unit price")
        || lower.contains("rate")
        || lower.contains("gesamt")
        || lower.contains("sub total")
        || lower.contains("total")
        || lower.contains("preis")
        || lower.contains("price");
    has_desc && has_price_or_qty
}

fn is_table_end_line(lower: &str) -> bool {
    lower.contains("zwischensumme")
        || lower.contains("subtotal")
        || lower.contains("sub total")
        || lower.contains("nettobetrag")
        || lower.contains("net amount")
        || lower.contains("mwst")
        || lower.contains("mehrwertsteuer")
        || lower.contains("ust.")
        || lower.contains("umsatzsteuer")
        || lower.contains("gesamt der artikel")
        || lower.contains("gesamtsumme")
        || lower.contains("gesamtpreis")
        || lower.contains("gesamtbetrag")
        || lower.contains("rechnungsbetrag")
        || lower.contains("endbetrag")
        || lower.contains("bruttobetrag")
        || lower.contains("zahlbetrag")
        || lower.contains("total amount")
        || lower.contains("grand total")
        || lower.contains("amount due")
        || lower.contains("enthaltene mwst")
        || lower.contains("zahlungsmethode")
        || lower.starts_with("total:")
        || lower.starts_with("total ")
        || lower.starts_with("vat ")
        || lower.starts_with("tax ")
        || lower.contains("bankverbindung")
        || lower.contains("iban")
}

fn parse_line_item_row(line: &str, column_order: TableColumnOrder) -> Option<LineItem> {
    let normalized = line.replace('|', " ");
    let raw_tokens: Vec<&str> = normalized.split_whitespace().collect();
    if raw_tokens.len() < 4 {
        return None;
    }

    parse_trailing_qty_row(&raw_tokens, column_order).or_else(|| parse_leading_qty_row(&raw_tokens))
}

fn parse_trailing_qty_row(raw_tokens: &[&str], column_order: TableColumnOrder) -> Option<LineItem> {
    // Walk from the right to collect the trailing 3 numeric fields.
    let mut third_idx = None;
    let mut second_idx = None;
    let mut first_idx = None;

    for (idx, tok) in raw_tokens.iter().enumerate().rev() {
        if is_ignorable_table_token(tok) {
            continue;
        }
        let cleaned = tok.trim_end_matches(['x', 'X']);
        if parse_numeric_token(cleaned).is_some() {
            if third_idx.is_none() {
                third_idx = Some(idx);
            } else if second_idx.is_none() {
                second_idx = Some(idx);
            } else {
                first_idx = Some(idx);
                break;
            }
        } else if third_idx.is_some() {
            // Once we started hitting numbers on the right and encounter descriptive text, stop.
            break;
        }
    }

    let (first_i, second_i, total_i) = (first_idx?, second_idx?, third_idx?);
    let (quantity, unit_price) = match column_order {
        TableColumnOrder::QtyBeforePrice => (
            parse_numeric_token(raw_tokens[first_i].trim_end_matches(['x', 'X']))?,
            normalize_amount(raw_tokens[second_i])?,
        ),
        TableColumnOrder::PriceBeforeQty => (
            parse_numeric_token(raw_tokens[second_i].trim_end_matches(['x', 'X']))?,
            normalize_amount(raw_tokens[first_i])?,
        ),
    };
    let total = normalize_amount(raw_tokens[total_i])?;

    if quantity <= 0.0 || (quantity * unit_price - total).abs() > 0.05 {
        return None;
    }

    // Description sits before `first_i` (skipping an optional leading position index like `1` or `1.`).
    let mut desc_tokens = &raw_tokens[..first_i];
    if let Some(first) = desc_tokens.first()
        && is_leading_position_index(first)
        && desc_tokens.len() > 1
    {
        desc_tokens = &desc_tokens[1..];
    }

    let description = desc_tokens.join(" ").trim().to_string();
    if description.is_empty() {
        return None;
    }

    Some(LineItem {
        description,
        quantity,
        unit_price,
        total,
    })
}

fn parse_leading_qty_row(raw_tokens: &[&str]) -> Option<LineItem> {
    let qty_raw = raw_tokens.first()?.trim_end_matches(['x', 'X']);
    let quantity = parse_numeric_token(qty_raw)?;
    if quantity <= 0.0 {
        return None;
    }

    let mut total_idx = None;
    let mut unit_idx = None;
    for (idx, tok) in raw_tokens.iter().enumerate().skip(1).rev() {
        if is_ignorable_table_token(tok) {
            continue;
        }
        if parse_numeric_token(tok).is_some() {
            if total_idx.is_none() {
                total_idx = Some(idx);
            } else {
                unit_idx = Some(idx);
                break;
            }
        } else if total_idx.is_some() {
            break;
        }
    }

    let (unit_i, total_i) = (unit_idx?, total_idx?);
    if unit_i <= 1 {
        return None;
    }

    let unit_price = normalize_amount(raw_tokens[unit_i])?;
    let total = normalize_amount(raw_tokens[total_i])?;
    if (quantity * unit_price - total).abs() > 0.05 {
        return None;
    }

    let description = raw_tokens[1..unit_i].join(" ").trim().to_string();
    if description.is_empty() {
        return None;
    }

    Some(LineItem {
        description,
        quantity,
        unit_price,
        total,
    })
}

fn is_ignorable_table_token(tok: &str) -> bool {
    if tok.ends_with('%') {
        return true;
    }
    let lower = tok.to_lowercase();
    matches!(
        lower.as_str(),
        "€" | "$"
            | "£"
            | "eur"
            | "usd"
            | "chf"
            | "gbp"
            | "stk"
            | "stk."
            | "stück"
            | "pcs"
            | "pc"
            | "std"
            | "std."
            | "hrs"
            | "h"
            | "x"
            | "monat"
            | "monate"
            | "month"
            | "months"
    )
}

fn is_leading_position_index(tok: &str) -> bool {
    let stripped = tok.trim_end_matches(['.', ')']);
    !stripped.is_empty() && stripped.len() <= 3 && stripped.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_german_invoice_with_line_items_net_plus_tax() {
        let text = "\
Acme Cloud Services GmbH
Rechnung
Kundennummer: KD-99881
Rechnungsnummer: RE-2026-9812
Rechnungsdatum: 14.10.2026
Fälligkeitsdatum: 28.10.2026
Pos Beschreibung Menge Einzelpreis Gesamt
1 Server Hosting Q4 1 Stk 1.000,00 EUR 1.000,00 EUR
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
        let items = draft.partial_data["line_items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["description"], "Server Hosting Q4");
        assert_eq!(items[0]["quantity"], 1.0);
        assert_eq!(items[0]["unit_price"], 1000.0);
        assert_eq!(items[0]["total"], 1000.0);
    }

    #[test]
    fn extracts_english_invoice_with_gross_line_items() {
        let text = "\
Vendor: Northwind Logistics LLC
Invoice No.: INV-4402
Invoice Date: October 14, 2026
Description | Qty | Unit Price | Total
Cloud Backup Tier 2 | 2 | $150.00 | $300.00
Support Retainer | 1 | $200.00 | $200.00
Total Amount: $500.00
";
        let draft = extract_invoice_draft(text);
        assert!(draft.is_complete_and_plausible, "draft: {draft:?}");
        let items = draft.partial_data["line_items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["description"], "Cloud Backup Tier 2");
        assert_eq!(items[1]["total"], 200.0);
    }

    #[test]
    fn triggers_fallback_when_line_items_sum_contradicts_total() {
        let text = "\
Acme Cloud Services GmbH
Rechnungsnummer: RE-2026-9999
Rechnungsdatum: 14.10.2026
Pos Beschreibung Menge Einzelpreis Gesamt
1 Server Hosting Q4 1 100,00 EUR 100,00 EUR
MwSt. 19%: 19,00 EUR
Gesamtbetrag: 999,00 EUR
";
        let draft = extract_invoice_draft(text);
        assert!(
            !draft.is_complete_and_plausible,
            "mismatched line-item sum should disable local short-circuit"
        );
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

    #[test]
    fn skips_recipient_company_line_and_picks_issuer_vendor() {
        let text = "\
Rechnung
Kunde: Beta Client GmbH
Acme Cloud Services GmbH
Rechnungsnummer: RE-2026-42
Rechnungsdatum: 14.10.2026
Gesamtbetrag: 250,00 EUR
";
        let draft = extract_invoice_draft(text);
        assert!(draft.is_complete_and_plausible);
        assert_eq!(draft.partial_data["vendor"], "Acme Cloud Services GmbH");
    }

    #[test]
    fn extracts_sliced_invoices_multiline_leading_qty_table() {
        let text = "\
From:
DEMO - Sliced Invoices
Invoice Number INV-3337
Invoice Date January 25, 2016
Due Date January 31, 2016
Total Due $93.50
Hrs/Qty Service Rate/Price Adjust Sub Total
1.00 Web Design
This is a sample description... $85.00 0.00% $85.00
Sub Total $85.00
Tax $8.50
Total $93.50
";
        let draft = extract_invoice_draft(text);
        assert!(draft.is_complete_and_plausible, "draft: {draft:?}");
        let items = draft.partial_data["line_items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["quantity"], 1.0);
        assert_eq!(items[0]["unit_price"], 85.0);
        assert_eq!(items[0]["total"], 85.0);
        assert!(
            items[0]["description"]
                .as_str()
                .unwrap()
                .contains("Web Design")
        );
    }

    #[test]
    fn escalates_to_cloud_fallback_when_table_or_subtotal_yields_empty_line_items() {
        let text = "\
From:
DEMO - Sliced Invoices
Invoice Number INV-3337
Invoice Date January 25, 2016
Total Due $93.50
Hrs/Qty Service Rate/Price Adjust Sub Total
unparseable scrambled row layout without price columns
Sub Total $85.00
Tax $8.50
Total $93.50
";
        let draft = extract_invoice_draft(text);
        assert!(!draft.is_complete_and_plausible);
        assert!(
            draft
                .missing_required_fields
                .contains(&"line_items".to_string())
        );
    }

    #[test]
    fn extracts_lg_electronics_split_summary_and_price_before_qty() {
        let text = "\
LG Electronics Deutschland GmbH
Alfred-Herrhausen-Allee 3-5
65760 Eschborn
Ust-IDNr. ATU61656158
RECHNUNG RECHNUNGSNR. INV14197259
RECHNUNGSDATUM 04/12/2026
LIEFERDATUM 30/11/2026
ARTIKEL ARTIKEL BEZEICHNUNG STÜCKPREIS € MENGE GESAMTBETRAG €
OLED55C5ELB.AEU OLED TV 55 (UD) 854,10 1 854,10
Zahlungsmethode : Kreditkarte Gesamt der Artikel inkl. MwSt.
Versandkosten inkl. MwSt.
Service/Installationskosten inkl. MWSt.
Gesamtsumme inkl. MwSt.
Gesamtpreis Netto (exkl. MWSt)
Enthaltene MwSt. (20%)
854,10
0,00
0,00
854,10
711,75
142,35
";
        let draft = extract_invoice_draft(text);
        assert!(draft.is_complete_and_plausible, "draft: {draft:?}");
        assert_eq!(
            draft.partial_data["vendor"],
            "LG Electronics Deutschland GmbH"
        );
        assert_eq!(draft.partial_data["invoice_number"], "INV14197259");
        assert_eq!(draft.partial_data["date"], "2026-12-04");
        assert_eq!(draft.partial_data["currency"], "EUR");
        assert_eq!(draft.partial_data["total_amount"], 854.1);
        assert_eq!(draft.partial_data["tax_amount"], 142.35);

        let items = draft.partial_data["line_items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["description"], "OLED55C5ELB.AEU OLED TV 55 (UD)");
        assert_eq!(items[0]["quantity"], 1.0);
        assert_eq!(items[0]["unit_price"], 854.1);
        assert_eq!(items[0]["total"], 854.1);
    }

    #[test]
    fn does_not_confuse_inkl_mwst_total_line_with_tax_amount() {
        let text = "\
Acme Cloud Services GmbH
Rechnungsnummer: RE-2026-500
Rechnungsdatum: 04.12.2026
Gesamtsumme inkl. MwSt.: 854,10 EUR
Enthaltene MwSt. (20%): 142,35 EUR
";
        let draft = extract_invoice_draft(text);
        assert!(draft.is_complete_and_plausible, "draft: {draft:?}");
        assert_eq!(draft.partial_data["total_amount"], 854.1);
        assert_eq!(draft.partial_data["tax_amount"], 142.35);
    }
}
