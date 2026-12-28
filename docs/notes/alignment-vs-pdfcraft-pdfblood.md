# Reference alignment: PdfCraft / pdfblood / Xournal++ (2026-12-28)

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
editor UI, full PDF/A authoring, print pipeline, write-time encryption).

## Completed alignment in this wave

| Area | Change | Evidence |
| --- | --- | --- |
| XFDF annotations | `<annots>` export/import for Text, Link, Highlight, Underline, StrikeOut, Squiggly, Square, Circle, Line, Polygon, PolyLine, Ink, Caret, Stamp, FreeText; `/NM` update or create; fields + annotations one transaction/incremental save; engine/CLI/web/SDK | `crates/torcular-write/src/xfdf/`, `docs/notes/xfdf.md`; write 385+1 ignored, engine 15, web edit 110, CLI `forms_edit` 3 |
| XFA 1D barcodes | Standard / Industrial / Matrix 2 of 5 added through `xfa_code2of5`, XFA layout names, painter and writer parity | `crates/torcular-content/src/xfa_code2of5.rs`, `p3-gaps.md`; content 933, xfa 196 |
| Search (pdfblood `--find`) | Diacritic-insensitive matching and `a\|b` alternatives in `SearchPolicy`, CLI `--ignore-diacritics` / `--any` | `crates/torcular-layout/src/search.rs`; layout 102 |
| wasm bundle | XFDF annotations, XFA 2-of-5 and search extensions add ~30 KB after wasm-size + wasm-opt (`8,357,326 bytes`, budget 17,000,000) | `tools/check-wasm.sh --bundle` |
| Earlier waves relevant here | `edit` feature, preflight/optimize/linearization, page/attachment/outline/annotation/JS/document-JS editing, XFA dynamic scripts/FormCalc, PDF JS host/browser runtime, annotation OCR/text layer, wasm size reduction | `docs/notes/TODO.md` (2026-12-26..28 entries) |

## Remaining PdfCraft gaps (not translation/layout/OCR)

1. **Signature profiles B-T / B-LT / B-LTA** — Torcular signs PAdES-B-B and
   verifies CMS/ByteRange/chains/OCSP/CRL/RFC3161, but does not build
   signature timestamps, `/DSS` + `/VRI` stores, document timestamps or
   archive timestamps. Open decision in `reader-todo-and-arch-todo.md` §7;
   needs a host TSA/revocation provider (no sockets in the library).
2. **PDF/A validation/conversion** — preflight is a PDF/A-1/2/3-lite audit;
   full veraPDF equivalence/conversion is not implemented and the veraPDF
   checkout/tool is not installed here. PDF/A authoring remains an explicit
   non-goal.
3. **Encryption on write** — read/decrypt (Standard R2–R6 + PubSec) exists;
   writing/re-encrypting encrypted documents is rejected and listed out of
   scope in ARCH-TODO §6.
4. **Sanitization / deep redaction** — Torcular removes selected text,
   annotations, paint and prunes objects; PdfCraft also scrubs hidden data
   (attachments, layers, metadata, form/XFA remnants), images/vectors and
   audits faux redactions.
5. **Optimizer image/content pipeline** — Torcular has GC, stream dedupe,
   Flate compression, object/xref streams, no-growth and linearization;
   PdfCraft adds image downsampling/recompression, fragment merging,
   thumbnail/alternate-image discard and space accounting.
6. **Accessibility checker/autotagging** — Torcular exposes the structure
   tree and a basic a11y report; PdfCraft has the 32-rule checker,
   autotagging/alt-text editing and HTML report.
7. **XFA application edge cases** — XFA-2e absolute-positioned repeated
   instance pagination, XFA-2f remaining typeface metric parity, XFA image
   CMYK/YCCK JPEG/ICCBased conversion and TIFF planar/predicted-subsampled
   YCbCr/TransparencyMask/cap edges.
8. **Other PdfCraft surfaces** — image/text document creation, general
   DOCX/HTML/RTF export, print imposition, word-level compare, 3D PRC/U3D
   and the egui/automation/MCP workbench (mostly non-goals or consumer/UI).
9. **JS extras** — optional pure-Rust Boa provider (not vendored; host
   callback and optional QuickJS/browser runtime cover real hosts); host
   file/print/mail/save operations intentionally remain explicit effects.
10. **Engine/performance follow-ups** — GPU GIR parity (SSIM target ≥ 0.995
    not met), SVG exporter warnings for rotated/skewed images/masks/patterns/
    shadings, PS VM/JIT residual coverage (opaque image operands, cache
    sharing, exotic PubSec), display-list Type-4 shading wall-clock deadline,
    optional optimizer-grade linearization grouping.

## Remaining pdfblood gaps

- Markdown/`read` (bounded continuation workflow), table extraction to
  CSV/JSON, scan/OCR triage (`inspect`/`--look`), pdfplumber compatibility
  switches, batch directory/stdin/`--jobs`/JSONL/CSV outputs and the
  per-page-failure exit-code contract.  OCR/table/markdown/layout ordering is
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
| Annotate on original PDF, keep untouched pages, export PDF | incremental save preserves prefix; `flatten_annotations_in_range` burns APs into page content; `flattenPages` JS path | aligned at engine level (no public CLI/web flatten flag yet) |
| Layers / optional content | PDF OCG read/visibility, OCG edits and annotation `/OC` rendering | read/render aligned; note-layer authoring is UI/app work |
| Undo/redo, selection/move/resize, partial eraser, stroke stabilizer | writer edit primitives exist (rect/keys/strokes); UI interaction/history is consumer work | app-level |
| Audio notes, LaTeX notes, `.xopp` file format, background styles | not PDF engine features | out of scope (app/format) |
| Hybrid export via Cairo overlay | Torcular keeps original objects and writes PDF annotations or flattens APs; no Cairo/UI renderer | different implementation, same output intent |

## Suggested next local wave

1. PAdES B-T/B-LT (host-supplied timestamp/OCSP/CRL, `/DSS` + `/VRI`) so
   LTV verification and long-term signatures can be constructed offline.
2. Public `flatten_annotations` engine/CLI/web API for Xournal++-style
   burn-in exports.
3. XFA-2e repeated-instance pagination and XFA image TIFF/CMYK edge fixtures.
4. GPU GIR parity gate and display-list Type-4 shading deadline.
