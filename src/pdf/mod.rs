pub mod pure_rust;

use bytes::Bytes;

use crate::error::AppError;

pub use pure_rust::PureRustPdfParser;

/// Required magic-byte prefix for valid PDF files.
pub const PDF_MAGIC_BYTES: &[u8] = b"%PDF-";
/// Maximum number of PDF pages allowed in the synchronous MVP.
pub const MAX_PAGES: u32 = 5;
/// Minimum number of printable non-whitespace characters required to consider a PDF text-based.
pub const MIN_PRINTABLE_CHARS: usize = 20;

/// Extracted text and metadata produced by `PdfParser`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDocument {
    pub filename: String,
    pub page_count: u32,
    pub raw_text: String,
}

/// Outgoing port abstracting local PDF validation and text-layer extraction.
pub trait PdfParser: Send + Sync {
    fn parse(&self, filename: String, pdf_bytes: Bytes) -> Result<ParsedDocument, AppError>;
}
