//! One host-facing API over the torcular crates (ARCH-TODO A2).
//!
//! A host used to wire `torcular-syntax`, `-content`, `-layout`, `-render` and
//! `-write` itself, so every capability had to be added twice (CLI and wasm)
//! and fixed twice.  [`Document`] is the single seam: it opens a file, answers
//! queries, applies the edits the writer supports, and saves through the one
//! transaction, with [`torcular_syntax::EngineError`] as the only error type.
//!
//! This is a foundation, not the finished facade: the CLI's read paths
//! (render, text, layout) still call the lower crates directly and move onto
//! [`Document`] as they are touched.

use std::path::Path;

use torcular_content::{document_info, document_metadata, DocumentMetadata, PageInfo};
use torcular_syntax::lopdf::Document as LopdfDocument;
use torcular_syntax::{EngineError, ErrorKind, PdfFile};

pub use torcular_write::edit::SaveMode;
#[cfg(feature = "edit")]
pub use torcular_write::attachments::{Attachment as AttachmentEdit, AttachmentEditReport};
#[cfg(feature = "edit")]
pub use torcular_write::document_edit::{DocumentActionEdit, DocumentScriptEdit};
#[cfg(feature = "edit")]
pub use torcular_write::field_spec::FormEditReport;
#[cfg(feature = "edit")]
pub use torcular_write::metadata::InfoEdits;
#[cfg(feature = "edit")]
pub use torcular_write::optimize::{OptimizeOptions, OptimizeReport};
#[cfg(feature = "edit")]
pub use torcular_write::outline::{OutlineEdit, OutlineEditReport, OutlineEntry};
#[cfg(feature = "edit")]
pub use torcular_write::preflight::{
    PreflightFinding, PreflightProfile, PreflightReport, Severity,
};
#[cfg(feature = "edit")]
pub use torcular_write::protect::{
    CryptoOptions, ProtectOptions, ProtectPermissions, ProtectReport,
};
#[cfg(feature = "edit")]
pub use torcular_write::sanitize::{SanitizeOptions, SanitizeReport};
#[cfg(feature = "edit")]
pub use torcular_write::redact::{RedactionPlan, RedactionRegion, RedactionReport};
#[cfg(feature = "edit")]
pub use torcular_write::sign::ValidationData;
#[cfg(feature = "edit")]
pub use torcular_write::tagging::{AltTextEdit, AltTextReport, AutoTagReport};

#[cfg(feature = "edit")]
mod annotate;
mod edit;
mod render;
#[cfg(feature = "edit")]
mod sign;
mod text;
mod translate;

pub use edit::{OverlayRequest, WriteReport, WriteRequest};
pub use render::{DisplayOptions, DisplayReport, RenderOptions, RenderReport};
#[cfg(feature = "edit")]
pub use sign::SignRequest;
pub use text::{structure_text_page_for, text_page_layout_for, text_page_layout_with_diagnostics};
pub use translate::{
    convert_dual_to_mono, read_association_file, strip_source_pages, strip_text_in_place,
    strip_text_spans_in_place, verify_dual,
};
pub use translate::{
    AnnotationTextEdit, ClonePageStats, DualTranslateReport, DualTranslateRequest, LayoutStrategy,
    OverlayText, StrippedPageStats, TextApplyReport, TextApplyRequest, TextReplacement,
    TranslateMock, TranslateStage, TypesetOptions, VerifyDualReport, WidgetValueEdit,
};

/// How to open a document.
#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    /// User password for an encrypted document.
    pub password: Option<String>,
    /// PEM private key that unwraps a pubsec-encrypted document.
    pub pubsec_pem: Option<String>,
    /// PEM or PKCS#12/PFX key bundle bytes that unwrap a pubsec-encrypted
    /// document.  Takes precedence over `pubsec_pem`.
    pub pubsec_key: Option<Vec<u8>>,
    /// Password for a password-protected PKCS#12 key bundle.
    pub pubsec_key_password: Option<String>,
    /// External recipient key bundle for an id-envelopedData PKCS#12 authSafe.
    pub pubsec_recipient_key: Option<Vec<u8>>,
    /// Password for a password-protected external recipient key bundle.
    pub pubsec_recipient_key_password: Option<String>,
    /// Raw symmetric KEK bytes for KEKRecipientInfo CMS recipients.
    pub pubsec_recipient_kek: Option<Vec<u8>>,
    /// Optional KEK identifier selecting one KEKRecipientInfo entry.
    pub pubsec_recipient_kek_id: Option<Vec<u8>>,
    /// Password for PasswordRecipientInfo CMS recipients.
    pub pubsec_recipient_password: Option<String>,
}

#[cfg(feature = "edit")]
/// One metadata write: `/Info` keys, an optional replacement XMP packet, and
/// whether the packet is regenerated from `/Info` afterwards.
pub struct MetadataEdit<'a> {
    pub info: &'a InfoEdits,
    pub xmp: Option<&'a str>,
    pub sync_xmp: bool,
}
/// An opened document.  Cheap to construct from bytes the host already holds.
pub struct Document {
    /// The whole file, present unless the document was opened lazily.
    file: Option<PdfFile>,
    /// The credentialed parse (user password / pubsec key) `file` was opened
    /// with, so later reads see the decrypted graph instead of re-parsing the
    /// raw bytes without credentials.
    opened: Option<LopdfDocument>,
    /// On-demand object reader for `open_path_lazy`; page-scoped parses only.
    lazy: Option<std::cell::RefCell<torcular_syntax::LazyDocument>>,
    version: String,
    pages: Vec<PageInfo>,
}

impl Document {
    /// Open from bytes.  The page tree is resolved once here, so every later
    /// query is O(pages) without re-parsing.
    pub fn open(bytes: Vec<u8>) -> Result<Self, EngineError> {
        Self::open_with(bytes, &OpenOptions::default())
    }

    /// Open with options (a user password for encrypted documents).
    pub fn open_with(bytes: Vec<u8>, options: &OpenOptions) -> Result<Self, EngineError> {
        let file = PdfFile::from_bytes(bytes);
        let parsed = match unlock_pubsec_file_key(&file, options)? {
            Some(key) => file.document_with_pubsec_key(key).map_err(|error| {
                EngineError::new(ErrorKind::Parse)
                    .with_context("open pubsec")
                    .with_detail(error.to_string())
            })?,
            None => file
                .document_with_password(options.password.as_deref())
                .map_err(|error| {
                    EngineError::new(ErrorKind::Parse)
                        .with_context("open")
                        .with_detail(error.to_string())
                })?,
        };
        let info = document_info(&parsed).map_err(EngineError::from)?;
        Ok(Self {
            file: Some(file),
            opened: Some(parsed),
            lazy: None,
            version: info.version,
            pages: info.pages,
        })
    }

    /// Open a file from disk.
    pub fn open_path(path: impl AsRef<Path>) -> Result<Self, EngineError> {
        let bytes = std::fs::read(path).map_err(EngineError::from)?;
        Self::open(bytes)
    }

    /// Open a file from disk with options.
    pub fn open_path_with(
        path: impl AsRef<Path>,
        options: &OpenOptions,
    ) -> Result<Self, EngineError> {
        let bytes = std::fs::read(path).map_err(EngineError::from)?;
        Self::open_with(bytes, options)
    }

    /// Opens only the file's shell and resolves page objects on demand.
    ///
    /// The result is read-only: writes need the whole file, so `save` and the
    /// edit methods return `Unsupported`.  Reads (`pages`, `page_display_list`,
    /// `metadata`, `outline`, …) work on the shell and the touched pages.
    pub fn open_path_lazy(
        path: impl AsRef<Path>,
        options: &OpenOptions,
    ) -> Result<Self, EngineError> {
        let path = path.as_ref();
        let pubsec_key = if has_pubsec_credentials(options) {
            let bytes = std::fs::read(path).map_err(|error| {
                EngineError::new(ErrorKind::Parse)
                    .with_context("open_lazy")
                    .with_detail(error.to_string())
            })?;
            let file = PdfFile::from_bytes(bytes);
            unlock_pubsec_file_key(&file, options)?
        } else {
            None
        };
        let lazy = match pubsec_key {
            Some(key) => torcular_syntax::LazyDocument::open_file_with_pubsec_key(path, key),
            None => torcular_syntax::LazyDocument::open_file_with_password(
                path,
                options.password.as_deref(),
            ),
        }
        .map_err(|error| {
            EngineError::new(ErrorKind::Parse)
                .with_context("open_lazy")
                .with_detail(error.to_string())
        })?;
        let shell = lazy.shell();
        let version = shell.version.clone();
        let info = document_info(shell).map_err(EngineError::from)?;
        Ok(Self {
            file: None,
            opened: None,
            lazy: Some(std::cell::RefCell::new(lazy)),
            version,
            pages: info.pages,
        })
    }

