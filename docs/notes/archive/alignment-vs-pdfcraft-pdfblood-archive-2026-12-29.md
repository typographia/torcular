# Reference alignment: PdfCraft / pdfblood / Xournal++（归档文件）

> **归档文件**：本文件保存 2026-12-29 压缩前的完整对齐证据与差异记录，仅作长期追溯；当前清单见 `docs/notes/alignment-vs-pdfcraft-pdfblood.md`。

Compared the current tree with:

- **PdfCraft** (`refs/rust/pdfcraft`, behaviour reference only): full Rust
  Acrobat/edit stack (`cos`, `content`, `edit`, `fonts`, `forms`, `xfa`,
  `annot`, `redact`, `sign`, `preflight`, `optimize`, `a11y`, `crypt`,
  `create`, `compare`, `ui-egui`).
- **pdfblood** (`/home/nzinfo/src.typographia/pdfblood` 0.1.1): read-only
  Blood extraction CLI (`read`/`text`/`words`/`chars`/`tables`/`markdown`/
  `inspect`/`info`, batch inputs, JSON/JSONL/CSV, `--find`).
- **Xournal++** (`/home/nzinfo/src.typographia/xournalpp`): note/annotation
  model and hybrid PDF export reference for notes/annotation UX.

Excluded from scheduling: translation and layout recognition/OCR, plus the
recorded non-goals in `docs/00-goal.md` and
`docs/notes/reader-todo-and-arch-todo.md` §6 (3D/PRC, measure/compare,
editor UI, full PDF/A authoring, print pipeline).  Write-time encryption was
initially excluded and is now implemented for the PDF 2.0 Standard handler
(AES-256) in the paperbat-inspired wave below.

## Completed alignment in this wave

