use std::sync::LazyLock;

use chrono::NaiveDate;
use regex::Regex;

static ISO_DATE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\d{4})[-/](\d{1,2})[-/](\d{1,2})\b").expect("valid regex"));
static DMY_DATE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(\d{1,2})[./](\d{1,2})[./](\d{4})\b").expect("valid regex"));
static DAY_MONTH_NAME_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(\d{1,2})\.?\s+([[:alpha:]äöüÄÖÜ]+)\.?\s+(\d{4})\b").expect("valid regex")
});
static MONTH_NAME_DAY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b([[:alpha:]]+)\.?\s+(\d{1,2}),?\s+(\d{4})\b").expect("valid regex")
});
static AMOUNT_TOKEN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:[+-]\s*)?(?:\d{1,3}(?:[.,\s]\d{3})+|\d+)(?:[.,]\d{1,2}|,-)?")
        .expect("valid regex")
});

/// Normalizes a date expression (ISO, DE/EU `DD.MM.YYYY`, `DD/MM/YYYY`, or month names) to `YYYY-MM-DD`.
pub fn normalize_date(input: &str) -> Option<String> {
    let cleaned = input.replace('\u{00A0}', " ");

    if let Some(caps) = ISO_DATE_RE.captures(&cleaned)
        && let (Ok(y), Ok(m), Ok(d)) = (
            caps[1].parse::<i32>(),
            caps[2].parse::<u32>(),
            caps[3].parse::<u32>(),
        )
        && let Some(date) = NaiveDate::from_ymd_opt(y, m, d)
    {
        return Some(date.format("%Y-%m-%d").to_string());
    }

    if let Some(caps) = DMY_DATE_RE.captures(&cleaned)
        && let (Ok(d), Ok(m), Ok(y)) = (
            caps[1].parse::<u32>(),
            caps[2].parse::<u32>(),
            caps[3].parse::<i32>(),
        )
        && let Some(date) = NaiveDate::from_ymd_opt(y, m, d)
    {
        return Some(date.format("%Y-%m-%d").to_string());
    }

    if let Some(caps) = DAY_MONTH_NAME_RE.captures(&cleaned)
        && let (Ok(d), Some(m), Ok(y)) = (
            caps[1].parse::<u32>(),
            parse_month_name(&caps[2]),
            caps[3].parse::<i32>(),
        )
        && let Some(date) = NaiveDate::from_ymd_opt(y, m, d)
    {
        return Some(date.format("%Y-%m-%d").to_string());
    }

    if let Some(caps) = MONTH_NAME_DAY_RE.captures(&cleaned)
        && let (Some(m), Ok(d), Ok(y)) = (
            parse_month_name(&caps[1]),
            caps[2].parse::<u32>(),
            caps[3].parse::<i32>(),
        )
        && let Some(date) = NaiveDate::from_ymd_opt(y, m, d)
    {
        return Some(date.format("%Y-%m-%d").to_string());
    }

    None
}

fn parse_month_name(raw: &str) -> Option<u32> {
    match raw.to_lowercase().as_str() {
        "jan" | "januar" | "january" => Some(1),
        "feb" | "februar" | "february" => Some(2),
        "mär" | "maerz" | "märz" | "mar" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "mai" | "may" => Some(5),
        "jun" | "juni" | "june" => Some(6),
        "jul" | "juli" | "july" => Some(7),
        "aug" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "okt" | "oktober" | "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "dez" | "dezember" | "dec" | "december" => Some(12),
        _ => None,
    }
}

/// Normalizes a currency token or symbol into a 3-letter uppercase ISO-4217 code.
pub fn normalize_currency(input: &str) -> Option<String> {
    let upper = input.to_uppercase();
    if input.contains('€') || contains_word(&upper, "EUR") || contains_word(&upper, "EURO") {
        return Some("EUR".to_string());
    }
    if contains_word(&upper, "CHF") || input.contains("Fr.") || input.contains("SFr") {
        return Some("CHF".to_string());
    }
    if input.contains('$') || contains_word(&upper, "USD") || upper.contains("US$") {
        return Some("USD".to_string());
    }
    if input.contains('£') || contains_word(&upper, "GBP") {
        return Some("GBP".to_string());
    }
    for code in ["PLN", "CZK", "SEK", "NOK", "DKK", "JPY", "CAD", "AUD"] {
        if contains_word(&upper, code) {
            return Some(code.to_string());
        }
    }
    None
}