    /// The parsed object graph (re-parsed on each call).
    ///
    /// Prefer the typed methods; this exists for hosts that run their own
    /// per-page loops over the graph.
    pub fn graph(&self) -> Result<LopdfDocument, EngineError> {
        self.parsed()
    }

    /// The raw bytes as opened (fails for a lazily opened document).
    pub fn bytes(&self) -> Result<&[u8], EngineError> {
        Ok(&self.file()?.bytes)
    }

    /// The header version string, e.g. `"1.7"`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Number of pages in the resolved tree.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// `/Info` merged with the XMP packet (per-key precedence: `/Info` wins).
    pub fn metadata(&self) -> Result<DocumentMetadata, EngineError> {
        let parsed = self.parsed()?;
        Ok(document_metadata(&parsed))
    }

    /// Serialise the document as opened (no edits).
    pub fn save(&self) -> Result<Vec<u8>, EngineError> {
        let parsed = self.parsed()?;
        self.save_graph(parsed, None)
    }

    /// The outline (bookmarks) tree.
    pub fn outline(&self) -> Result<Vec<torcular_content::outline::OutlineItem>, EngineError> {
        let parsed = self.parsed()?;
        torcular_content::document_outlines(&parsed).map_err(|error| {
            EngineError::new(ErrorKind::Parse)
                .with_context("outline")
                .with_detail(error.to_string())
        })
    }