| Area | Change | Evidence |
| --- | --- | --- |
| Table extraction grids | `torcular tables` derives cell grids from page vector rules (`grid_from_rules_and_text`) with a ruleless fallback clustering line baselines and glyph/segment x gaps, extracts per-cell text from source runs, and outputs JSON `grid.cells` plus `--csv` and `--markdown` tables (mutually exclusive with `--json`); content re-exports `page_rules` | `crates/torcular-cli/src/commands/text.rs`, `crates/torcular-content/src/lib.rs`; CLI `tests/tables.rs` 1 |
| XFDF annotations | `<annots>` export/import for Text, Link, Highlight, Underline, StrikeOut, Squiggly, Square, Circle, Line, Polygon, PolyLine, Ink, Caret, Stamp, FreeText; `/NM` update or create; fields + annotations one transaction/incremental save; engine/CLI/web/SDK | `crates/torcular-write/src/xfdf/`, `docs/notes/xfdf.md`; write 399+1 ignored, engine 17, web edit 112, CLI `forms_edit` 3 |
| XFA 1D barcodes | Standard / Industrial / Matrix 2 of 5 added through `xfa_code2of5`, XFA layout names, painter and writer parity | `crates/torcular-content/src/xfa_code2of5.rs`, `p3-gaps.md`; content 933, xfa 196 |
| Search (pdfblood `--find`) | Diacritic-insensitive matching and `a\|b` alternatives in `SearchPolicy`, CLI `--ignore-diacritics` / `--any` | `crates/torcular-layout/src/search.rs`; layout 102 |
| Write-time AES-256 protection | `protect` module (Standard V5/R6, random 256-bit key, `/ID`, permissions, `EncryptMetadata`, key scrub); engine/CLI `torcular protect`/web `protect`/SDK; rejects encrypted input | `crates/torcular-write/src/protect.rs`; write 399+1 ignored, engine 17, web edit 112, CLI `protect` 3 |
| Optimizer image pipeline | Optional `optimize` JPEG recompression/downsampling guarded like paperbat `compress.rs` (skip masks/SMask/`/Decode`/CMYK/non-8-bit/small; only keep smaller; Flate RGB + DCT); CLI `--images`/`--image-quality`/`--max-image-dim`, web/SDK options | `crates/torcular-write/src/optimize_images.rs`; write 399+1 ignored, CLI `preflight_optimize` 8 |
| Sanitize metadata/hidden data | `sanitize` module: `/Info` + XMP/`PieceInfo`, optional embedded files/attachments, XFA, catalog/page/object JavaScript (`/AA`/JS `/A`/`/OpenAction`/`/Names /JavaScript`), annotations + AcroForm, page `/Thumb` thumbnails (`--keep-thumbnails` opt-out); CLI/web/SDK | `crates/torcular-write/src/sanitize.rs`; write 400+1 ignored, engine 17, CLI `sanitize` 2, web edit 114 |
| Public flatten API (Xournal++-style burn-in) | `flatten_annotations` / `flatten_annotations_in_pages`; engine `Document::flatten_annotations(pages, mode)` (1-based `PageSelection`, increment or rewrite); CLI `torcular flatten <in> --out OUT.pdf [--pages SPEC] [--incremental] [--json]`; web `flattenAnnotations(spec?, incremental?)` → `{bytes, flattened}`; SDK `FlattenResult` | `crates/torcular-write/src/formfill.rs`, `crates/torcular-engine/src/annotate.rs`, `crates/torcular-web/src/document_flatten.rs`; engine 17, CLI `flatten` 2, web edit 114 |
| Accessibility static checks | `A11yReport` adds `title`, deterministic `issues` (`code`/`severity`/`page`/`role`, 32 `a11y.*` rules (parity-level 32-rule checker): language/title/figure-alt/heading-skip/heading-first/table-headers/table-rows/table-row-cells/table-row-placement/table-cell-placement/table-irregular/table-summary/list-items/list-item-body/nested-alt/alt-text-associated/alt-text-hides-annotation/formula-no-alt/form-field-tooltip/link-description/marked/bookmarks/tabs/script/timed-response/annotation-untagged/tagged-content/tagged-form-fields/tagged-multimedia/permission-flag/navigation-links/image-only) and `score` (100 − 5·warn − 20·error − info); CLI `a11y --strict` exits 1 on issues, JSON gains title/score/issues and `--html OUT.html` writes a self-contained report with score/issues/structure tree; structure `/Alt` editing by page + MCID via writer `tagging` module, engine `set_alt_texts`, CLI `structure --set-alt PAGE:MCID=TEXT|--remove-alt PAGE:MCID --out OUT.pdf [--incremental] [--json]`, wasm `setStructureAltText`; coarse auto-tagging of untagged documents (`--autotag`/engine `auto_tag`/wasm `autoTag`: one `/Document` with per-page `/P`, image-only pages tagged `/Figure`, and marked-content wrapper); web/SDK extended | `crates/torcular-content/src/a11y.rs`, `crates/torcular-write/src/tagging.rs`; content a11y 3, write tagging 3, CLI `tagging` 1, CLI `a11y` 2, web edit 114 |
| Redaction vector paths | Painted vector paths whose bbox is wholly inside a redaction region are dropped from the page content stream; paths crossing a region boundary are kept but painted under an even-odd complement clip that excludes the regions (wrapped in a marked-content block so repeated redaction is idempotent), paths coinciding with the redaction box are preserved; `RedactionReport.vectorPathsRemoved`/`vectorPathsClipped` exposed CLI JSON/text and web/SDK; partially covered axis-aligned 8-bit DeviceGray/RGB/CMYK Flate or raw images have covered pixels zeroed in place and report `imagePixelsRedacted` | `crates/torcular-write/src/redact.rs`; write redact tests 10, CLI/redact report tests, web edit 114 |
| Redaction thumbnail scrub | Redaction now also drops page `/Thumb` streams so cached previews cannot leak the original; `RedactionReport.thumbnailsRemoved` exposed through CLI/web/SDK | `crates/torcular-write/src/redact.rs`; write edit 400+1 ignored, web edit 114 |
| XFA CMYK JPEG images | XFA painter recognizes 4-component JPEG SOF as `Cmyk` DCT (renderer handles Adobe-inverted CMYK/YCCK and converts to RGB) and writer `embed_jpeg` emits `/ColorSpace /DeviceCMYK` for CMYK JPEG streams instead of skipping them; fixture `cmyk.jpg` painter/render/writer tests | `crates/torcular-content/src/xfa_page.rs`, `crates/torcular-write/src/xfa_pages.rs`; content 947, write xfa tests, perf-lint 0 |
| Offline LTV from `/DSS` | `torcular_content::dss::document_dss` reads catalog `/DSS` `/Certs`/`/OCSPs`/`/CRLs` plus VRI entries (deduplicated decompressed streams); `ChainTrust::with_dss` adds DSS certificates as intermediates and parses OCSP/CRL revocation data, so `verify_with_trust` consumes embedded validation data offline; engine `Document::dss_validation_data`; CLI `signatures --trust-store` auto-attaches DSS and reports `dss` counts | `crates/torcular-content/src/dss.rs`, `signature.rs`; content 946 (3 DSS tests), CLI `signatures` 4 |
| PAdES B-LTA document timestamp | `add_document_timestamp` appends a hidden signature field whose `/V` is `/Type /DocTimeStamp`, `/SubFilter /ETSI.RFC3161`, with an RFC 3161 token over the whole current file ByteRange built by the local TSA key/cert; engine `Document::add_document_timestamp`, CLI `signatures --document-timestamp --tsa-key/--tsa-cert` (after signing/DSS when combined), wasm `addDocumentTimestamp` and SDK; existing verifier accepts it (`verify_timestamp`) | `crates/torcular-write/src/sign.rs`; write sign tests 9, CLI `signatures` 4, web edit 114 |
| Archive timestamp chain & LTV status | `archive_timestamp_chain` verifies every `ETSI.RFC3161` document timestamp, checks strictly increasing ByteRange coverage and non-decreasing TSTInfo times; `SignatureVerification.timestamp_time`; engine `Document::archive_timestamp_chain`; CLI `signatures --json` adds top-level `archive_timestamps` and per-signature `ltv { level: B-B/B-T/B-LT/B-LTA/invalid, ready, dss_present, archive_chain_valid, archive_covers_signature }`, advancing levels only with a signature timestamp (or document timestamp field), `/DSS` for B-LT, and an archive timestamp covering the signature for B-LTA; wasm `SignatureInfo` exposes `timestampTime`/`ltvLevel`/`ltvReady`/`dssPresent`/`archiveChainValid`/`archiveCoversSignature` | `crates/torcular-content/src/signature.rs`; write sign tests 9 (two-timestamp chain), CLI `signatures` 5 (B-B→B-T→B-LT→B-LTA) |
| Signature timestamp verification | `SignatureField::verify_with_trust` extracts `id-aa-signatureTimeStampToken` from the CMS unsigned attributes and verifies the RFC 3161 token over the signer's signature value; `SignatureVerification` reports `signature_timestamp_verified`/`error`/`signer_sha256`, surfaced in CLI JSON and wasm `SignatureInfo` | `crates/torcular-content/src/signature.rs`; content signature tests, CLI `signatures` 4, write sign 9 |
| PAdES B-LT validation data | `embed_validation_data` appends host-supplied DER/PEM certificates, OCSP responses and CRLs as streams under catalog `/DSS` (`/Certs`/`/OCSPs`/`/CRLs`) with a `/VRI` entry keyed by uppercase SHA-1 of the last signature value, as an incremental update that preserves all signed byte ranges; engine `Document::embed_validation_data`, CLI `signatures --sign ... --dss-cert/--dss-ocsp/--dss-crl` (repeatable) | `crates/torcular-write/src/sign.rs`; write sign tests 8, CLI `signatures` 3 |
| PAdES B-T signature timestamp | `sign_with_timestamp` embeds an RFC 3161 `id-aa-signatureTimeStampToken` unsigned attribute whose TSTInfo messageImprint covers the signature value, built from a host-supplied local TSA PKCS#8 key + PEM certificate; engine `SignRequest` TSA fields, CLI `signatures --sign --tsa-key KEY --tsa-cert CERT`, wasm `sign` options `tsaKey`/`tsaCert`; signature timestamp verifies via existing RFC 3161 verifier | `crates/torcular-write/src/sign.rs`; write sign tests 7 (incl. token verification/tamper), CLI `signatures` 3, web edit 114 |
| Faux-redaction audit | `torcular_content::audit::audit_redactions`: display-list paint-order audit of opaque filled rectangles over still-extractable text (WCAG contrast < 3.0) plus unapplied `/Redact` and opaque visible `/Square` annotations; fail-closed content decode (strict Flate validation); engine `Document::audit_redactions`, CLI `torcular audit` JSON/exit 1, wasm `auditRedactions` and SDK `RedactionFinding` | `crates/torcular-content/src/audit.rs`; content 943 (6 audit tests), CLI `audit` 2, web edit 114 |
| Type-4 shading deadline/budget | Content exposes `with_content_deadline`; every shading parse gets a cumulative 100M-instruction `Type4StepBudget`; sampled/axial/mesh Type 4 sampling checks budget + wall-clock periodically and batch grids chunk 256 samples; a pathological program is skipped (paints nothing) instead of stalling display-list construction; web `renderRegion/Tile(WithDeadline/WithCancel)` propagate the same deadline to content | `crates/torcular-content/src/{lib.rs,ps_vm.rs,interp/color.rs}`; content 937 (incl. deadline/budget tests), web edit 114 |
| wasm bundle | Default (`edit` off) bundle `8,385,625 bytes` (budget 17,000,000); edit-gated protection/image/sanitize/flatten code is optional and target checks pass | `tools/check-wasm.sh --bundle` |
| Earlier waves relevant here | `edit` feature, preflight/optimize/linearization, page/attachment/outline/annotation/JS/document-JS editing, XFA dynamic scripts/FormCalc, PDF JS host/browser runtime, annotation OCR/text layer, wasm size reduction | `docs/notes/TODO.md` (2026-12-26..28 entries) |

