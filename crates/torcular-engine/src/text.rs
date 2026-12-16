//! Text extraction through the one interpreter pass.

use torcular_content::{page_is_xfa_fallback, FontCache, FontSearch, Interpreter};
use torcular_layout::LayoutPage;

use crate::{Document, EngineError, ErrorKind};

/// Runs the text pass for one page of an already page-scoped document.
///
/// Hosts that page-scope reads themselves (the CLI's lazy paths) hand the
/// scoped document in; `Document::text_page_layout` does it from the shell.
pub fn text_page_layout_for(
    info: &torcular_content::PageInfo,
    document: &torcular_syntax::lopdf::Document,
    blocks: bool,
    bind_datasets: bool,
    wrap_fixed: bool,
    fonts: &FontSearch,
    cache: &mut FontCache,
) -> Result<LayoutPage, EngineError> {
    text_page_layout_with_diagnostics(info, document, blocks, bind_datasets, wrap_fixed, fonts, cache)
        .map(|(layout, _diagnostics)| layout)
}

/// The text pass plus the interpreter diagnostics it collected.
pub fn text_page_layout_with_diagnostics(
    info: &torcular_content::PageInfo,
    document: &torcular_syntax::lopdf::Document,
    blocks: bool,
    bind_datasets: bool,
    wrap_fixed: bool,
    fonts: &FontSearch,
    cache: &mut FontCache,
) -> Result<(LayoutPage, Vec<String>), EngineError> {
    let layout = LayoutPage::new(info.index, info.page_box.clone());
    let mut interpreter = Interpreter::for_text_with_search_and_fonts_on_page(
        document,
        info.object_id,
        layout,
        fonts,
        cache,
    );
    interpreter.set_duplicate_flags(false);
    interpreter.set_line_text(false);
    interpreter.set_paint_glyphs(false);
    run_page_or_xfa(interpreter_ref(&mut interpreter), document, info, fonts, bind_datasets, wrap_fixed)?;
    let diagnostics: Vec<String> = interpreter.diagnostics().to_vec();
    let finished = if interpreter.glyph_count() == 0 && page_is_xfa_fallback(document, info.object_id)
    {
        drop(interpreter);
        let fallback_layout = LayoutPage::new(info.index, info.page_box.clone());
        let mut fallback = Interpreter::for_text_with_search_and_fonts_on_page(
            document,
            info.object_id,
            fallback_layout,
            fonts,
            cache,
        );
        fallback.set_duplicate_flags(false);
        fallback.set_line_text(false);
        fallback.set_paint_glyphs(false);
        fallback
            .run_page(document, info.object_id)
            .map_err(|error| EngineError::new(ErrorKind::Render).with_context("text fallback").with_detail(error.message))?;
        finish_layout(fallback, blocks)
    } else {
        finish_layout(interpreter, blocks)
    };
    Ok((finished, diagnostics))
}

/// The structure-ordered text page for a layout built from a scoped document.
pub fn structure_text_page_for(
    info: &torcular_content::PageInfo,
    document: &torcular_syntax::lopdf::Document,
    layout: &LayoutPage,
) -> Result<torcular_layout::TextPage, EngineError> {
    torcular_content::textpage::structure_text_page(document, info.object_id, layout).map_err(|error| {
        EngineError::new(ErrorKind::Render)
            .with_context("structure text page")
            .with_detail(error)
    })
}
impl Document {
    /// Runs the text pass for one page and returns its layout.
    pub fn text_page_layout(
        &self,
        page: u32,
        blocks: bool,
        bind_datasets: bool,
        wrap_fixed: bool,
        fonts: &FontSearch,
        cache: &mut FontCache,
    ) -> Result<LayoutPage, EngineError> {
        let info = self.text_page_info(page)?;
        let document = self.page_scope(&info)?;
        text_page_layout_for(&info, &document, blocks, bind_datasets, wrap_fixed, fonts, cache)
    }

    /// The text pass for one page with the interpreter diagnostics.
    pub fn text_page_layout_with_diagnostics(
        &self,
        page: u32,
        blocks: bool,
        bind_datasets: bool,
        wrap_fixed: bool,
        fonts: &FontSearch,
        cache: &mut FontCache,
    ) -> Result<(LayoutPage, Vec<String>), EngineError> {
        let info = self.text_page_info(page)?;
        let document = self.page_scope(&info)?;
        text_page_layout_with_diagnostics(
            &info,
            &document,
            blocks,
            bind_datasets,
            wrap_fixed,
            fonts,
            cache,
        )
    }

    /// The structure-ordered text page for a layout built from this document.
    pub fn structure_text_page(
        &self,
        page: u32,
        layout: &LayoutPage,
    ) -> Result<torcular_layout::TextPage, EngineError> {
        let info = self.text_page_info(page)?;
        let document = self.page_scope(&info)?;
        structure_text_page_for(&info, &document, layout)
    }

    fn text_page_info(&self, page: u32) -> Result<torcular_content::PageInfo, EngineError> {
        self.pages
            .iter()
            .find(|candidate| candidate.index == page)
            .cloned()
            .ok_or_else(|| {
                EngineError::new(ErrorKind::InvalidInput)
                    .with_context("text page")
                    .with_detail(format!("page {page} not found"))
            })
    }
}

fn run_page_or_xfa(
    interpreter: &mut Interpreter,
    document: &torcular_syntax::lopdf::Document,
    info: &torcular_content::PageInfo,
    fonts: &FontSearch,
    bind_datasets: bool,
    wrap_fixed: bool,
) -> Result<(), EngineError> {
    match torcular_content::paint_xfa_page_with_options(
        interpreter,
        document,
        info.object_id,
        info.index,
        fonts,
        bind_datasets,
        true,
        wrap_fixed,
    ) {
        torcular_content::XfaPaintOutcome::Painted { .. } => Ok(()),
        torcular_content::XfaPaintOutcome::Failed(_) | torcular_content::XfaPaintOutcome::NotXfa => {
            interpreter
                .run_page(document, info.object_id)
                .map_err(|error| EngineError::new(ErrorKind::Render).with_context("run_page").with_detail(error.message))
        }
    }
}

fn interpreter_ref(interpreter: &mut Interpreter) -> &mut Interpreter {
    interpreter
}

fn finish_layout(interpreter: Interpreter, blocks: bool) -> LayoutPage {
    if blocks {
        interpreter.finish()
    } else {
        interpreter.finish_ungrouped()
    }
}