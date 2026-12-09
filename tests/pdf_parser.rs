mod common;

use std::time::Instant;

use bytes::Bytes;
use docupulse::{
    error::ErrorCode,
    pdf::{PdfParser, PureRustPdfParser},
};

#[test]
fn parses_valid_single_page_pdf_and_extracts_text() {
    let pdf_bytes = common::build_text_pdf(&[&[
        "Acme Cloud Services GmbH",
        "Rechnungsnummer: RE-2026-9812",
        "Rechnungsdatum: 14.10.2026",
        "Gesamtbetrag: 1.190,00 EUR",
    ]]);

    let parser = PureRustPdfParser::new();
    let start = Instant::now();
    let doc = parser
        .parse("rechnung.pdf".to_string(), Bytes::from(pdf_bytes))
        .expect("valid PDF should parse");
    let elapsed = start.elapsed();

    assert_eq!(doc.filename, "rechnung.pdf");
    assert_eq!(doc.page_count, 1);
    assert!(doc.raw_text.contains("RE-2026-9812"));
    assert!(doc.raw_text.contains("Acme Cloud Services GmbH"));
    assert!(elapsed.as_millis() < 500, "took {elapsed:?}");
}

#[test]
fn accepts_five_pages_and_rejects_six_pages() {
    let parser = PureRustPdfParser::new();

    let five_pages = common::build_text_pdf(&[
        &["Page 1 text for invoice document verification"],
        &["Page 2 text"],
        &["Page 3 text"],
        &["Page 4 text"],
        &["Page 5 text"],
    ]);
    let parsed = parser
        .parse("five.pdf".to_string(), Bytes::from(five_pages))
        .expect("5-page PDF should succeed");
    assert_eq!(parsed.page_count, 5);

    let six_pages = common::build_text_pdf(&[
        &["Page 1 text for invoice document verification"],
        &["Page 2"],
        &["Page 3"],
        &["Page 4"],
        &["Page 5"],
        &["Page 6"],
    ]);
    let err = parser
        .parse("six.pdf".to_string(), Bytes::from(six_pages))
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::PageLimitExceeded);
}

#[test]
fn rejects_non_pdf_and_corrupted_pdf_with_invalid_pdf() {
    let parser = PureRustPdfParser::new();

    let non_pdf = parser
        .parse(
            "notes.txt".to_string(),
            Bytes::from_static(b"This is plain text, not a PDF"),
        )
        .unwrap_err();
    assert_eq!(non_pdf.code, ErrorCode::InvalidPdf);

    let corrupt = parser
        .parse(
            "corrupt.pdf".to_string(),
            Bytes::from_static(b"%PDF-1.7\n%corrupted-trailer-missing"),
        )
        .unwrap_err();
    assert_eq!(corrupt.code, ErrorCode::InvalidPdf);
}

#[test]
fn rejects_encrypted_pdf_with_encrypted_pdf_error() {
    let parser = PureRustPdfParser::new();
    let encrypted = common::build_encrypted_marker_pdf();
    let err = parser
        .parse("secret.pdf".to_string(), Bytes::from(encrypted))
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::EncryptedPdf);
}

#[test]
fn rejects_empty_or_too_short_text_layer_as_scan() {
    let parser = PureRustPdfParser::new();

    let empty = common::build_text_pdf(&[&[]]);
    let err_empty = parser
        .parse("scan.pdf".to_string(), Bytes::from(empty))
        .unwrap_err();
    assert_eq!(err_empty.code, ErrorCode::EmptyTextLayer);

    let short = common::build_text_pdf(&[&["Scan 123"]]);
    let err_short = parser
        .parse("short.pdf".to_string(), Bytes::from(short))
        .unwrap_err();
    assert_eq!(err_short.code, ErrorCode::EmptyTextLayer);
}