## Remaining PdfCraft gaps (not translation/layout/OCR)

1. **Archive timestamp chains** — Torcular signs PAdES-B-B/B-T/B-LT/B-LTA
   (local TSA signature timestamp, host-supplied certificates/OCSP/CRLs in
   `/DSS` + `/VRI`, document timestamps), verifies CMS/ByteRange/chains/OCSP/
   CRL/RFC3161, and consumes `/DSS` validation data offline through
   `ChainTrust::with_dss` (CLI auto-attaches it with a trust store) and
   verifies the signature timestamp token over the signature value, validates
   repeated archive-timestamp chains (coverage strictly increasing, non-decreasing times) and
   reports a consolidated per-signature LTV status (`B-B`/`B-T`/`B-LT`/`B-LTA`). Host boundary:
   trust roots, identity/certificate/field selection, TSA key/cert and
   validation data are supplied by the host (CLI args or JS callback/
   arguments); Torcular provides no GUI, file picker, MCP server or
   credential store.
2. **PDF/A validation/conversion** — preflight is a PDF/A-1/2/3-lite audit;
   full veraPDF equivalence/conversion is not implemented and the veraPDF
   checkout/tool is not installed here. PDF/A authoring remains an explicit
   non-goal.
3. **Deep redaction / sanitization edges** — Torcular scrubs metadata,
   embedded files, XFA, JavaScript, annotation layers and page thumbnails,
   redacts text plus fully covered images, and audits faux redactions
   (covers over extractable text, unapplied `/Redact` marks) and drops
   vector paths wholly inside a redaction region; still open: partial
   vector-path splitting/clipping, partial image pixel redaction, layer/OCG
   reuse remnants and encrypted-input re-protection (decrypt then protect is
   two steps).
