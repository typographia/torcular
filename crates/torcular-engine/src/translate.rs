//! Dual-page translation and the host-facing overlay/text-replacement pass.

use std::collections::BTreeMap;

use torcular_content::FontSearch;
use torcular_layout::{ParagraphPair, Rect, TableGrid};
use torcular_syntax::lopdf::Document as LopdfDocument;
use torcular_syntax::{EngineError, ErrorKind};

use torcular_write::translate as wt;

pub use torcular_write::annotation::{AnnotationTextEdit, WidgetValueEdit};
pub use torcular_write::translate::{
    ClonePageStats, DualTranslateReport, LayoutStrategy, TranslateMock, TranslateStage,
    TypesetOptions, VerifyDualReport,
};
pub use torcular_write::{OverlayText, StrippedPageStats, TextReplacement};

use crate::{Document, SaveMode};

fn map_write(context: &'static str, error: torcular_write::WriteError) -> EngineError {
    EngineError::new(ErrorKind::Edit)
        .with_context(context)
        .with_detail(error.to_string())
}

/// How to run the dual-page translation.
pub struct DualTranslateRequest<'a> {
    /// The output face's font program.
    pub font_data: &'a [u8],
    /// Optional bold companion face.
    pub bold_font_data: Option<&'a [u8]>,
    pub options: &'a TypesetOptions,
    pub seed: u64,
    pub mock: TranslateMock,
    /// Staged chain; `None` runs the single-pass writer.
    pub stage: Option<TranslateStage>,
    /// Explicit paragraph pairs for the stages that consume them.
    pub pairs: Option<&'a [ParagraphPair]>,
    /// Table cell grids to apply during layout.
    pub grids: Option<&'a [Vec<TableGrid>]>,
}

/// One pass over the document that may rewrite XFA datasets, widget values,
/// then the text itself (in-place replacement, surgical overlay or overlay).
pub struct TextApplyRequest<'a> {
    pub mode: SaveMode,
    pub dataset_edits: &'a [torcular_xfa::DatasetEdit],
    pub widget_edits: &'a [WidgetValueEdit],
    pub replacements: &'a [TextReplacement],
    pub overlay: &'a [OverlayText],
    pub selection: &'a BTreeMap<u32, Vec<Rect>>,
    pub search: &'a FontSearch,
    pub font_data: Option<&'a [u8]>,
    pub annotation_edits: &'a [AnnotationTextEdit],
    pub in_place: bool,
    pub surgical: bool,
}

/// The rewritten bytes and, for the surgical writer, per-page strip stats.
pub struct TextApplyReport {
    pub bytes: Vec<u8>,
    pub strip_pages: Vec<StrippedPageStats>,
}

impl Document {
    /// Translates the document into a dual-page (or mono) output.
    pub fn translate_dual(
        &self,
        request: &DualTranslateRequest<'_>,
    ) -> Result<(Vec<u8>, DualTranslateReport), EngineError> {
        let file = self.file()?;
        let result = match request.stage {
            Some(stage) => wt::translate_dual_staged(
                file,
                request.font_data,
                request.options,
                stage,
                request.pairs,
            ),
            None => match request.grids {
                Some(grids) => wt::translate_dual_with_grid(
                    file,
                    request.font_data,
                    request.bold_font_data,
                    grids,
                    request.options,
                    request.seed,
                    request.mock,
                ),
                None => wt::translate_dual_with_bold(
                    file,
                    request.font_data,
                    request.bold_font_data,
                    request.options,
                    request.seed,
                    request.mock,
                ),
            },
        };
        result.map_err(|error| map_write("translate_dual", error))
    }

