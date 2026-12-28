//! Annotation creation, editing and deletion through the shared JSON spec.

use torcular_syntax::{EngineError, ErrorKind};
use torcular_write::pages::PageSelection;

use crate::{Document, SaveMode};

impl Document {
    /// Applies an annotation spec (creations, edits, deletes) and returns the
    /// saved bytes.  The schema lives in `torcular_write::annot_spec`.
    pub fn annotate_spec(
        &self,
        spec: &serde_json::Value,
        incremental: bool,
    ) -> Result<Vec<u8>, EngineError> {
        let file = self.file()?;
        torcular_write::annotation::write_with_edit(file, incremental, |document| {
            torcular_write::annot_spec::apply_annotation_spec(document, spec)
        })
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("annotate")
                .with_detail(error.to_string())
        })
    }

    /// Burns every visible annotation appearance into page content and removes
    /// the annotations; widgets also drop their `/AcroForm` field entries.
    /// `pages` is 1-based (`PageSelection::All` flattens every page).  Returns
    /// the saved bytes and the number of flattened appearances; `mode` chooses
    /// full or incremental save.
    pub fn flatten_annotations(
        &self,
        pages: PageSelection,
        mode: SaveMode,
    ) -> Result<(Vec<u8>, usize), EngineError> {
        let page_count = self.page_count() as u32;
        let selected: Vec<u32> = match &pages {
            PageSelection::All => (0..page_count).collect(),
            PageSelection::Indices(indices) => {
                let mut seen = std::collections::BTreeSet::new();
                let mut out = Vec::new();
                for page in indices {
                    if *page == 0 || *page > page_count {
                        return Err(EngineError::new(ErrorKind::InvalidInput)
                            .with_context("flatten_annotations")
                            .with_detail(format!("page {page} is out of range (1..={page_count})")));
                    }
                    if seen.insert(*page) {
                        out.push(*page - 1);
                    }
                }
                out
            }
            PageSelection::Range(start, end) => {
                if page_count == 0 || start > end {
                    Vec::new()
                } else {
                    let first = (*start).max(1);
                    let last = (*end).min(page_count);
                    if first > last {
                        Vec::new()
                    } else {
                        (first - 1..=last - 1).collect()
                    }
                }
            }
        };
        let file = self.file()?;
        let mut flattened = 0usize;
        let bytes = torcular_write::annotation::write_with_edit(
            file,
            mode == SaveMode::Incremental,
            |document| {
                flattened = torcular_write::formfill::flatten_annotations_in_pages(
                    document, &selected,
                )?;
                Ok(())
            },
        )
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("flatten_annotations")
                .with_detail(error.to_string())
        })?;
        Ok((bytes, flattened))
    }
}