4. **Optimizer content pipeline edges** — image JPEG recompression and
   downsampling are implemented; still open: fragment merging,
   thumbnail/alternate-image discard, per-object space accounting and
   re-encrypting already-protected inputs.
5. **Accessibility checker/autotagging** — Torcular exposes the structure
   tree, 7 static checks/score/issues (`a11y --strict`) and `/Alt` text
   editing on existing structure elements (engine/CLI/wasm); PdfCraft's full
   full 32-rule checker remain open (heuristic-based); auto-tagging marks text
   blocks as `/H1`/`/H2`/`/H3`/`/P` by relative font size, groups
   bullet/numbered list items under `/L → /LI → /LBody`, detects aligned
   multi-row text grids as `Table → TR → TH/TD` with `/Summary`, tags image
   `Do`/`BI` ops on text pages as `/Figure` while keeping image-only pages
   coarse `/Figure`, and references page annotations (`/StructParent` +
   `/OBJR`, Widget→Form, Link→Link).
6. **XFA application edge cases** — XFA-2e absolute-positioned repeated
   instance pagination, XFA-2f additional Myriad/Minion face-name metric aliases, XFA inline JPEG/PNG/TIFF (tag 34675) embedded ICC profiles are attached as `ImageData.icc`
   (painter) and `/ColorSpace [/ICCBased ...]` (JPEG, PNG and TIFF raster writers); XFA
   TIFF planar/TransparencyMask/cap edges remain (predicted-subsampled YCbCr
   ignores Predictor like libtiff and FillOrder=2 LSB-first 8-bit
   Gray/RGB/Palette plus 1/2/4-bit Gray and PlanarConfiguration=2 Gray/RGB/
   Palette/CMYK/GrayA/RGBA and 16-bit Gray/RGB strips with predictor 2 now decode; CMYK/YCCK JPEG
   handled).