fn contains_word(haystack: &str, word: &str) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|token| token == word)
}

/// Normalizes DE/EN monetary amounts (e.g. `1.190,00 EUR`, `$1,190.00`, `190,-`) to `f64` rounded to 2 decimals.
pub fn normalize_amount(input: &str) -> Option<f64> {
    let val = parse_numeric_token(input)?;
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    Some((val * 100.0).round() / 100.0)
}

/// Parses a numeric quantity or price token without rounding to 2 decimals.
pub fn parse_numeric_token(input: &str) -> Option<f64> {
    let cleaned = input.replace('\u{00A0}', " ");
    let mat = AMOUNT_TOKEN_RE.find(&cleaned)?;
    let raw = mat.as_str().trim();
    if raw.is_empty() || raw.starts_with('-') {
        return None;
    }

    let raw = raw.trim_start_matches('+').trim();
    let mut normalized = raw.replace(' ', "");
    if let Some(stripped) = normalized.strip_suffix(",-") {
        normalized = stripped.to_string();
    }

    let last_dot = normalized.rfind('.');
    let last_comma = normalized.rfind(',');

    let canonical = match (last_dot, last_comma) {
        (Some(d), Some(c)) => {
            if c > d {
                // DE: 1.190,00 -> remove dots, comma -> dot
                normalized.replace('.', "").replace(',', ".")
            } else {
                // EN: 1,190.00 -> remove commas
                normalized.replace(',', "")
            }
        }
        (None, Some(c)) => {
            let digits_after = normalized.len() - c - 1;
            if digits_after == 3
                && !normalized.starts_with("0,")
                && normalized.matches(',').count() == 1
            {
                // Likely thousands separator e.g. 1,000
                normalized.replace(',', "")
            } else {
                normalized.replace(',', ".")
            }
        }
        (Some(d), None) => {
            let dot_count = normalized.matches('.').count();
            let digits_after = normalized.len() - d - 1;
            if dot_count > 1 || (digits_after == 3 && !normalized.starts_with("0.")) {
                // Likely thousands separator e.g. 1.190 or 1.000.000
                normalized.replace('.', "")
            } else {
                normalized
            }
        }
        (None, None) => normalized,
    };

    canonical.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_various_date_formats() {
        assert_eq!(normalize_date("14.10.2026").as_deref(), Some("2026-10-14"));
        assert_eq!(normalize_date("4.5.2026").as_deref(), Some("2026-05-04"));
        assert_eq!(normalize_date("2026-10-14").as_deref(), Some("2026-10-14"));
        assert_eq!(normalize_date("14/10/2026").as_deref(), Some("2026-10-14"));
        assert_eq!(
            normalize_date("14. Oktober 2026").as_deref(),
            Some("2026-10-14")
        );
        assert_eq!(
            normalize_date("October 14, 2026").as_deref(),
            Some("2026-10-14")
        );
        assert_eq!(normalize_date("30.02.2026"), None);
    }

    #[test]
    fn normalizes_de_and_en_amounts() {
        assert_eq!(normalize_amount("1.190,00 EUR"), Some(1190.0));
        assert_eq!(normalize_amount("$1,190.00"), Some(1190.0));
        assert_eq!(normalize_amount("190,50 €"), Some(190.5));
        assert_eq!(normalize_amount("1.190,-"), Some(1190.0));
        assert_eq!(normalize_amount("1000"), Some(1000.0));
        assert_eq!(normalize_amount("-50.00"), None);
    }

    #[test]
    fn normalizes_currencies() {
        assert_eq!(normalize_currency("1.190,00 €").as_deref(), Some("EUR"));
        assert_eq!(normalize_currency("Total: 500 USD").as_deref(), Some("USD"));
        assert_eq!(normalize_currency("CHF 240.00").as_deref(), Some("CHF"));
        assert_eq!(normalize_currency("£99.99").as_deref(), Some("GBP"));
    }
}