    /// Link annotations across the document.
    pub fn links(&self) -> Result<Vec<torcular_content::Link>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::document_links(&parsed))
    }

    /// `/PageLabels` entries.
    pub fn page_labels(&self) -> Result<Vec<torcular_content::PageLabel>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::document_page_labels(&parsed))
    }

    /// Embedded files (metadata only; the payload is not loaded).
    pub fn attachments(&self) -> Result<Vec<torcular_content::Attachment>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::document_attachments(&parsed))
    }

    /// The tagged-PDF structure tree, or `None` when untagged.
    pub fn structure(
        &self,
    ) -> Result<Option<torcular_content::structure::StructureTree>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::structure::document_structure(&parsed))
    }

    /// Adds a coarse structure tree to an untagged document (one `/Document`
    /// element with one `/P` per page around the page's marked content).
    #[cfg(feature = "edit")]
    pub fn auto_tag(&self, mode: SaveMode) -> Result<(Vec<u8>, AutoTagReport), EngineError> {
        let incremental = mode == SaveMode::Incremental;
        torcular_write::tagging::write_with_auto_tag(self.file()?, incremental).map_err(
            |error| {
                EngineError::new(ErrorKind::Edit)
                    .with_context("auto_tag")
                    .with_detail(error.to_string())
            },
        )
    }

    /// Sets or removes `/Alt` alternative text on structure elements.
    #[cfg(feature = "edit")]
    pub fn set_alt_texts(
        &self,
        edits: &[AltTextEdit],
        mode: SaveMode,
    ) -> Result<(Vec<u8>, AltTextReport), EngineError> {
        let incremental = mode == SaveMode::Incremental;
        torcular_write::tagging::write_with_alt_texts(self.file()?, edits, incremental).map_err(
            |error| {
                EngineError::new(ErrorKind::Edit)
                    .with_context("alt_text")
                    .with_detail(error.to_string())
            },
        )
    }

    /// Document and page `/AA` actions and `/OpenAction` scripts.
    pub fn actions(&self) -> Result<torcular_content::DocumentActions, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::document_actions(&parsed))
    }

    /// Applies document-level catalog `/AA` action edits and saves the file.
    #[cfg(feature = "edit")]
    pub fn edit_document_actions(
        &self,
        edits: &[DocumentActionEdit],
        incremental: bool,
    ) -> Result<Vec<u8>, EngineError> {
        torcular_write::document_edit::write_with_document_actions(
            self.file()?,
            edits,
            incremental,
        )
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("document_actions")
                .with_detail(error.to_string())
        })
    }

    /// Applies document-level `/Names /JavaScript` script edits and saves.
    #[cfg(feature = "edit")]
    pub fn edit_document_scripts(
        &self,
        edits: &[DocumentScriptEdit],
        incremental: bool,
    ) -> Result<Vec<u8>, EngineError> {
        torcular_write::document_edit::write_with_document_scripts(
            self.file()?,
            edits,
            incremental,
        )
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("document_scripts")
                .with_detail(error.to_string())
        })
    }

    /// The XFA form packets, or `None` when the document has no `/XFA`.
    pub fn xfa_form(&self) -> Result<Option<torcular_xfa::XfaForm>, EngineError> {
        let parsed = self.parsed()?;
        torcular_xfa::XfaForm::from_document(&parsed).map_err(|error| {
            EngineError::new(ErrorKind::Parse)
                .with_context("xfa")
                .with_detail(error.to_string())
        })
    }

    /// AcroForm fields (values, flags and widget geometry).
    pub fn form_fields(&self) -> Result<Vec<torcular_content::FormField>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::document_form_fields(&parsed))
    }
    /// The decoded payload of an embedded file, or `None` when it has no stream
    /// or the stream cannot be decoded.
    pub fn attachment_payload(
        &self,
        attachment: &torcular_content::Attachment,
    ) -> Result<Option<Vec<u8>>, EngineError> {
        let Some(stream_id) = attachment.stream else {
            return Ok(None);
        };
        let parsed = self.parsed()?;
        let Ok(stream) = parsed
            .get_object(stream_id)
            .and_then(torcular_syntax::lopdf::Object::as_stream)
        else {
            return Ok(None);
        };
        Ok(stream.get_plain_content().ok())
    }
    /// Signature fields in document order, with their verification state.
    pub fn signatures(&self) -> Result<Vec<torcular_content::SignatureField>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::document_signatures(&parsed))
    }

    /// The form field values and supported annotations as an XFDF document.
    /// `<annots>` is omitted when the document has no supported annotations,
    /// so field-only documents keep the field-only output.
    #[cfg(feature = "edit")]
    pub fn export_xfdf(&self) -> Result<String, EngineError> {
        let parsed = self.parsed()?;
        let fields = torcular_content::document_form_fields(&parsed);
        let annotations = torcular_content::document_annotations(&parsed);
        Ok(torcular_write::xfdf::export_document(&fields, &annotations))
    }

    /// Fill form fields and apply supported annotations from an XFDF
    /// document in one saved revision; returns the saved bytes and the number
    /// of field values applied.  Unknown field names are ignored.
    #[cfg(feature = "edit")]
    pub fn import_xfdf(
        &self,
        xml: &str,
        flatten: bool,
        incremental: bool,
    ) -> Result<(Vec<u8>, usize), EngineError> {
        let parsed = torcular_write::xfdf::parse_document(xml).map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("xfdf")
                .with_detail(error)
        })?;
        let (bytes, applied) =
            torcular_write::xfdf::write_with_xfdf(self.file()?, &parsed, flatten, incremental)
                .map_err(|error| {
                    EngineError::new(ErrorKind::Edit)
                        .with_context("xfdf")
                        .with_detail(error.to_string())
                })?;
        Ok((bytes, applied))
    }

    /// Fill form fields and return the saved bytes.
    #[cfg(feature = "edit")]
    pub fn fill_forms(
        &self,
        values: &[torcular_write::formfill::FieldValue],
        flatten: bool,
        incremental: bool,
    ) -> Result<Vec<u8>, EngineError> {
        torcular_write::formfill::write_with_filled_form(self.file()?, values, flatten, incremental)
            .map_err(|error| {
                EngineError::new(ErrorKind::Edit)
                    .with_context("fill_forms")
                    .with_detail(error.to_string())
            })
    }

    /// Applies a JSON form-field edit spec (`fields` mutations + `values`)
    /// and returns the saved bytes plus counts.  `flatten` bakes the fields
    /// into page content.
    #[cfg(feature = "edit")]
    pub fn edit_form_spec(
        &self,
        spec: &serde_json::Value,
        flatten: bool,
        incremental: bool,
    ) -> Result<(Vec<u8>, FormEditReport), EngineError> {
        torcular_write::field_spec::write_with_form_spec(self.file()?, spec, flatten, incremental)
            .map_err(|error| {
                EngineError::new(ErrorKind::Edit)
                    .with_context("edit_form_spec")
                    .with_detail(error.to_string())
            })
    }

    /// Regenerate rich-text widget appearances and return the saved bytes.
    #[cfg(feature = "edit")]
    pub fn refresh_form_appearances(&self, incremental: bool) -> Result<Vec<u8>, EngineError> {
        torcular_write::annotation::write_with_edit(self.file()?, incremental, |document| {
            torcular_write::annotation::refresh_rich_text_appearances(document).map(|_| ())
        })
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("refresh_appearances")
                .with_detail(error.to_string())
        })
    }
    /// The canonical content manifest (file hash, per-page hashes, root).
    pub fn manifest(&self) -> Result<torcular_content::manifest::Manifest, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::manifest::document_manifest(
            &parsed,
            self.bytes()?,
        ))
    }

    /// Verifies repeated RFC 3161 document timestamps and their chain order.
    pub fn archive_timestamp_chain(
        &self,
        trust: &dyn torcular_content::SignatureTrustProvider,
    ) -> Result<torcular_content::ArchiveTimestampChain, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::archive_timestamp_chain(
            &parsed,
            self.bytes()?,
            trust,
        ))
    }

    /// Validation data embedded under the catalog `/DSS` (certificates,
    /// OCSP responses and CRLs, including VRI entries).
    pub fn dss_validation_data(&self) -> Result<torcular_content::DssData, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::document_dss(&parsed))
    }

    /// The accessibility report, or `None` when the document is not tagged.
    pub fn a11y(&self) -> Result<Option<torcular_content::a11y::A11yReport>, EngineError> {
        let parsed = self.parsed()?;
        Ok(torcular_content::a11y::accessibility_report(&parsed))
    }

    /// Faux-redaction audit: opaque covers over extractable text and
    /// unapplied `/Redact` annotations.  Fails closed on unreadable content.
    pub fn audit_redactions(
        &self,
    ) -> Result<Vec<torcular_content::audit::RedactionFinding>, EngineError> {
        let parsed = self.parsed()?;
        torcular_content::audit::audit_redactions(&parsed).map_err(|error| {
            EngineError::new(ErrorKind::Render)
                .with_context("audit_redactions")
                .with_detail(error.to_string())
        })
    }
    // ------------------------------------------------------------- page ops

    /// Remove 1-based pages.
    #[cfg(feature = "edit")]
    pub fn remove_pages(&self, pages: &[u32], mode: SaveMode) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        torcular_write::pages::remove_pages(&mut parsed, pages)?;
        self.save_graph(parsed, base)
    }

    /// Move pages (1-based list) to a 1-based destination index.
    #[cfg(feature = "edit")]
    pub fn move_pages(
        &self,
        from: &[u32],
        to: u32,
        mode: SaveMode,
    ) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        torcular_write::pages::move_pages(&mut parsed, PageSelection::Indices(from.to_vec()), to)?;
        self.save_graph(parsed, base)
    }

    /// Rotate pages by `rotation` degrees (accumulates onto `/Rotate`).
    #[cfg(feature = "edit")]
    pub fn rotate_pages(
        &self,
        pages: &[u32],
        rotation: i32,
        mode: SaveMode,
    ) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        for page in pages {
            torcular_write::pages::rotate_page(&mut parsed, *page, rotation)?;
        }
        self.save_graph(parsed, base)
    }

    /// Inserts a blank page before the 0-based `before` position (`-1`
    /// appends), returning the saved bytes and the new page's 1-based number.
    #[cfg(feature = "edit")]
    pub fn insert_blank_page(
        &self,
        before: i32,
        width: f64,
        height: f64,
        mode: SaveMode,
    ) -> Result<(Vec<u8>, u32), EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        let page = torcular_write::pages::insert_blank_page(&mut parsed, before, width, height)?;
        let bytes = self.save_graph(parsed, base)?;
        Ok((bytes, page))
    }

    /// Appends pages from `source` and returns the saved bytes plus the new
    /// 1-based page numbers in this document.
    #[cfg(feature = "edit")]
    pub fn import_pages(
        &self,
        source: &Document,
        pages: PageSelection,
        mode: SaveMode,
    ) -> Result<(Vec<u8>, Vec<u32>), EngineError> {
        let source_graph = source.parsed()?;
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        let imported = torcular_write::pages::import_pages(&mut parsed, &source_graph, pages)?;
        let bytes = self.save_graph(parsed, base)?;
        Ok((bytes, imported))
    }

    /// Replaces `/PageLabels` with explicit per-page labels; an empty list
    /// removes the tree.
    #[cfg(feature = "edit")]
    pub fn set_page_labels(
        &self,
        labels: &[String],
        mode: SaveMode,
    ) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        torcular_write::pages::set_page_labels(&mut parsed, labels)?;
        self.save_graph(parsed, base)
    }

    /// Sets a page's `/Tabs` order (`R`, `C`, `S`, or the long names).
    #[cfg(feature = "edit")]
    pub fn set_page_tab_order(
        &self,
        page: u32,
        order: &str,
        mode: SaveMode,
    ) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        torcular_write::pages::set_page_tab_order(&mut parsed, page, order)?;
        self.save_graph(parsed, base)
    }

    /// Sets or removes a page `/AA` JavaScript action (`open`/`close`).
    #[cfg(feature = "edit")]
    pub fn set_page_action(
        &self,
        page: u32,
        trigger: &str,
        script: &str,
        remove: bool,
        mode: SaveMode,
    ) -> Result<Vec<u8>, EngineError> {
        let index = page.checked_sub(1).ok_or_else(|| {
            EngineError::new(ErrorKind::Edit)
                .with_context("page_action")
                .with_detail("page must be 1-based")
        })?;
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        torcular_write::pages::set_page_action(&mut parsed, index, trigger, script, remove)?;
        self.save_graph(parsed, base)
    }

    /// Sets or removes `/Trans`/`/Dur` over the zero-based inclusive range.
    #[cfg(feature = "edit")]
    #[allow(clippy::too_many_arguments)]
    pub fn set_page_transitions(
        &self,
        start: u32,
        end: u32,
        remove: bool,
        duration: f64,
        transition: &str,
        trans_duration: f64,
        mode: SaveMode,
    ) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        torcular_write::pages::set_page_transitions(
            &mut parsed,
            start,
            end,
            remove,
            duration,
            transition,
            trans_duration,
        )?;
        self.save_graph(parsed, base)
    }

    /// Sets one page box (`media`, `crop`, `trim`, `bleed`, `art`; the long
    /// `*Box` names are also accepted) on the zero-based inclusive page range.
    #[cfg(feature = "edit")]
    pub fn set_page_box(
        &self,
        box_name: &str,
        start: u32,
        end: u32,
        rect: [f64; 4],
        mode: SaveMode,
    ) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = (mode == SaveMode::Incremental).then(|| parsed.clone());
        torcular_write::pages::set_page_box(&mut parsed, box_name, start, end, rect)?;
        self.save_graph(parsed, base)
    }

    /// Extract 1-based pages into a new document.
    #[cfg(feature = "edit")]
    pub fn extract_pages(&self, pages: &[u32]) -> Result<Vec<u8>, EngineError> {
        let parsed = self.parsed()?;
        torcular_write::pages::extract_pages(&parsed, pages).map_err(EngineError::from)
    }

    /// Concatenate documents in order.
    #[cfg(feature = "edit")]
    pub fn merge(documents: &[Document]) -> Result<Vec<u8>, EngineError> {
        let mut parsed = Vec::with_capacity(documents.len());
        for document in documents {
            parsed.push(document.parsed()?);
        }
        torcular_write::pages::merge(&parsed).map_err(EngineError::from)
    }

    // ---------------------------------------------------------------- edits
    /// Update `/Info`, optionally replace the XMP packet, optionally resync it.
    #[cfg(feature = "edit")]
    pub fn apply_metadata(&self, edit: &MetadataEdit<'_>) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        let base = parsed.clone();
        torcular_write::metadata::set_document_info(&mut parsed, edit.info)?;
        if let Some(packet) = edit.xmp {
            torcular_write::metadata::set_xmp_packet(&mut parsed, packet)?;
        }
        if edit.sync_xmp {
            torcular_write::metadata::sync_xmp_from_info(&mut parsed)?;
        }
        self.save_graph(parsed, Some(base))
    }

    /// Update `/Info` and keep the XMP packet in sync.
    #[cfg(feature = "edit")]
    pub fn set_metadata(&self, edits: &InfoEdits) -> Result<Vec<u8>, EngineError> {
        let mut parsed = self.parsed()?;
        // Snapshot before the mutation: the incremental revision is the diff
        // between this base and the edited graph.
        let base = parsed.clone();
        torcular_write::metadata::set_document_info(&mut parsed, edits)?;
        torcular_write::metadata::sync_xmp_from_info(&mut parsed)?;
        self.save_graph(parsed, Some(base))
    }

    /// Image XObjects on a page, decoded through the caller's rasteriser (the
    /// same `ImageRasterizer` the renderer implements), so the engine does not
    /// depend on `torcular-render`.
    pub fn page_images(
        &self,
        page: u32,
        rasterizer: &dyn torcular_display::ImageRasterizer,
    ) -> Result<Vec<torcular_content::images::ExtractedImage>, EngineError> {
        let parsed = self.parsed()?;
        torcular_content::images::page_images(&parsed, page, rasterizer).map_err(EngineError::from)
    }
    /// The outline tree with item object ids so a host can address edits.
    #[cfg(feature = "edit")]
    pub fn outline_entries(&self) -> Result<Vec<OutlineEntry>, EngineError> {
        let parsed = self.parsed()?;
        torcular_write::outline::outline_entries(&parsed)
            .map_err(|error| EngineError::from(error).with_context("outline"))
    }

    /// Applies outline/bookmark edits and returns the saved bytes plus counts.
    #[cfg(feature = "edit")]
    pub fn edit_outline(
        &self,
        edits: &[OutlineEdit],
        incremental: bool,
    ) -> Result<(Vec<u8>, OutlineEditReport), EngineError> {
        let file = self.file()?;
        let mut report = None;
        let bytes = torcular_write::annotation::write_with_edit(file, incremental, |document| {
            let result = torcular_write::outline::apply_outline_edits(document, edits)
                .map_err(|error| error.to_string())?;
            report = Some(result);
            Ok(())
        })
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("outline")
                .with_detail(error.to_string())
        })?;
        Ok((bytes, report.unwrap_or_default()))
    }

    /// Removes named attachments then adds/replaces the supplied ones and
    /// returns the saved bytes plus counts.  Removing and adding the same name
    /// in one call replaces it.
    #[cfg(feature = "edit")]
    pub fn edit_attachments(
        &self,
        remove: &[String],
        add: &[AttachmentEdit],
        incremental: bool,
    ) -> Result<(Vec<u8>, AttachmentEditReport), EngineError> {
        let file = self.file()?;
        let mut report = None;
        let bytes = torcular_write::annotation::write_with_edit(file, incremental, |document| {
            let result = torcular_write::attachments::apply_attachment_edits(document, remove, add)
                .map_err(|error| error.to_string())?;
            report = Some(result);
            Ok(())
        })
        .map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("attachments")
                .with_detail(error.to_string())
        })?;
        Ok((bytes, report.unwrap_or_default()))
    }

    /// Runs the PDF/A-lite preflight or structural audit over the opened
    /// bytes.  The document is not modified.
    #[cfg(feature = "edit")]
    pub fn preflight(
        &self,
        profile: PreflightProfile,
    ) -> Result<PreflightReport, EngineError> {
        torcular_write::preflight::preflight(self.file()?, profile)
            .map_err(|error| EngineError::from(error).with_context("preflight"))
    }

    /// Rewrites and compacts the document (full rewrite; optional garbage
    /// collection, stream deduplication, compression and object streams).
    /// Never returns bytes larger than the input unless
    /// `keep_original_if_larger` is disabled.
    #[cfg(feature = "edit")]
    pub fn optimize(
        &self,
        options: &OptimizeOptions,
    ) -> Result<(Vec<u8>, OptimizeReport), EngineError> {
        torcular_write::optimize::optimize(self.file()?, options)
            .map_err(|error| EngineError::from(error).with_context("optimize"))
    }

    /// Encrypts the document with the PDF 2.0 Standard handler (AES-256).
    /// Encrypted input opened with a password/key is decrypted through the
    /// opened graph and re-protected with the supplied options.
    #[cfg(feature = "edit")]
    pub fn protect(
        &self,
        options: &ProtectOptions,
    ) -> Result<(Vec<u8>, ProtectReport), EngineError> {
        let result = if self
            .file()
            .ok()
            .and_then(|file| file.was_encrypted().ok())
            .unwrap_or(false)
        {
            torcular_write::protect::protect_document(
                self.graph()?,
                self.bytes()?.len(),
                options,
            )
        } else {
            torcular_write::protect::protect(self.file()?, options)
        };
        result.map_err(|error| {
            EngineError::new(ErrorKind::Edit)
                .with_context("protect")
                .with_detail(error.to_string())
        })
    }

    /// Removes metadata and optional hidden data (embedded files, XFA,
    /// JavaScript, annotations) and returns the rewritten bytes plus a report.
    #[cfg(feature = "edit")]
    pub fn sanitize(
        &self,
        options: &SanitizeOptions,
    ) -> Result<(Vec<u8>, SanitizeReport), EngineError> {
        self.sanitize_with(options, &CryptoOptions::default())
    }

    /// Sanitize with explicit decrypt/re-encrypt settings for protected input.
    #[cfg(feature = "edit")]
    pub fn sanitize_with(
        &self,
        options: &SanitizeOptions,
        crypto: &CryptoOptions,
    ) -> Result<(Vec<u8>, SanitizeReport), EngineError> {
        torcular_write::sanitize::sanitize_with(self.file()?, options, crypto)
            .map_err(|error| EngineError::from(error).with_context("sanitize"))
    }

    /// Apply redaction; the report says what was removed.
    #[cfg(feature = "edit")]
    pub fn redact(&self, plan: &RedactionPlan) -> Result<(Vec<u8>, RedactionReport), EngineError> {
        self.redact_with(plan, &CryptoOptions::default())
    }

    /// Apply redaction with explicit decrypt/re-encrypt settings for protected
    /// input.
    #[cfg(feature = "edit")]
    pub fn redact_with(
        &self,
        plan: &RedactionPlan,
        crypto: &CryptoOptions,
    ) -> Result<(Vec<u8>, RedactionReport), EngineError> {
        torcular_write::redact::apply_redactions_with(self.bytes()?, plan, crypto)
            .map_err(EngineError::from)
    }

    // -------------------------------------------------------------- private

    /// A document scope holding one page's objects (lazy) or the whole graph.
    pub fn page_document(&self, page: u32) -> Result<LopdfDocument, EngineError> {
        match (&self.file, &self.lazy) {
            (Some(_), _) => self.parsed(),
            (None, Some(lazy)) => {
                let id = self.page_id(page)?;
                lazy.borrow_mut().page_document(id).map_err(|error| {
                    EngineError::new(ErrorKind::Parse)
                        .with_context("page_document")
                        .with_detail(error.to_string())
                })
            }
            (None, None) => Err(EngineError::new(ErrorKind::Parse).with_context("page_document")),
        }
    }

    /// Like [`Self::page_document`], keeping the structure tree when lazy.
    pub fn page_document_with_structure(&self, page: u32) -> Result<LopdfDocument, EngineError> {
        match (&self.file, &self.lazy) {
            (Some(_), _) => self.page_document(page),
            (None, Some(lazy)) => {
                let id = self.page_id(page)?;
                lazy.borrow_mut()
                    .page_document_with_structure(id)
                    .map_err(|error| {
                        EngineError::new(ErrorKind::Parse)
                            .with_context("page_document_with_structure")
                            .with_detail(error.to_string())
                    })
            }
            (None, None) => {
                Err(EngineError::new(ErrorKind::Parse).with_context("page_document_with_structure"))
            }
        }
    }

    /// A catalog-scoped view (lazy: shell plus the requested catalog keys).
    ///
    /// `keys` names catalog entries to load eagerly (e.g. `b"Metadata"`,
    /// `b"PageLabels"`); an eager document ignores them and returns the graph.
    pub fn catalog_document(&self, keys: &[&[u8]]) -> Result<LopdfDocument, EngineError> {
        match (&self.file, &self.lazy) {
            (Some(_), _) => self.parsed(),
            (None, Some(lazy)) => lazy.borrow_mut().catalog_document(keys).map_err(|error| {
                EngineError::new(ErrorKind::Parse)
                    .with_context("catalog_document")
                    .with_detail(error.to_string())
            }),
            (None, None) => {
                Err(EngineError::new(ErrorKind::Parse).with_context("catalog_document"))
            }
        }
    }

    /// Drops per-page caches a lazily opened document keeps.
    pub fn clear_page_caches(&self) {
        if let Some(lazy) = &self.lazy {
            lazy.borrow_mut().clear_page_caches();
        }
    }

    fn page_id(&self, page: u32) -> Result<torcular_syntax::ObjectId, EngineError> {
        self.pages
            .iter()
            .find(|candidate| candidate.index == page)
            .map(|info| info.object_id)
            .ok_or_else(|| {
                EngineError::new(ErrorKind::InvalidInput)
                    .with_context("page")
                    .with_detail(format!("page {page} not found (1..={})", self.pages.len()))
            })
    }

    fn file(&self) -> Result<&PdfFile, EngineError> {
        self.file.as_ref().ok_or_else(|| {
            EngineError::new(ErrorKind::Unsupported)
                .with_context("document")
                .with_detail("opened lazily: saving and editing need the whole file")
        })
    }

    fn parsed(&self) -> Result<LopdfDocument, EngineError> {
        if let Some(opened) = &self.opened {
            return Ok(opened.clone());
        }
        match &self.file {
            Some(file) => file.document().map_err(|error| {
                EngineError::new(ErrorKind::Parse)
                    .with_context("parse")
                    .with_detail(error.to_string())
            }),
            None => Ok(self
                .lazy
                .as_ref()
                .expect("lazy document has a reader")
                .borrow()
                .shell()
                .clone()),
        }
    }

    /// The document scope for one page: the whole graph, or just that page's
    /// objects when opened lazily.
    pub(crate) fn page_scope(&self, page: &PageInfo) -> Result<LopdfDocument, EngineError> {
        match (&self.opened, &self.lazy) {
            (Some(opened), _) => Ok(opened.clone()),
            (None, Some(lazy)) => {
                lazy.borrow_mut()
                    .page_document(page.object_id)
                    .map_err(|error| {
                        EngineError::new(ErrorKind::Parse)
                            .with_context("page_scope")
                            .with_detail(error.to_string())
                    })
            }
            (None, None) => Err(EngineError::new(ErrorKind::Parse).with_context("page_scope")),
        }
    }

    /// The one save path: the writer's transaction owns the mode decision.
    ///
    /// `base` is the graph as it was *before* the mutation; `None` means a full
    /// rewrite.  Passing a base cloned after the mutation would append an empty
    /// revision, which is why every caller snapshots first.
    fn save_graph(
        &self,
        parsed: LopdfDocument,
        base: Option<LopdfDocument>,
    ) -> Result<Vec<u8>, EngineError> {
        torcular_write::edit::EditTransaction::save_document(parsed, self.file()?, base)
            .map_err(EngineError::from)
    }
}