7. **Other PdfCraft surfaces** — image/text document creation, general
   DOCX/HTML/RTF export, print imposition, word-level compare, 3D PRC/U3D
   and the egui/automation/MCP workbench (mostly non-goals or consumer/UI;
   Torcular is driven through command/API surfaces for a tcl-based harness).
8. **JS extras** — optional pure-Rust Boa provider (not vendored; host
   callback and optional QuickJS/browser runtime cover real hosts); host
   file/print/mail/save operations intentionally remain explicit effects.
9. **Engine/performance follow-ups** — GPU GIR parity (SSIM target ≥ 0.995
   met on 16/17 corpus pages after snapped filled-rectangle parity, transparent
   page backdrop + flattened output, full blended-mode backdrop shader,
   pdfium-identical separate base/SMask fixed-point stretch, SoftMask blend
   modes, tiny-skia-identical analytic hairline strokes (FreeType fixed-point
   column/row stepping, cap clamping, subclip bounds), analytic convex
   polygon fill coverage in the fragment shader, and image `/ICCBased`
   profile conversion on the GPU decode paths (freeculture 0.9840→1.0000);
   the remaining gap is a11y tiny-glyph AA 0.9914), SVG exporter warnings for rotated/skewed images/masks/patterns/
   shadings, PS VM/JIT residual coverage (opaque image operands, cache
   sharing, exotic PubSec; PostScript-mode div/mod/idiv by zero, sqrt/ln/log
   domain errors, atan(0,0), fractional integer operands, non-finite `exp`
   and negative repeat now raise catchable errors while Type 4 keeps its
   lenient clamps, and PostScript `bitshift` uses Ghostscript's 64-bit
   semantics; the Ghostscript differential suite now runs the domain-error,
   large-bitshift, and string interval/search cases; PostScript
   `getinterval`/`putinterval`/`search`/`anchorsearch`/`string`/`cvn`/
   `concatstrings`, strict `get`/`put` index bounds, string/name/bool/null
   comparisons + `null`, validated `dict`/`array`/`string`/`copy`/`index`/
   `roll` operands, validated `repeat` counts (the JIT now emits the same
   PostScript runtime rangecheck while Type 4 clamps), `aload`/`astore`, and
   `cvi`/`cvr` string parsing with full-range `cvi` are implemented; bounded
   JIT runtime modulo image-field variants now cover divisors through 128 in
   PostScript and 255 in Type 4, and JIT runtime PostScript arithmetic
   domain/type checks plus copy/index/roll operand validation now emit the
   same error statuses while Type 4 keeps its clamps),
   optional optimizer-grade linearization grouping;
   display-list Type-4 shading wall-clock deadline and instruction budget are
   now bounded (shading skipped on timeout).

