#![no_main]

use libfuzzer_sys::fuzz_target;
use torcular_syntax::{Document, LoadOptions};

/// Parse a document with a small decompression ceiling and exercise the
/// document-level readers.  Recovery is enabled (strict = false), which is
/// the loader browsers use.
fuzz_target!(|data: &[u8]| {
    let options = LoadOptions {
        max_decompressed_size: Some(8 * 1024 * 1024),
        ..LoadOptions::default()
    };
    let Ok(document) = Document::load_mem_with_options(data, options) else {
        return;
    };
    let _ = document.get_pages().len();
    let _ = torcular_content::document_info(&document);
    let _ = torcular_content::document_metadata(&document);
    let _ = torcular_content::document_outlines(&document);
    let _ = torcular_content::document_links(&document);
});
