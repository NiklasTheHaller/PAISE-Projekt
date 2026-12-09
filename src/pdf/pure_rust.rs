use std::panic::{AssertUnwindSafe, catch_unwind};

use bytes::Bytes;

use crate::{
    error::AppError,
    pdf::{MAX_PAGES, MIN_PRINTABLE_CHARS, PDF_MAGIC_BYTES, ParsedDocument, PdfParser},
};

/// Pure-Rust PDF parser using `lopdf` for structural/security checks and `pdf-extract` for text.
#[derive(Debug, Default, Clone, Copy)]
pub struct PureRustPdfParser;

impl PureRustPdfParser {
    pub fn new() -> Self {
        Self
    }
}

impl PdfParser for PureRustPdfParser {
    fn parse(&self, filename: String, pdf_bytes: Bytes) -> Result<ParsedDocument, AppError> {
        if pdf_bytes.len() < PDF_MAGIC_BYTES.len()
            || &pdf_bytes[..PDF_MAGIC_BYTES.len()] != PDF_MAGIC_BYTES
        {
            return Err(AppError::invalid_pdf(
                "uploaded file is not a valid PDF (missing %PDF- header)",
            ));
        }

        let doc = match lopdf::Document::load_mem(&pdf_bytes) {
            Ok(doc) => doc,
            Err(lopdf::Error::Decryption(_)) | Err(lopdf::Error::AlreadyEncrypted) => {
                return Err(AppError::encrypted_pdf(
                    "password-protected or encrypted PDFs are not supported",
                ));
            }
            Err(err) => {
                return Err(AppError::invalid_pdf(format!(
                    "failed to parse PDF structure: {err}"
                )));
            }
        };

        if doc.is_encrypted() {
            return Err(AppError::encrypted_pdf(
                "password-protected or encrypted PDFs are not supported",
            ));
        }

        let pages = doc.get_pages();
        let page_count = u32::try_from(pages.len()).unwrap_or(u32::MAX);
        if page_count == 0 {
            return Err(AppError::invalid_pdf("PDF contains zero pages"));
        }
        if page_count > MAX_PAGES {
            return Err(AppError::page_limit_exceeded(format!(
                "PDF has {page_count} pages, which exceeds the synchronous MVP limit of {MAX_PAGES} pages"
            )));
        }

        let extracted = match catch_unwind(AssertUnwindSafe(|| {
            pdf_extract::extract_text_from_mem(&pdf_bytes)
        })) {
            Ok(Ok(text)) => text,
            Ok(Err(_)) | Err(_) => {
                let page_numbers: Vec<u32> = pages.keys().copied().collect();
                doc.extract_text(&page_numbers).map_err(|err| {
                    AppError::invalid_pdf(format!("failed to extract PDF text layer: {err}"))
                })?
            }
        };

        let raw_text = normalize_pdf_text(&extracted);
        let printable_count = count_printable_chars(&raw_text);
        if printable_count < MIN_PRINTABLE_CHARS {
            return Err(AppError::empty_text_layer(format!(
                "PDF contains only {printable_count} printable characters (minimum {MIN_PRINTABLE_CHARS}); scanned PDFs without a text layer are not supported in the MVP"
            )));
        }

        Ok(ParsedDocument {
            filename,
            page_count,
            raw_text,
        })
    }
}

fn normalize_pdf_text(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{00A0}', " ")
}

fn count_printable_chars(text: &str) -> usize {
    text.chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .count()
}