## Remaining pdfblood gaps

- Markdown/`read` (bounded continuation workflow) and `--look` triage;
  `torcular text --markdown` emits a document Markdown stream with headings,
  list items, code/caption/formula paragraphs and rule/fallback tables.
  `torcular inspect [--look]` provides per-page text/image counts and a
  scanned-page heuristic (OCR itself remains a non-goal); pdfplumber
  compatibility switches remain open; extraction now exits 1 when all selected
  pages fail (per-page failures still warn and continue when at least one page
  succeeds).  `torcular text`
  accepts a directory (sorted entries, `--jsonl --jobs N` parallel workers
  preserving file order) or `-` (PDF bytes on stdin, excluding `--markdown`);
  `torcular tables -` reads PDF bytes from stdin and `torcular tables <dir> --jsonl`
  batches sorted directory files (one `{file,page,table}` JSON line per table)
  for JSON/JSONL/CSV/Markdown output
  and `--jsonl` emits one compact JSON record per line with a `file` field
  (excluding `--json`).  Table extraction to JSON/cells/CSV/Markdown
  is aligned (rule grids plus ruleless glyph-gap fallback).  OCR/table/markdown/layout ordering is
  outside this wave (OCR is a non-goal; table/Markdown are extraction-product
  formats).  `--find` diacritics and `a|b` alternatives are aligned; regex
  queries are not added (keeps wasm size/performance unchanged).
- Torcular is ahead on rendering, image extraction, writing/editing,
  XFA/JS, public-key encryption, wasm/GPU and strict PDF validation.

## Xournal++ notes / annotations alignment

Xournal++ is a note-taking application, so most of its surface is UI/format
rather than PDF engine semantics:

| Xournal++ concept | Torcular backend equivalent | Status |
| --- | --- | --- |
| Text markup highlight/underline/strikeout/squiggly, sticky notes, FreeText | `annot_model` subtypes + AP regeneration + XFDF `<annots>` | aligned |
| Freehand ink, highlighter, stroke width/colour/opacity, round caps | Ink/Highlight annotations (`1 J 1 j`, opacity/Multiply); `InkList` editing + XFDF `inklist` | aligned |
| Shapes, polygons, line endpoints, carets, stamps | Square/Circle/Line/Polygon/PolyLine/Caret/Stamp/Freetext models, `annot_spec`, XFDF | aligned (picture Stamp content only via existing appearance spec) |
| Annotate on original PDF, keep untouched pages, export PDF | incremental save preserves prefix; `torcular flatten` / web `flattenAnnotations` / `flattenPages` JS path burn APs into page content | aligned (engine/CLI/web/SDK) |
| Layers / optional content | PDF OCG read/visibility, OCG edits and annotation `/OC` rendering | read/render aligned; note-layer authoring is UI/app work |
| Undo/redo, selection/move/resize, partial eraser, stroke stabilizer | writer edit primitives exist (rect/keys/strokes); UI interaction/history is consumer work | app-level |
| Audio notes, LaTeX notes, `.xopp` file format, background styles | not PDF engine features | out of scope (app/format) |
| Hybrid export via Cairo overlay | Torcular keeps original objects and writes PDF annotations or flattens APs; no Cairo/UI renderer | different implementation, same output intent |

## Suggested next local wave

1. Verifier consumption of `/DSS` validation data for offline LTV checks and
   repeated archive-timestamp chain validation.
2. PKCS#12 signing identity/chain selection with a host JS callback on
   wasm and file/flag inputs in the CLI (no GUI or MCP).
3. Deep redaction edges (vector paths, partial images).
4. XFA-2e repeated-instance pagination and XFA image TIFF/CMYK edge fixtures.
5. GPU GIR parity gate.