/// Unwraps the PubSec file-encryption key from the supplied PEM/PFX bundle,
/// returning `None` when no PubSec option was given.  Both eager and lazy
/// opens share this so their credential handling cannot drift.
fn has_pubsec_credentials(options: &OpenOptions) -> bool {
    options.pubsec_key.is_some()
        || options.pubsec_pem.is_some()
        || options.pubsec_recipient_kek.is_some()
        || options.pubsec_recipient_password.is_some()
}

fn unlock_pubsec_file_key(
    file: &PdfFile,
    options: &OpenOptions,
) -> Result<Option<Vec<u8>>, EngineError> {
    let bundle = options
        .pubsec_key
        .as_deref()
        .or(options.pubsec_pem.as_deref().map(str::as_bytes));
    let unlocked = if let Some(bundle) = bundle {
        match options.pubsec_recipient_key.as_deref() {
            Some(recipient_key) => {
                torcular_content::pubsec::PubSecRecipient::from_bundle_with_password(
                    recipient_key,
                    options.pubsec_recipient_key_password.as_deref(),
                )
                .and_then(|recipient| {
                    torcular_content::pubsec::unlock_pubsec_with_recipient(
                        file,
                        bundle,
                        options.pubsec_key_password.as_deref(),
                        &recipient,
                    )
                })
            }
            None => torcular_content::pubsec::unlock_pubsec_with_password(
                file,
                bundle,
                options.pubsec_key_password.as_deref(),
            ),
        }
    } else if let Some(kek) = options.pubsec_recipient_kek.as_deref() {
        torcular_content::pubsec::unlock_pubsec_with_kek_id(
            file,
            kek,
            options.pubsec_recipient_kek_id.as_deref(),
        )
    } else if let Some(password) = options.pubsec_recipient_password.as_deref() {
        torcular_content::pubsec::unlock_pubsec_with_password_recipient(file, password)
    } else {
        return Ok(None);
    };
    unlocked.map(Some).map_err(|error| {
        EngineError::new(ErrorKind::Encryption)
            .with_context("open pubsec")
            .with_detail(error)
    })
}

