//! Page rasterisation through the one display-list pipeline.

use torcular_content::{
    paint_xfa_page_with_options, AnnotationVisibility, FontSearch, Interpreter, XfaPaintOutcome,
};
use torcular_display::DisplayList;
use torcular_layout::LayoutPage;
use torcular_render::Viewport;

use crate::{Document, EngineError, ErrorKind};

/// How to build a page's display list.
pub struct DisplayOptions<'a> {
    /// Font search used for substitution (bundled faces plus host fonts).
    pub fonts: &'a FontSearch,
    /// Paint glyph outlines; off for the type-map debug view.
    pub paint_glyphs: bool,
    /// Which annotations contribute ink.
    pub annotations: AnnotationVisibility,
    /// Dynamic XFA: include the page-area furniture.
    pub include_page_area_furniture: bool,
    /// Fixed-height XFA text wraps by default.
    pub wrap_fixed: bool,
    /// Dynamic XFA: bind datasets before painting.
    pub bind_datasets: bool,
    /// Run annotation appearances after the page content.
    pub paint_annotations: bool,
}

impl<'a> Default for DisplayOptions<'a> {
    fn default() -> Self {
        Self {
            fonts: empty_font_search(),
            paint_glyphs: true,
            annotations: AnnotationVisibility::All,
            include_page_area_furniture: false,
            wrap_fixed: false,
            bind_datasets: true,
            paint_annotations: true,
        }
    }
}

fn empty_font_search() -> &'static FontSearch {
    static FONTS: std::sync::OnceLock<FontSearch> = std::sync::OnceLock::new();
    FONTS.get_or_init(FontSearch::default)
}

/// A built page: layout, display list and the warnings the interpreter raised.
pub struct DisplayReport {
    pub layout: LayoutPage,
    pub display_list: DisplayList,
    pub diagnostics: Vec<String>,
    pub xfa_warnings: Vec<String>,
}

/// How to rasterise a page.
#[derive(Clone, Debug)]
pub struct RenderOptions {
    /// Pixel density (72 = 1:1 points).
    pub dpi: f32,
    /// Threads for the band scheduler; `None` picks from the pixel count.
    pub parallel: Option<usize>,
    /// Faster (larger) PNG compression settings.
    pub fast_png: bool,
    /// Also render the operation type map to PNG.
    pub type_map: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self { dpi: 72.0, parallel: None, fast_png: false, type_map: false }
    }
}

/// A rendered page: PNG bytes plus what the pipeline reported.
pub struct RenderReport {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub ops: usize,
    pub diagnostics: Vec<String>,
    pub xfa_warnings: Vec<String>,
    pub type_map_png: Option<Vec<u8>>,
}

impl Document {
    /// Page boxes in document order.
    pub fn pages(&self) -> &[torcular_content::PageInfo] {
        &self.pages
    }

    /// Builds one page's layout and display list, XFA-aware.
    pub fn page_display_list(
        &self,
        page: u32,
        options: &DisplayOptions<'_>,
    ) -> Result<DisplayReport, EngineError> {
        let info = self.resolve_page(page)?;
        let parsed = self.page_scope(&info)?;
        let mut interpreter = Interpreter::for_page_with_search(
            &parsed,
            info.object_id,
            info.index,
            info.page_box.clone(),
            options.fonts,
        );
        interpreter.set_paint_glyphs(options.paint_glyphs);
        interpreter.set_annotation_visibility(options.annotations);
        let mut xfa_warnings = Vec::new();
        match paint_xfa_page_with_options(
            &mut interpreter,
            &parsed,
            info.object_id,
            info.index,
            options.fonts,
            options.bind_datasets,
            options.include_page_area_furniture,
            options.wrap_fixed,
        ) {
            XfaPaintOutcome::Painted { warnings } => xfa_warnings.extend(warnings),
            XfaPaintOutcome::Failed(message) => {
                xfa_warnings.push(format!("XFA layout failed: {message}; using the page content stream"));
                interpreter
                    .run_page(&parsed, info.object_id)
                    .map_err(|error| EngineError::new(ErrorKind::Render).with_context("run_page").with_detail(error.message))?;
            }
            XfaPaintOutcome::NotXfa => {
                interpreter
                    .run_page(&parsed, info.object_id)
                    .map_err(|error| EngineError::new(ErrorKind::Render).with_context("run_page").with_detail(error.message))?;
            }
        }
        if options.paint_annotations {
            let _ = interpreter.run_annotations(&parsed, info.object_id, options.fonts);
        }
        let diagnostics: Vec<String> = interpreter.diagnostics().to_vec();
        let (layout, display_list) = interpreter.finish_page();
        Ok(DisplayReport { layout, display_list, diagnostics, xfa_warnings })
    }