    /// Runs the dataset/widget rewrite chain and then the text writer that
    /// matches `in_place` / `surgical` / overlay.
    pub fn apply_text_pass(
        &self,
        request: &TextApplyRequest<'_>,
    ) -> Result<TextApplyReport, EngineError> {
        let mode = match request.mode {
            SaveMode::Full => torcular_write::WriteMode::Full,
            SaveMode::Incremental => torcular_write::WriteMode::Incremental,
        };
        let base = self.file()?;
        let dataset_rewrite;
        let after_dataset: &torcular_syntax::PdfFile = if request.dataset_edits.is_empty() {
            base
        } else {
            let bytes = torcular_write::xfa_datasets::write_with_dataset_edits(
                base,
                request.dataset_edits,
                mode,
            )
            .map_err(|error| map_write("xfa datasets", error))?;
            dataset_rewrite = torcular_syntax::PdfFile::from_bytes(bytes);
            &dataset_rewrite
        };
        let widget_rewrite;
        let after_widget: &torcular_syntax::PdfFile = if request.widget_edits.is_empty() {
            after_dataset
        } else {
            let bytes = torcular_write::annotation::write_with_widget_values(
                after_dataset,
                request.widget_edits,
                request.search,
                mode,
            )
            .map_err(|error| map_write("widget values", error))?;
            widget_rewrite = torcular_syntax::PdfFile::from_bytes(bytes);
            &widget_rewrite
        };
        if request.in_place {
            let bytes = torcular_write::PdfWriter::replace_text_in_place_with_options_and_annotations(
                after_widget,
                request.replacements,
                request.search,
                request.font_data,
                mode,
                request.annotation_edits,
            )
            .map_err(|error| map_write("replace text in place", error))?;
            Ok(TextApplyReport { bytes, strip_pages: Vec::new() })
        } else if request.surgical {
            let out = torcular_write::PdfWriter::append_text_overlay_surgical_selected_and_annotations(
                after_widget,
                request.overlay,
                Some(request.selection),
                request.search,
                request.font_data,
                mode,
                request.annotation_edits,
            )
            .map_err(|error| map_write("surgical overlay", error))?;
            Ok(TextApplyReport { bytes: out.bytes, strip_pages: out.pages })
        } else {
            let bytes = torcular_write::PdfWriter::append_text_overlay_with_options_and_annotations(
                after_widget,
                request.overlay,
                request.font_data,
                mode,
                request.annotation_edits,
            )
            .map_err(|error| map_write("text overlay", error))?;
            Ok(TextApplyReport { bytes, strip_pages: Vec::new() })
        }
    }
}

/// Drops the source pages from a dual output, keeping the translated clones.
pub fn strip_source_pages(dual_bytes: &[u8]) -> Result<Vec<u8>, EngineError> {
    wt::strip_source_pages(dual_bytes).map_err(|error| map_write("strip_source_pages", error))
}

/// Converts a dual output to a mono output using its association file.
pub fn convert_dual_to_mono(dual_bytes: &[u8]) -> Result<Vec<u8>, EngineError> {
    wt::convert_dual_to_mono(dual_bytes).map_err(|error| map_write("convert_dual_to_mono", error))
}

/// Verifies a dual output against the report that produced it.
pub fn verify_dual(
    output_bytes: &[u8],
    report: &DualTranslateReport,
) -> Result<VerifyDualReport, EngineError> {
    wt::verify_dual(output_bytes, report).map_err(|error| map_write("verify_dual", error))
}

/// Reads the association JSON a dual output embeds.
pub fn read_association_file(bytes: &[u8]) -> Result<serde_json::Value, EngineError> {
    wt::read_association_file(bytes).map_err(|error| map_write("read_association_file", error))
}

/// Strips every text-showing operator on one page in place.
pub fn strip_text_in_place(
    document: &mut LopdfDocument,
    page_id: torcular_syntax::ObjectId,
) -> Result<ClonePageStats, EngineError> {
    wt::strip_text_in_place(document, page_id).map_err(|error| map_write("strip_text_in_place", error))
}

/// Strips the text-showing operators whose page-space box intersects `selection`.
pub fn strip_text_spans_in_place(
    document: &mut LopdfDocument,
    page_id: torcular_syntax::ObjectId,
    selection: &[Rect],
    search: &FontSearch,
) -> Result<ClonePageStats, EngineError> {
    wt::strip_text_spans_in_place(document, page_id, selection, search)
        .map_err(|error| map_write("strip_text_spans_in_place", error))
}