#[cfg(feature = "edit")]
pub use torcular_write::pages::PageSelection;

#[cfg(feature = "edit")]
#[test]
fn annotate_spec_creates_edits_and_deletes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../torcular-content/tests/fixtures/a11y_160f.pdf");
    let document = Document::open_path(root).expect("open fixture");
    let create = serde_json::json!({
        "annotations": [{
            "type": "text",
            "page": 1,
            "rect": [40.0, 40.0, 90.0, 70.0],
            "contents": "first note"
        }]
    });
    let bytes = document.annotate_spec(&create, false).expect("create");
    let created = Document::open(bytes).expect("reopen created");
    let annotations = torcular_content::document_annotations(&created.graph().expect("graph"));
    let note = annotations
        .iter()
        .find(|annotation| annotation.contents.as_deref() == Some("first note"))
        .expect("created note");
    let id = note.id.expect("object id");

    let edit = serde_json::json!({
        "edits": [{
            "id": [id.0, id.1],
            "contents": "edited note",
            "color": [1.0, 0.0, 0.0],
            "opacity": 0.5,
            "width": 2.0
        }]
    });
    let bytes = created.annotate_spec(&edit, false).expect("edit");
    let edited = Document::open(bytes).expect("reopen edited");
    let annotations = torcular_content::document_annotations(&edited.graph().expect("graph"));
    assert!(annotations
        .iter()
        .any(|annotation| annotation.contents.as_deref() == Some("edited note")));

    let delete = serde_json::json!({ "deletes": [[id.0, id.1]] });
    let bytes = edited.annotate_spec(&delete, false).expect("delete");
    let deleted = Document::open(bytes).expect("reopen deleted");
    let annotations = torcular_content::document_annotations(&deleted.graph().expect("graph"));
    assert!(!annotations
        .iter()
        .any(|annotation| annotation.id == Some(id)));
}

#[test]
fn open_with_pubsec_key_keeps_the_decrypted_graph() {
    // The credentialed parse must survive: re-parsing the raw bytes without
    // the key would hand the readers an empty/undecryptable graph.
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../torcular-content/tests/fixtures/pubsec");
    let bytes = std::fs::read(root.join("pubsec_s5_compliant.pdf")).expect("fixture");
    let pem = std::fs::read_to_string(root.join("recipient.pem")).expect("key");
    let document = Document::open_with(
        bytes.clone(),
        &OpenOptions {
            pubsec_pem: Some(pem),
            ..OpenOptions::default()
        },
    )
    .expect("open pubsec");
    let graph = document.graph().expect("graph");
    assert!(!graph.is_encrypted(), "the opened graph must be decrypted");
    assert_eq!(document.page_count(), 1);

    let pfx = std::fs::read(root.join("recipient-modern.pfx")).expect("pfx");
    let document = Document::open_with(
        bytes,
        &OpenOptions {
            pubsec_key: Some(pfx),
            pubsec_key_password: Some("testpass".to_string()),
            ..OpenOptions::default()
        },
    )
    .expect("open pubsec with PKCS#12");
    assert!(!document.graph().expect("graph").is_encrypted());
    assert_eq!(document.page_count(), 1);
}

