//! Whole-document writers the CLI's `overlay` and `write` commands drive.

use torcular_content::FontSearch;
use torcular_syntax::{EngineError, ErrorKind};

use crate::Document;

/// Text to overlay on one page.
#[derive(Clone, Debug)]
pub struct OverlayRequest {
    pub page: u32,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub text: String,
    /// Optional font program for the overlay text (bundled otherwise).
    pub font_data: Option<Vec<u8>>,
}

/// How to rewrite the document.
#[derive(Clone, Copy, Debug, Default)]
pub struct WriteRequest {
    /// Rewrite the graph (full) instead of appending an update.
    pub full: bool,
    /// Replay a dynamic XFA template as real PDF pages.
    pub xfa_pages: bool,
    /// Keep the `/AcroForm /XFA` packet when replaying XFA pages.
    pub keep_xfa: bool,
    /// Wrap fixed-height XFA text while replaying.
    pub wrap_fixed: bool,
}

/// The rewritten bytes plus what the writer reported.
pub struct WriteReport {
    pub bytes: Vec<u8>,
    pub full: bool,
    /// Number of XFA pages written when `xfa_pages` was requested.
    pub xfa_page_total: Option<usize>,
    /// True when the `/XFA` packet was removed from the output.
    pub flattened: bool,
    pub warnings: Vec<String>,
}

impl Document {
    /// Appends a text overlay to one page and returns the written bytes.
    pub fn overlay_text(&self, request: &OverlayRequest) -> Result<Vec<u8>, EngineError> {
        self.ensure_editable()?;
        let file = self.file()?;
        let overlay = [torcular_write::OverlayText {
            page: request.page,
            x: request.x,
            y: request.y,
            size: request.size,
            text: request.text.clone(),
            cover: None,
            shaped: false,
            punctuation_compression: false,
            mcid: None,
        }];
        let written = match &request.font_data {
            Some(font) => torcular_write::PdfWriter::append_text_overlay_with_font(
                file,
                &overlay,
                font,
            ),
            None => torcular_write::PdfWriter::append_text_overlay(file, &overlay),
        }
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("overlay")
                .with_detail(error.to_string())
        })?;
        Ok(written)
    }

    /// Rewrites the document (incremental or full) and replays XFA pages when
    /// asked.
    pub fn write_document(
        &self,
        request: &WriteRequest,
        fonts: &FontSearch,
    ) -> Result<WriteReport, EngineError> {
        self.ensure_editable()?;
        let file = self.file()?;
        let mode = if request.full {
            torcular_write::WriteMode::Full
        } else {
            torcular_write::WriteMode::Incremental
        };
        if request.xfa_pages {
            let options = torcular_write::xfa_pages::XfaWriteOptions {
                mode,
                keep_xfa: request.keep_xfa,
                wrap_fixed: request.wrap_fixed,
            };
            let (bytes, report) = torcular_write::xfa_pages::write_xfa_pages(file, fonts, options)
                .map_err(|error| {
                    EngineError::new(ErrorKind::Edit)
                        .with_context("write xfa pages")
                        .with_detail(error.to_string())
                })?;
            return Ok(WriteReport {
                bytes,
                full: request.full,
                xfa_page_total: Some(report.pages),
                flattened: report.flattened,
                warnings: report.warnings,
            });
        }
        let options = torcular_write::WriteOptions {
            mode,
            ..torcular_write::WriteOptions::default()
        };
        let bytes = torcular_write::PdfWriter
            .write(file, &options)
            .map_err(|error| {
                EngineError::new(ErrorKind::Edit)
                    .with_context("write")
                    .with_detail(error.to_string())
            })?;
        Ok(WriteReport {
            bytes,
            full: request.full,
            xfa_page_total: None,
            flattened: false,
            warnings: Vec::new(),
        })
    }

    /// The raw XMP metadata packet, when the catalog carries one.
    pub fn xmp_packet(&self) -> Result<Option<String>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::xmp_packet(&parsed))
    }

    fn ensure_editable(&self) -> Result<(), EngineError> {
        let file = self.file()?;
        let encrypted = file.was_encrypted().map_err(|error| {
            EngineError::new(ErrorKind::Parse)
                .with_context("encryption")
                .with_detail(error.to_string())
        })?;
        if encrypted {
            return Err(EngineError::new(ErrorKind::Unsupported)
                .with_context("edit")
                .with_detail("encrypted PDFs are read-only in this build; decrypt them first"));
        }
        Ok(())
    }
}