    /// Rasterises one page to PNG through the display list.
    ///
    /// `display` must have been built with `paint_glyphs = false` for the
    /// normal render path, matching the CLI's historical behaviour.
    pub fn render_page_png(
        &self,
        page: u32,
        fonts: &FontSearch,
        display: &DisplayOptions<'_>,
        render: &RenderOptions,
    ) -> Result<RenderReport, EngineError> {
        let report = self.page_display_list(page, &DisplayOptions { fonts, ..DisplayOptions { fonts, ..clone_display(display) } })?;
        let info = self.resolve_page(page)?;
        let viewport = Viewport::from_page_box(&info.page_box, render.dpi);
        let parallel = render.parallel.unwrap_or_else(|| {
            let pixels = u64::from(viewport.pixel_width()) * u64::from(viewport.pixel_height());
            if pixels >= 512 * 512 {
                std::thread::available_parallelism().map_or(1, |threads| threads.get().min(4))
            } else {
                1
            }
        });
        let pixmap = if parallel > 1 {
            torcular_render::render_parallel(&report.display_list, &viewport, parallel)
        } else {
            torcular_render::render(&report.display_list, &viewport)
        }
        .map_err(|error| EngineError::new(ErrorKind::Render).with_context("render").with_detail(error.to_string()))?;
        let mut png = Vec::new();
        torcular_render::write_png_with_speed_to(
            &pixmap,
            &mut png,
            render.fast_png,
        )
        .map_err(|error| EngineError::new(ErrorKind::Render).with_context("png").with_detail(error.to_string()))?;
        let type_map_png = if render.type_map {
            let map = torcular_render::type_map(&report.display_list, &viewport)
                .map_err(|error| EngineError::new(ErrorKind::Render).with_context("type_map").with_detail(error.to_string()))?;
            Some(
                torcular_render::encode_png(map.width(), map.height(), map.data())
                    .map_err(|error| EngineError::new(ErrorKind::Render).with_context("type_map png").with_detail(error.to_string()))?,
            )
        } else {
            None
        };
        Ok(RenderReport {
            png,
            width: pixmap.width(),
            height: pixmap.height(),
            ops: report.display_list.ops.len(),
            diagnostics: report.diagnostics,
            xfa_warnings: report.xfa_warnings,
            type_map_png,
        })
    }
}

fn clone_display<'a>(display: &DisplayOptions<'a>) -> DisplayOptions<'a> {
    DisplayOptions {
        fonts: display.fonts,
        paint_glyphs: display.paint_glyphs,
        annotations: display.annotations,
        include_page_area_furniture: display.include_page_area_furniture,
        wrap_fixed: display.wrap_fixed,
        bind_datasets: display.bind_datasets,
        paint_annotations: display.paint_annotations,
    }
}

impl Document {
    /// The page's box; dynamic XFA logical pages N>1 resolve to the single
    /// placeholder page with the requested index.
    fn resolve_page(&self, page: u32) -> Result<torcular_content::PageInfo, EngineError> {
        if let Some(info) = self.pages.iter().find(|candidate| candidate.index == page) {
            return Ok(info.clone());
        }
        let placeholder = self.pages.first().ok_or_else(|| {
            EngineError::new(ErrorKind::InvalidInput).with_context("page").with_detail("document has no pages")
        })?;
        if self.pages.len() == 1 && page > 0 {
            let parsed = self.page_scope(placeholder)?;
            if torcular_content::page_is_xfa_fallback(&parsed, placeholder.object_id) {
                if let Some(count) = xfa_page_count(&parsed, placeholder) {
                    if page <= count {
                        let mut info = placeholder.clone();
                        info.index = page;
                        return Ok(info);
                    }
                }
            }
        }
        Err(EngineError::new(ErrorKind::InvalidInput)
            .with_context("page")
            .with_detail(format!("page {page} not found (1..={})", self.pages.len())))
    }
}

/// How many logical pages a dynamic XFA placeholder resolves to.
fn xfa_page_count(
    document: &torcular_syntax::lopdf::Document,
    page: &torcular_content::PageInfo,
) -> Option<u32> {
    if !torcular_content::page_is_xfa_fallback(document, page.object_id) {
        return None;
    }
    let form = torcular_xfa::XfaForm::from_document(document).ok().flatten()?;
    torcular_xfa::layout::page_count(&form).ok()
}