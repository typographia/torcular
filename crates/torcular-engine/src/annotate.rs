//! Annotation creation, editing and deletion through the shared JSON spec.

use torcular_syntax::{EngineError, ErrorKind};

use crate::Document;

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
}