#[test]
fn open_with_pubsec_kek_and_password_recipient() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../torcular-content/tests/fixtures/pubsec");
    let kek = std::fs::read(root.join("recipient-kek-aes256.key")).expect("kek");
    let kek_bytes = std::fs::read(root.join("pubsec_s5_kek.pdf")).expect("fixture");
    let options = OpenOptions {
        pubsec_recipient_kek: Some(kek),
        ..OpenOptions::default()
    };
    let document = Document::open_with(kek_bytes.clone(), &options).expect("open kek pubsec");
    assert!(!document.graph().expect("graph").is_encrypted());
    assert_eq!(document.page_count(), 1);
    let lazy = Document::open_path_lazy(root.join("pubsec_s5_kek.pdf"), &options)
        .expect("lazy kek pubsec");
    assert_eq!(lazy.page_count(), 1);
    let by_id = OpenOptions {
        pubsec_recipient_kek: options.pubsec_recipient_kek.clone(),
        pubsec_recipient_kek_id: Some(vec![0, 1]),
        ..OpenOptions::default()
    };
    let keyed = Document::open_path_lazy(root.join("pubsec_s5_kek.pdf"), &by_id)
        .expect("lazy kek pubsec by id");
    assert_eq!(keyed.page_count(), 1);
    let wrong_id = OpenOptions {
        pubsec_recipient_kek: options.pubsec_recipient_kek.clone(),
        pubsec_recipient_kek_id: Some(vec![0, 2]),
        ..OpenOptions::default()
    };
    let error = match Document::open_with(kek_bytes, &wrong_id) {
        Ok(_) => panic!("wrong KEK identifier must not open the document"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("KEK identifier"), "{error}");

    let pwri_path = root.join("pubsec_s5_pwri.pdf");
    let pwri_bytes = std::fs::read(&pwri_path).expect("fixture");
    let options = OpenOptions {
        pubsec_recipient_password: Some("recipient-secret".to_string()),
        ..OpenOptions::default()
    };
    let document = Document::open_with(pwri_bytes, &options).expect("open pwri pubsec");
    assert!(!document.graph().expect("graph").is_encrypted());
    assert_eq!(document.page_count(), 1);
    let lazy = Document::open_path_lazy(&pwri_path, &options).expect("lazy pwri pubsec");
    assert_eq!(lazy.page_count(), 1);

    let wrong = "wrong-engine-recipient-password";
    let error = match Document::open_with(
        std::fs::read(&pwri_path).expect("fixture"),
        &OpenOptions {
            pubsec_recipient_password: Some(wrong.to_string()),
            ..OpenOptions::default()
        },
    ) {
        Ok(_) => panic!("wrong password must not open the document"),
        Err(error) => error,
    };
    assert!(!error.to_string().contains(wrong), "{error}");

    let compliant = std::fs::read(root.join("pubsec_s5_compliant.pdf")).expect("fixture");
    let pem = std::fs::read(root.join("recipient.pem")).expect("pem");
    let document = Document::open_with(
        compliant,
        &OpenOptions {
            pubsec_key: Some(pem),
            pubsec_recipient_kek: Some(vec![0; 32]),
            pubsec_recipient_password: Some(wrong.to_string()),
            ..OpenOptions::default()
        },
    )
    .expect("bundle keeps precedence over recipient options");
    assert_eq!(document.page_count(), 1);
}

#[test]
fn open_path_lazy_unwraps_pubsec_key() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../torcular-content/tests/fixtures/pubsec");
    let path = root.join("pubsec_s5_compliant.pdf");
    let pem = std::fs::read_to_string(root.join("recipient.pem")).expect("key");
    let options = OpenOptions {
        pubsec_pem: Some(pem),
        ..OpenOptions::default()
    };
    let eager = Document::open_path_with(&path, &options).expect("eager pubsec");
    let lazy = Document::open_path_lazy(&path, &options).expect("lazy pubsec");
    assert_eq!(lazy.page_count(), eager.page_count());
    let lazy_page = lazy.page_document(1).expect("lazy page");
    let eager_page = eager.page_document(1).expect("eager page");
    assert_eq!(
        torcular_content::document_info(&lazy_page).unwrap().pages,
        torcular_content::document_info(&eager_page).unwrap().pages
    );

    let pfx = std::fs::read(root.join("recipient-modern.pfx")).expect("pfx");
    let pfx_options = OpenOptions {
        pubsec_key: Some(pfx),
        pubsec_key_password: Some("testpass".to_string()),
        ..OpenOptions::default()
    };
    let lazy_pfx = Document::open_path_lazy(&path, &pfx_options).expect("lazy pubsec pfx");
    assert_eq!(lazy_pfx.page_count(), 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use torcular_syntax::lopdf::{dictionary, Object, Stream};

    fn two_page_pdf() -> Vec<u8> {
        let mut document = LopdfDocument::new();
        let pages_id = document.new_object_id();
        let mut kids = Vec::new();
        for _ in 0..2 {
            let content = document.add_object(Stream::new(dictionary! {}, b"".to_vec()));
            let page = document.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
                "Contents" => content,
            });
            kids.push(Object::Reference(page));
        }
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => 2,
            }),
        );
        let catalog = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        document.trailer.set("Root", catalog);
        let info =
            document.add_object(dictionary! { "Title" => Object::string_literal("Original") });
        document.trailer.set("Info", info);
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("writes");
        bytes
    }

    #[cfg(feature = "edit")]
    fn form_pdf() -> Vec<u8> {
        let mut document = LopdfDocument::new();
        let pages_id = document.new_object_id();
        let field = document.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "FT" => "Tx",
            "T" => Object::string_literal("note"),
            "V" => Object::string_literal("old"),
            "Rect" => vec![10.into(), 10.into(), 110.into(), 30.into()],
            "P" => Object::Reference(pages_id),
        });
        let content = document.add_object(Stream::new(dictionary! {}, Vec::new()));
        let page = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => Object::Reference(content),
            "Annots" => vec![Object::Reference(field)],
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![Object::Reference(page)],
                "Count" => 1,
            }),
        );
        let acro = document.add_object(dictionary! {
            "Fields" => vec![Object::Reference(field)],
            "DA" => Object::string_literal("/Helv 12 Tf 0 g"),
        });
        let catalog = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
            "AcroForm" => Object::Reference(acro),
        });
        document.trailer.set("Root", Object::Reference(catalog));
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("writes");
        bytes
    }

    #[test]
    fn opens_and_reports_pages_and_metadata() {
        let document = Document::open(two_page_pdf()).expect("opens");
        assert_eq!(document.page_count(), 2);
        assert_eq!(
            document.metadata().unwrap().title.as_deref(),
            Some("Original")
        );
        assert!(document.save().unwrap().starts_with(b"%PDF"));
    }

    #[cfg(feature = "edit")]
    #[test]
    fn page_ops_and_metadata_round_trip() {
        let document = Document::open(two_page_pdf()).expect("opens");
        let removed = document
            .remove_pages(&[2], SaveMode::Full)
            .expect("removes");
        assert_eq!(Document::open(removed).unwrap().page_count(), 1);

        let edits = InfoEdits {
            title: Some("Renamed".to_string()),
            ..InfoEdits::default()
        };
        let renamed = document.set_metadata(&edits).expect("metadata");
        assert_eq!(
            Document::open(renamed)
                .unwrap()
                .metadata()
                .unwrap()
                .title
                .as_deref(),
            Some("Renamed")
        );
    }

    #[cfg(feature = "edit")]
    #[test]
    fn preflight_and_optimize_work_through_the_facade() {
        let document = Document::open(two_page_pdf()).expect("opens");
        let report = document
            .preflight(PreflightProfile::Audit)
            .expect("preflight");
        assert_eq!(report.page_count, 2);
        assert_eq!(report.status, "pass");
        let input_len = document.bytes().unwrap().len();
        let (optimized, optimize_report) = document
            .optimize(&OptimizeOptions::default())
            .expect("optimize");
        assert!(optimized.len() <= input_len);
        assert_eq!(optimize_report.output_bytes, optimized.len());
        assert_eq!(Document::open(optimized).unwrap().page_count(), 2);
    }

    #[cfg(feature = "edit")]
    #[test]
    fn protect_round_trips_through_the_facade() {
        let document = Document::open(two_page_pdf()).expect("opens");
        let options = ProtectOptions {
            user_password: "facade-secret".to_string(),
            ..ProtectOptions::default()
        };
        let (protected, report) = document.protect(&options).expect("protect");
        assert_eq!(report.version, 5);
        assert_eq!(report.revision, 6);
        assert!(Document::open(protected.clone()).is_err());
        let unlocked = Document::open_with(
            protected,
            &OpenOptions {
                password: Some("facade-secret".to_string()),
                ..OpenOptions::default()
            },
        )
        .expect("unlock");
        assert_eq!(unlocked.page_count(), 2);
        assert_eq!(
            unlocked.metadata().unwrap().title.as_deref(),
            Some("Original")
        );
    }

    #[cfg(feature = "edit")]
    #[test]
    fn sanitize_removes_metadata_through_the_facade() {
        let document = Document::open(two_page_pdf()).expect("opens");
        assert_eq!(
            document.metadata().unwrap().title.as_deref(),
            Some("Original")
        );
        let (cleaned, report) = document
            .sanitize(&SanitizeOptions::default())
            .expect("sanitize");
        assert!(report.removed_metadata >= 1);
        assert_eq!(report.output_bytes, cleaned.len());
        let reopened = Document::open(cleaned).expect("opens");
        assert_eq!(reopened.page_count(), 2);
        assert_eq!(reopened.metadata().unwrap().title, None);
    }

    #[cfg(feature = "edit")]
    #[test]
    fn outline_edits_round_trip_through_the_facade() {
        let document = Document::open(two_page_pdf()).expect("opens");
        let (saved, report) = document
            .edit_outline(
                &[OutlineEdit::Add {
                    parent: None,
                    index: None,
                    title: "First".into(),
                    page: Some(2),
                    uri: None,
                    style: Some(2),
                    color: Some([0.0, 0.0, 1.0]),
                    open: true,
                }],
                false,
            )
            .expect("outline edit");
        assert_eq!(report.added, 1);
        let reopened = Document::open(saved).expect("reopens");
        let entries = reopened.outline_entries().expect("entries");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "First");
        assert_eq!(entries[0].page, Some(2));
        assert_eq!(entries[0].style, Some(2));
        assert_eq!(entries[0].color, Some([0.0, 0.0, 1.0]));
    }

    #[cfg(feature = "edit")]
    #[test]
    fn form_spec_edits_fields_and_values_through_the_facade() {
        let document = Document::open(form_pdf()).expect("opens");
        let spec = serde_json::json!({
            "fields": [
                {"name": "note", "flags": 0, "user_name": "Note"},
                {"name": "fresh", "add_field": {"field_type": "text", "page": 0,
                    "rect": [20, 40, 220, 70]}, "flags": 0}
            ],
            "values": {"note": "updated"}
        });
        let (saved, report) = document.edit_form_spec(&spec, false, true).expect("edit");
        assert_eq!(report.fields, 2);
        assert_eq!(report.added, 1);
        assert_eq!(report.values, 1);
        let reopened = Document::open(saved).expect("reopens");
        let fields = reopened.form_fields().expect("fields");
        let note = fields.iter().find(|field| field.name == "note").unwrap();
        assert_eq!(note.value.as_deref(), Some("updated"));
        assert_eq!(note.user_name.as_deref(), Some("Note"));
        assert!(fields.iter().any(|field| field.name == "fresh"));

        let remove = serde_json::json!([{"name": "note", "remove_field": true}]);
        let (saved, report) = reopened.edit_form_spec(&remove, false, false).expect("remove");
        assert_eq!(report.removed, 1);
        let remaining = Document::open(saved).unwrap().form_fields().unwrap();
        assert!(remaining.iter().all(|field| field.name != "note"));
    }

    #[cfg(feature = "edit")]
    #[test]
    fn page_insert_import_and_properties_round_trip() {
        let document = Document::open(two_page_pdf()).expect("opens");
        let (saved, page) = document
            .insert_blank_page(0, 300.0, 400.0, SaveMode::Full)
            .expect("inserts blank page");
        assert_eq!(page, 1);
        assert_eq!(Document::open(saved).unwrap().page_count(), 3);

        let other = Document::open(two_page_pdf()).expect("opens source");
        let (saved, imported) = document
            .import_pages(&other, PageSelection::Indices(vec![1, 2]), SaveMode::Incremental)
            .expect("imports pages");
        assert_eq!(imported, vec![3, 4]);
        let reopened = Document::open(saved).expect("reopens");
        assert_eq!(reopened.page_count(), 4);

        let labeled = reopened
            .set_page_labels(
                &[
                    "Cover".to_string(),
                    "1".to_string(),
                    "2".to_string(),
                    "3".to_string(),
                ],
                SaveMode::Full,
            )
            .expect("labels");
        let labels = Document::open(labeled)
            .unwrap()
            .page_labels()
            .unwrap();
        assert_eq!(labels[0].label, "Cover");
        assert_eq!(labels[3].label, "3");
        assert_eq!(labels.len(), 4);

        let tabbed = document
            .set_page_tab_order(2, "R", SaveMode::Full)
            .expect("tab order");
        let parsed = Document::open(tabbed).unwrap();
        let page_two = parsed.parsed().unwrap().get_pages()[&2];
        assert_eq!(
            parsed
                .parsed()
                .unwrap()
                .get_dictionary(page_two)
                .unwrap()
                .get(b"Tabs")
                .unwrap()
                .as_name()
                .unwrap(),
            b"R"
        );

        let acted = document
            .set_page_action(1, "open", "app.alert(1)", false, SaveMode::Full)
            .expect("page action");
        let parsed = Document::open(acted).unwrap();
        let graph = parsed.parsed().unwrap();
        let page_one = graph.get_pages()[&1];
        let page = graph.get_dictionary(page_one).unwrap().clone();
        let aa = page.get_deref(b"AA", &graph).unwrap();
        let open = aa.as_dict().unwrap().get_deref(b"O", &graph).unwrap();
        assert_eq!(
            open.as_dict().unwrap().get(b"S").unwrap().as_name().unwrap(),
            b"JavaScript"
        );

        let transitioned = document
            .set_page_transitions(0, 0, false, 5.0, "Dissolve", 1.0, SaveMode::Full)
            .expect("transitions");
        let parsed = Document::open(transitioned).unwrap();
        let page_one = parsed.parsed().unwrap().get_pages()[&1];
        let page = parsed.parsed().unwrap().get_dictionary(page_one).unwrap().clone();
        assert!(page.get(b"Trans").is_ok());
        assert!(page.get(b"Dur").is_ok());
        let removed = parsed
            .set_page_transitions(0, 0, true, -1.0, "Dissolve", 1.0, SaveMode::Full)
            .expect("removes transitions");
        let parsed = Document::open(removed).unwrap();
        let page_one = parsed.parsed().unwrap().get_pages()[&1];
        let page = parsed.parsed().unwrap().get_dictionary(page_one).unwrap().clone();
        assert!(page.get(b"Trans").is_err());
        assert!(page.get(b"Dur").is_err());
    }

    #[cfg(feature = "edit")]
    #[test]
    fn page_box_edits_round_trip_through_the_facade() {
        let original = two_page_pdf();
        let document = Document::open(original.clone()).expect("opens");
        let saved = document
            .set_page_box("Crop", 1, 1, [10.0, 10.0, 190.0, 190.0], SaveMode::Incremental)
            .expect("sets crop box");
        assert!(saved.starts_with(&original));
        let parsed = Document::open(saved).expect("reopens");
        let graph = parsed.parsed().unwrap();
        let page_one = graph.get_pages()[&1];
        let page_two = graph.get_pages()[&2];
        assert!(graph.get_dictionary(page_one).unwrap().get(b"CropBox").is_err());
        let crop = graph
            .get_dictionary(page_two)
            .unwrap()
            .get(b"CropBox")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_float().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(crop, vec![10.0, 10.0, 190.0, 190.0]);
        assert!(document
            .set_page_box("bogus", 0, 0, [0.0, 0.0, 10.0, 10.0], SaveMode::Full)
            .is_err());
        assert!(document
            .set_page_box("Media", 0, 0, [10.0, 10.0, 10.0, 20.0], SaveMode::Full)
            .is_err());
    }

    #[cfg(feature = "edit")]
    #[test]
    fn document_actions_and_scripts_round_trip_through_the_facade() {
        let original = two_page_pdf();
        let document = Document::open(original.clone()).expect("opens");
        let with_actions = document
            .edit_document_actions(
                &[DocumentActionEdit {
                    trigger: "WillSave".to_string(),
                    script: "app.alert(1)".to_string(),
                    remove: false,
                }],
                true,
            )
            .expect("actions");
        assert!(with_actions.starts_with(&original));
        let opened = Document::open(with_actions.clone()).expect("reopens");
        let actions = opened.actions().expect("actions");
        assert_eq!(
            actions.events.get("WS").map(String::as_str),
            Some("app.alert(1)")
        );

        let with_scripts = opened
            .edit_document_scripts(
                &[DocumentScriptEdit {
                    name: "init".to_string(),
                    script: "app.alert(2)".to_string(),
                    remove: false,
                }],
                true,
            )
            .expect("scripts");
        assert!(with_scripts.starts_with(&with_actions));
        let parsed = Document::open(with_scripts).expect("reopens");
        let graph = parsed.parsed().unwrap();
        let names = graph
            .catalog()
            .unwrap()
            .get_deref(b"Names", &graph)
            .unwrap()
            .as_dict()
            .unwrap()
            .clone();
        let js = names
            .get_deref(b"JavaScript", &graph)
            .unwrap()
            .as_dict()
            .unwrap();
        let pairs = js.get(b"Names").unwrap().as_array().unwrap();
        assert_eq!(pairs[0].as_str().unwrap(), b"init");

        let removed = parsed
            .edit_document_scripts(
                &[DocumentScriptEdit {
                    name: "init".to_string(),
                    script: String::new(),
                    remove: true,
                }],
                false,
            )
            .expect("removes script");
        let removed = Document::open(removed).unwrap();
        let graph = removed.parsed().unwrap();
        let names = graph
            .catalog()
            .unwrap()
            .get_deref(b"Names", &graph)
            .unwrap()
            .as_dict()
            .unwrap();
        assert!(names.get(b"JavaScript").is_err());
    }

    #[cfg(feature = "edit")]
    #[test]
    fn attachment_edits_round_trip_through_the_facade() {
        let document = Document::open(two_page_pdf()).expect("opens");
        let add = AttachmentEdit {
            name: "notes.txt".to_string(),
            description: Some("Notes".to_string()),
            mime_type: Some("text/plain".to_string()),
            created: None,
            modified: None,
            af_relationship: Some("Supplement".to_string()),
            data: b"hello".to_vec(),
        };
        let (saved, report) = document
            .edit_attachments(&[], std::slice::from_ref(&add), false)
            .expect("adds attachment");
        assert_eq!(report.added, 1);
        assert_eq!(report.removed, 0);
        assert_eq!(report.total, 1);
        let reopened = Document::open(saved).expect("reopens");
        let attachments = reopened.attachments().expect("attachments");
        assert_eq!(attachments.len(), 1);
        assert_eq!(attachments[0].name, "notes.txt");
        assert_eq!(
            reopened.attachment_payload(&attachments[0]).unwrap(),
            Some(b"hello".to_vec())
        );

        let (saved, report) = reopened
            .edit_attachments(&["notes.txt".to_string()], &[], true)
            .expect("removes attachment");
        assert_eq!(report.removed, 1);
        assert_eq!(report.total, 0);
        assert!(
            Document::open(saved)
                .unwrap()
                .attachments()
                .unwrap()
                .is_empty()
        );
    }

    #[cfg(feature = "edit")]
    fn xfdf_fixture_pdf() -> Vec<u8> {
        use torcular_syntax::lopdf::{dictionary, Document as LopdfDocument, Stream, StringFormat};
        use torcular_syntax::Object;
        let mut document = LopdfDocument::new();
        let pages_id = document.new_object_id();
        let page_id = document.new_object_id();
        let font_id = document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let content_id = document.add_object(Stream::new(dictionary! {}, Vec::new()));
        let field_id = document.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "FT" => "Tx",
            "T" => Object::String(b"name".to_vec().into(), StringFormat::Literal),
            "V" => Object::String(b"old".to_vec().into(), StringFormat::Literal),
            "Rect" => vec![10.into(), 10.into(), 110.into(), 30.into()],
            "P" => Object::Reference(page_id),
        });
        let highlight_id = document.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Highlight",
            "Rect" => vec![50.into(), 100.into(), 250.into(), 120.into()],
            "QuadPoints" => vec![
                50.into(), 120.into(), 250.into(), 120.into(),
                50.into(), 100.into(), 250.into(), 100.into(),
            ],
            "C" => vec![1.into(), 0.into(), 0.into()],
            "CA" => Object::Real(0.5),
            "F" => 4,
            "Contents" => Object::String(b"keep".to_vec().into(), StringFormat::Literal),
            "T" => Object::String(b"Ada".to_vec().into(), StringFormat::Literal),
            "Subj" => Object::String(b"Review".to_vec().into(), StringFormat::Literal),
            "NM" => Object::String(b"hl-1".to_vec().into(), StringFormat::Literal),
            "P" => Object::Reference(page_id),
        });
        document.objects.insert(
            page_id,
            Object::Dictionary(dictionary! {
                "Type" => "Page",
                "Parent" => Object::Reference(pages_id),
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Contents" => Object::Reference(content_id),
                "Annots" => vec![Object::Reference(field_id), Object::Reference(highlight_id)],
            }),
        );
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![Object::Reference(page_id)],
                "Count" => 1,
            }),
        );
        let acro = document.add_object(dictionary! {
            "Fields" => vec![Object::Reference(field_id)],
            "DA" => Object::String(b"/Helv 12 Tf 0 g".to_vec().into(), StringFormat::Literal),
            "DR" => dictionary! {
                "Font" => dictionary! { "Helv" => Object::Reference(font_id) },
            },
            "NeedAppearances" => true,
        });
        let catalog = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
            "AcroForm" => Object::Reference(acro),
        });
        document.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).unwrap();
        bytes
    }

    #[cfg(feature = "edit")]
    #[test]
    fn xfdf_round_trips_fields_and_annotations_incrementally() {
        let original = xfdf_fixture_pdf();
        let document = Document::open(original.clone()).expect("opens");
        let xml = document.export_xfdf().expect("export");
        assert!(xml.contains("<fields>"), "{xml}");
        assert!(xml.contains("<value>old</value>"), "{xml}");
        assert!(xml.contains("<annots>"), "{xml}");
        assert!(xml.contains("<highlight "), "{xml}");
        assert!(xml.contains("name=\"hl-1\""), "{xml}");
        assert!(xml.contains("<contents>keep</contents>"), "{xml}");
        assert!(xml.contains("color=\"#ff0000\""), "{xml}");
        let changed = xml
            .replace("<value>old</value>", "<value>new</value>")
            .replace("<contents>keep</contents>", "<contents>edited</contents>")
            .replace("color=\"#ff0000\"", "color=\"#0000ff\"");
        let (bytes, applied) = document
            .import_xfdf(&changed, false, true)
            .expect("import xfdf");
        assert_eq!(applied, 1);
        assert!(
            bytes.starts_with(&original),
            "incremental import must keep the source as prefix"
        );
        let reopened = Document::open(bytes).expect("reopen");
        let graph = reopened.graph().expect("graph");
        let fields = torcular_content::document_form_fields(&graph);
        assert_eq!(
            fields
                .iter()
                .find(|field| field.name == "name")
                .and_then(|field| field.value.as_deref()),
            Some("new")
        );
        let annotations = torcular_content::document_annotations(&graph);
        let highlights: Vec<_> = annotations
            .iter()
            .filter(|annotation| annotation.subtype == "Highlight")
            .collect();
        assert_eq!(highlights.len(), 1);
        let highlight = highlights[0];
        assert_eq!(highlight.name.as_deref(), Some("hl-1"));
        assert_eq!(highlight.contents.as_deref(), Some("edited"));
        assert_eq!(highlight.author.as_deref(), Some("Ada"));
        assert_eq!(highlight.subject.as_deref(), Some("Review"));
        assert_eq!(highlight.color, Some([0.0, 0.0, 1.0]));

        let again = reopened.export_xfdf().expect("re-export");
        let (bytes, _) = reopened
            .import_xfdf(&again, false, true)
            .expect("re-import");
        let reopened = Document::open(bytes).expect("reopen again");
        let graph = reopened.graph().expect("graph");
        let highlight_count = torcular_content::document_annotations(&graph)
            .into_iter()
            .filter(|annotation| annotation.subtype == "Highlight")
            .count();
        assert_eq!(highlight_count, 1, "re-import must not duplicate annotations");
    }

    #[cfg(feature = "edit")]
    #[test]
    fn merge_concatenates_page_counts() {
        let a = Document::open(two_page_pdf()).unwrap();
        let b = Document::open(two_page_pdf()).unwrap();
        let merged = Document::merge(&[a, b]).expect("merges");
        assert_eq!(Document::open(merged).unwrap().page_count(), 4);
    }
}
