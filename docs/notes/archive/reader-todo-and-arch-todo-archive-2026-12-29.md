# Reader work: TODO / ARCH-TODO（归档文件）

> **归档文件**：本文件保存 2026-12-29 压缩前的完整架构与任务记录，仅作长期追溯；当前状态见 `docs/notes/reader-todo-and-arch-todo.md` 和 `docs/notes/TODO.md`。

Companion to `reader-surface-vs-references.md` (what is missing) and
`reader-gap-plan.md` (what is already accepted/done).  This note splits the
work into **ARCH-TODO** (architecture items that remove a root cause and
unblock several features) and **TODO** (feature items that may only start once
their architecture prerequisite landed), and fixes the construction order so a
feature is never built on a temporary, per-call-site mechanism.

Status: in progress 2026-12-14 (2026-12-28 addendum: optional `edit` build
feature boundary + PdfCraft alignment, A13/T13).  Nothing here is committed
work until it has an acceptance entry and a gate command.

Landed so far (branch `main`, umbrella commits in brackets):

| item | where | note |
| --- | --- | --- |
| T1 page ops | `torcular-write/src/pages.rs` | library; CLI `pages` + wasm methods from a parallel line |
| T2/T3 annotations | `torcular-write/src/annot_model.rs`, `appearance.rs` | the model plus all nine subtypes; `AnnotEdit { regenerate_appearance }` rebuilds the appearance when an annotation is edited |
| T4 search policy | `torcular-layout/src/search.rs` | match-case / whole-word / char hits, CLI + wasm on one engine |
| T5 metadata | `content/metadata.rs`, `write/metadata.rs` | /Info + XMP read, write, sync; CLI `metadata` |
| T8 render job | `torcular-render/src/job.rs` | cancellable bands, final bitmap byte-identical |
| T9 linearization | `torcular-syntax/src/linearization.rs` | Annex F hints + `needed_ranges`, `RecoveryPolicy`; wasm `priority_ranges` |
| T6 attachments | `torcular-write/src/attachments.rs` | add/remove, sorted name tree with `/Kids` split, UTF-16 `/UF` |
| T7 image extraction | `torcular-content/src/images.rs`, CLI `images` | one decoder via `display::ImageRasterizer` (content does not depend on render) |
| T10 signatures create | `torcular-write/src/sign.rs` | PAdES-Basic detached CMS over `/ByteRange`, incremental save |
| T11 redaction apply | `torcular-write/src/redact.rs`, CLI `redact` | text ops, annotations, paint, image prune, object sweep |
| A3 scaffold | `torcular-write/src/edit.rs` | `EditTransaction`/`SaveMode`; metadata, attachments, annotations migrated byte-identically |
| XFDF | `torcular-write/src/xfdf.rs`, `torcular-web` | export/import through the wasm SDK; reader UI |
| A3 complete | `torcular-write/src/edit.rs` | `save_edited` deleted; all 11 writers end in `EditTransaction::save_document`; the six `TODO(A3)` markers are gone |
| A1 | `torcular-syntax/src/error.rs` | `EngineError{kind,context,detail,source}` + `ErrorKind`; write and content errors convert with `From` |
| A2 (complete) | `crates/torcular-engine` | every CLI command opens, queries and writes through `Document` (`open*`, `pages`, `page_info`, `page_document*`, `graph`, `catalog_document`, `page_display_list`, `render_page_png`, `text_page_layout*`, `annotate_spec`, `sign`, `overlay_text`, `write_document`, `apply_text_pass`, `translate_dual`, `fill_forms`, `export_xfdf`/`import_xfdf`, `metadata`/`apply_metadata`/`xmp_packet`, `actions`, `xfa_form`, page ops, `redact`) on `EngineError` |
| T12 (complete) | `torcular-web` | wasm has page ops, XFDF, annotations (highlight/ink/free-text/`add_markup` with all 9 subtypes), metadata write, redaction, images, manifest, a11y, signing/verification and XFA packets/datasets (optional `xfa` feature); `sdk/torcular.d.ts` declares every binding (76 facade methods / 74 runtime, 6 exported functions / 5) |
| A7 (closed) | `torcular-write/src/content_edit.rs`, `select.rs` | the kernel is already single: `append_content_stream` is shared and redaction calls translate's span kernel instead of copying it; marked-content wrap and resource dedup are new primitives, not dedup work |
| A2 notes | `crates/torcular-cli` | no host opens a PDF directly: the legacy `open_document`/`ensure_editable`/`lazy_page`/`pages_read` helpers and every `PdfFile::from_bytes` round trip are gone from the CLI.  What remains in `src/commands/*` is type imports from `torcular-content`/`-layout`/`-syntax`/`-render`/`-display` and pure algorithm helpers (paragraph/search/type-map/GPU/SVG backends) operating on documents the facade handed out — 252 such mentions, no document lifecycle. |
| T12 scripts | `torcular-web` | no embedded JS engine is shipped: the worker installs a host provider (`set_js_provider`) so field and XFA scripts run in the browser's own realm; `js-qjs` stays an opt-in build for hosts without a JS runtime.  Dynamic XFA/FormCalc semantics remain an explicit non-goal. |

Reader now also has: properties dialog (`set_metadata`), redaction tool
(region draw + report), underline/strike-out via `add_markup`, print.

Reader product: `typographia/torcular-reader` (separate repo) — WebGPU→WebGL2
tiles, text layer, find, outline, thumbnails, links, annotations list,
signature panel, AcroForm fill/save and XFDF, all verified headlessly.

## 0. Admission rules (derived from the five constraints)

**R1 — behaviour is frozen while structure changes.**  Structural work must
keep the recorded gates and byte-identical output for every mode it touches:

```sh
# Reference-corpus gates (need the refs/ clones, see tools/refresh-refs.sh):
python3 tools/golden-corpus.py --corpus ../refs/engines/pdfium/testing/corpus   # raster MAE
python3 tools/xfa-page-gate.py --corpus ../refs/engines/pdfium/testing/corpus/xfa_specific \
    --baseline tools/xfa-page-baseline.json                                    # strict XFA pages
python3 tools/text-corpus.py --corpus ../refs/engines/pdfium/testing/resources # line text
# Gates that run in this checkout without refs/:
python3 tools/sdk-consistency.py   # every wasm binding is declared (69 methods / 67 runtime, 6 functions / 5)
tools/reader-smoke.sh              # reader dev server + CDP smoke; the exit code is the result
torcular manifest <f>              # byte identity, per page content hash
```

Local run of the workspace library tests (`cargo test --workspace --exclude
torcular-harfbuzz --lib`): display 47, docmodel 5, engine 3, freetype 7, js 11,
layout 122, render 100, typeset 11, web 51, write 272, xfa 140 all green;
content 545 pass with the 3 known environment failures (2 expired OCSP
fixtures, 1 CJK family alias) and syntax 55 pass with the known Windows
lazy-source failure.

A perf change additionally ships the same manifest hashes (no output drift)
plus a before/after wall-clock and RSS number on the fixed pair
`2202.05262.pdf` (text/search) and `9_shapes.pdf` (render).  `perf-lint.toml`
stays ratcheted at the current baseline; new findings fail the gate.

**R2 — one implementation per capability, per layer.**  A capability has
exactly one public entry point in the layer that owns it.  The change that
introduces a second implementation must delete the first in the same commit.
The duplications this rule currently outlaws are listed in §1.

**R3 — fix at the owning layer.**  Every defect names the invariant that was
violated and adds the regression test **at that layer**, not at the call site
that exposed it.  A call-site special case is rejected in review, even when it
turns a gate green.

**R4 — escalate when the fix shape repeats.**  Three call sites with the same
shape mean the abstraction is missing: hoist it first, then re-apply.  Known
cases: text matching policy (CLI + wasm), "open → mutate → save" (9 entry
points), "layout text into an appearance stream" (5 generators).

**R5 — acceptance precedes implementation.**  A task may not start without:
oracle (reference/tool/fixture), metric, threshold, and the exact gate command
that will be run.  `TBD` as a threshold means the task is not ready.

## 1. Structural facts this plan is built on (evidence)

| observation | evidence |
| --- | --- |
| Two host front-ends, both on the engine facade | `crates/torcular-cli/src/main.rs` is 422 lines plus `src/commands/{support,render,inspect,text,edit,translate}.rs`; `crates/torcular-web/src/lib.rs` is 133 lines plus per-call-path modules; neither host opens or saves a PDF outside `torcular-engine` (A2) |
| One open-mutate-save pipeline | every writer ends in `EditTransaction::save_document` (`write/src/edit.rs`); the engine exposes them as typed requests (A3) |
| Three parallel annotation representations | read: `Annotation`/`LinkInfo`/`WidgetInfo` (wasm `sdk/torcular.d.ts`); write: `FreeTextAnnotation`, `InkAnnotation`, … (`annotation.rs`); content: `PageWidget`, `FormField` (`forms.rs`) |
| Appearance generation, now with an edit-time regeneration hook | `content/src/interp/appearance.rs` (`generate_text_field_appearance` and the widget text emitter); `write/src/annotation.rs` (`generate_free_text_appearance*`); `write/src/formfill.rs` (`generate_widget_appearance`, `widget_appearance_stream`); `annot_model::AnnotEdit { regenerate_appearance }` rebuilds the AP on edit |
| One search engine | `torcular-layout/src/search.rs` (`search_page`/`search_text_page` with `SearchPolicy`); the CLI `search` command and the wasm `search_hits_impl` both call it |
| Two document loaders | native `LazyDocument` (`torcular-syntax/src/lazy.rs`) and wasm `PdfLoader` (`append`/`append_at`/`missing_ranges`) |
| Page tree has one writer | `torcular-write/src/pages.rs` plus `Document::{extract,merge,remove,rotate,move}_pages` on the facade (A4/T1); reads still come from `document_info` |
| Errors are typed at the boundary | `torcular_syntax::EngineError { kind, context, detail, source }` (A1); the layer error enums remain implementation details behind `From` |
| Render has a cancellable job seam | `torcular-render/src/job.rs`: `RenderJob` with `JobState`, `cancel`, progress and band scheduling (T8) |

## 1b. Oversized-unit refactors (complete)

`torcular-cli/src/main.rs` (10,176 lines) now holds only `USAGE`, the dispatch
and module wiring (422 lines); command bodies and their tests live in
`src/commands/{support,render,inspect,text,edit,translate}.rs`.
`torcular-render/src/cpu.rs` (10,127 lines) is now `src/cpu/` with `api.rs`,
`draw.rs`, `image.rs`, `geometry.rs` and per-area test files.
`torcular-content/src/interp.rs` (28,857 lines) is now `src/interp/` with
`api`, `run`, `ops`, `text`, `resources`, `appearance`, `color`, `util` and six
test modules.
`torcular-xfa/src/layout.rs` (8,924 lines) is now `src/layout/` with the
Builder split into `flow`, `repeat`, `table`, `leaf`, `field`, plus `xml`,
`widgets` and `tests`.
`write/src/translate.rs` (8,264), `content/src/font.rs` (6,775),
`display/src/cmyk.rs` (6,658) and `web/src/lib.rs` (5,680) are split the same
way (translate/ by stage, font/ by method family, cmyk/ by lookup plane,
web/ by wasm call path).

All moves are mechanical (visibility widened, asset paths fixed) and keep the
behaviour and test counts.  The largest module is now `interp/appearance.rs`
(5,632 lines of cohesive generated-appearance emitters); the largest files are
test modules (`interp/tests.rs`, `cpu/tests.rs`), cohesive by nature.  New
capability goes into the narrowest module that owns it, never back into a
growing file.
## 2. ARCH-TODO

Each item states the root cause, the target shape, what it deletes, and its
regression proof.  **No feature work starts in an item's area before it lands.**

### A1 — Error and diagnostic taxonomy *(no dependencies)*

- **Root cause.**  Model errors are `String` values or a dozen ad-hoc enums, so
  every higher layer re-parses text to decide anything and the wasm adapter
  stringifies again.  This is why typed failures cannot cross the facade.
- **Target.**  One `EngineError { kind: ErrorKind, context: Option<&'static str>, source: Option<Box<dyn Error>> }`
  with `ErrorKind` (Parse, Encryption, Unsupported, InvalidInput, Io,
  Render, Edit, Limit).  Barcode/codec enums collapse into `InvalidInput`
  payloads.  No `Result<_, String>` at a crate boundary.
- **Deletes.**  the 10 `*Error` enums' public surface; `map_err(|e| e.to_string())` chains.
- **Acceptance.**  `cargo test --workspace --release` green; gate scripts
  byte-identical; a new `errors.rs` unit test that every public entry point
  returns `EngineError` (compile-time, via a trait-bound test).

### A2 — Engine facade (`torcular-engine`) *(needs A1)*

- **Root cause.**  CLI and wasm each assemble the same pipeline; a feature
  added to one is missing in the other, and fixes get patched twice (R2/R4).
- **Target.**  A library crate with `Document`, `Page`, `Query`, `Edit`,
  `Save` and `Viewer` types; CLI arms and wasm methods become ≤10-line
  adapters.  No engine logic in the hosts.
- **Deletes.**  duplicated open/render/extract wiring in `main.rs` and
  `torcular-web/src/lib.rs`; the SDK keeps only marshalling.
- **Acceptance.**  CLI output byte-identical for every command on the fixture
  corpus (manifest + `text --json`/`--map`/`--chunks` diff); wasm `sdk`
  methods keep their names and payload shapes (`torcular.d.ts` unchanged);
  `main.rs` under 2000 lines, no `torcular_*::` calls outside the adapter.

### A3 — Edit transaction and a single save pipeline *(needs A1)*

- **Root cause.**  Each writer re-implements load → mutate → serialize and its
  own cache invalidation; incremental vs full save is decided per feature.
  This is the reason a page-tree edit has nowhere to live.
- **Target.**  `DocumentEdit` (ordered mutations: content append/splice,
  object set/remove, page dict change, annotation change, metadata change)
  executed by one `apply(&mut Document, Edit)`, then one `save(SaveMode::{Full,
  Incremental})`.  Mutations own their cache/data-availability invalidation.
- **Deletes.**  the seven `write_with_*` + two `write_xfa_pages*` entry points
  become thin wrappers over the transaction, then are removed.
- **Acceptance.**  For every existing write path: output byte-identical
  (`torcular manifest`) to today's writer on the write fixtures; incremental
  mode still keeps the original prefix byte-for-byte; `cargo test --release`.

### A4 — Page tree model and writer *(needs A3)*

- **Root cause.**  There is no page-tree owner, so pages can only be appended
  to; page identity, inherited attributes, `/Parent` links, `/Annots` and
  destinations are handled ad hoc wherever they are needed.
- **Target.**  `PageTree` over the object graph: `import_pages`,
  `insert_page`, `remove_page`, `move_pages`, `rotate_page`, `extract_pages`,
  `merge`.  It owns `/Pages` reconstruction, inherited
  `/Resources,/MediaBox,/CropBox,/Rotate`, resource normalisation, annotation
  and link retargeting, named-destination and `/PageLabels` fix-up, and
  outline destination remapping.
- **Acceptance (this is the acceptance for T1 as well).**  On a 3-document
  fixture set: every untouched page keeps its `torcular manifest` hash;
  imported pages render at 72 dpi within the existing page tolerance of the
  source page (use `tools/pixel-diff.py`, threshold from the raster gate);
  every link/outline destination resolves to the same *content* after a
  reorder; T2 and the raster gate unchanged on unmodified documents.

### A5 — Single annotation model *(needs A3; AP work from A6)*

- **Root cause.**  Three representations and per-subtype constructors mean
  editing an existing annotation has no code path at all, and every new
  subtype costs four edits.
- **Target.**  One `Annotation { subtype, rect, quad_points, flags, colour,
  opacity, border, contents, author, uri, ap: Option<AppearanceSpec> }` with a
  subtype registry: parse from dict → edit → serialise → regenerate AP.  Reads
  (`Annotation`/`WidgetInfo`) and writes become views of the same model.
- **Deletes.**  per-subtype authoring structs; the read-side walkers.
- **Acceptance.**  Round-trip: parse → serialise an untouched annotation is
  byte-identical; every supported subtype's regenerated AP renders with
  `tools/raster-live-diff.py` MAE ≤ 0.001 against pdfium; editing `/C`, `/CA`,
  `/BS`, `/F`, `/Contents` on an existing annotation changes only those keys.

### A6 — Appearance emitter *(needs A3)*

- **Root cause.**  Five generators each lay out text, pick a face, compute
  metrics and emit a content stream.  Fixing a metric or a wrap rule in one
  leaves the other four wrong (R4).
- **Target.**  One `AppearanceBuilder`: text runs → wrapped lines → content
  stream (with `/Resources` dedup via the existing `ResourceCache`), plus the
  widget chrome (border, bevel, comb cells) as primitives.  FreeText, rich
  text, text widget, stamp and XFA widget appearances call it; XFA keeps its
  own layout but not its own emitter.
- **Deletes.**  `generate_free_text_appearance*`, `generate_widget_appearance`,
  `widget_appearance_stream`, `emit_widget_text` bodies.
- **Acceptance.**  Current AP fixtures render identically (manifest hash of the
  appearance stream, not just pixels); the `/RV` rich-text fixture and the
  CJK widget fixture keep their goldens.

### A7 — Content mutation kernel *(needs A3)*

- **Root cause.**  Content-stream surgery exists only inside translation
  (`strip_text_spans_in_place`, `append_content_stream`), so redaction,
  text edit and AP splicing cannot reuse it and would grow their own copies.
- **Target.**  `ContentEdit` primitives over an operation list: delete
  operations by predicate, insert at a page-space point, wrap/unwrap marked
  content, dedupe resources, renumber MCIDs.
- **Acceptance.**  Translation output byte-identical after the kernel absorbs
  `strip_*`; a synthetic redaction test shows the removed span is absent from
  both the stream and the text layer.

### A8 — Query layer *(needs A1; independent of A3)*

- **Root cause.**  Text/line/region extraction exists per caller and search
  policy is duplicated (CLI vs wasm) with two different matching rules; a
  change to matching cannot be made once.
- **Target.**  `PageQuery`: chars (unicode, box, origin, font), runs, lines,
  regions, `search(policy)` with `{match_case, whole_word, regex, diacritics,
  page_range}`, bounded text, plus a resource/image inventory.  CLI, wasm,
  GUI and `translate` consume it.
- **Deletes.**  `search_hits_impl`, CLI matcher, ad-hoc image walkers.
- **Acceptance.**  `search` output on 20 fixtures matches pdfium's
  `FPDFText_FindStart` hit sets (case-sensitive, whole-word, and plain); text
  JSON modes stay byte-identical; wall clock on `2202.05262.pdf` ≤ 1.05× today.

### A9 — Render job protocol *(no dependencies)*

- **Root cause.**  Band scheduling exists but is internal to one call, so a
  host cannot cancel, poll, or receive partial results; progressive rendering
  and viewer responsiveness therefore cannot be added without a second
  scheduler.
- **Target.**  `RenderJob { spawn, poll, cancel, deadline, bands() }` with a
  tile protocol shared by native CPU, GPU and wasm; the existing PERF-1
  scheduler becomes its implementation.
- **Acceptance.**  Final bitmap byte-identical to the synchronous render for
  every gate page; a cancelled job returns within one band; `9_shapes` and the
  829-page gate keep their timings.

### A10 — Loader, byte ranges and linearisation *(needs A1)*

- **Root cause.**  Two loaders with different capabilities; nothing reads
  `/Linearized`, so a browser host cannot ask "which bytes first".
- **Target.**  One `Source` trait (complete, range, streaming) with
  `needed_ranges()`; `LazyDocument` and the wasm `PdfLoader` become its
  adapters; a `/Linearized` hint reader feeds `needed_ranges()`; a
  `RecoveryPolicy { Strict, Scan }` flag keeps today's spec-strict default.
- **Acceptance.**  Linearised fixture loads with ≤ 2 range requests in the
  hint order; non-linearised files behave exactly as today (manifest
  identical); `RecoveryPolicy::Strict` keeps rejecting PARSE-1 fixtures.

### A11 — Metadata and XMP model *(needs A3)*

- **Root cause.**  Metadata is read-only and split between `/Info` and XMP
  readers; writing it would create a second reader.
- **Target.**  one `Metadata` model (both sources, precedence recorded),
  `read()`, `write(Edit)`.
- **Acceptance.**  Round-trip leaves untouched keys byte-identical; a written
  XMP packet validates with veraPDF (`refs.lock` `verify/veraPDF-*`); pdfium
  reads back the same values.

### A12 — Signature creation seam *(needs A3)*

- **Root cause.**  Verification is deep but signing has no home; adding it per
  host would duplicate ByteRange/IncrementalSave logic.
- **Target.**  `sign(document, provider, options)` building `/ByteRange`,
  the CMS blob, and an incremental save through A3.
- **Acceptance.**  torcular's own verifier accepts the output; pdfium and
  `openssl smime -verify` also accept; the signed file's preceding bytes are
  unchanged (incremental property).

### A13 — Optional `edit` build feature, PdfCraft-aligned *(needs A3; coordinates A4/A5/A6/A7/A11/A12)*

- **Root cause.** Editing code currently compiles unconditionally into the
  default reader/writer/wasm build and is spread across `torcular-write`,
  `torcular-engine`, `torcular-cli` and `torcular-web`.  PdfCraft demonstrates
  the full editor surface (30+ crates: `cos`, `content`, `edit`, `engine`,
  `render`, `fonts`, `forms`, `xfa`/`xfdf`, `redact`, `sign`, `preflight`,
  `optimize`, `annot`, `measure`, `compare`, `ocr`, `ui-egui`), but Torcular
  must keep the default reader/wasm lean and the optional features orthogonal.
  Without one feature boundary every edit API either leaks into default builds
  or grows per-operation feature flags.
- **Target.** One Cargo feature named `edit`, **default off**, forwarded
  `torcular-write` → `torcular-engine` → `torcular-cli` / `torcular-web`
  (and wasm SDK declarations).  The base `torcular-write` keeps only
  serialization, incremental update, content-stream primitives and
  translation write-back; the edit library modules are compiled only with
  `edit`: A3 transaction/save/snapshot, A4 page-tree organize, A5/A6
  annotation model + authoring + appearance regeneration, A7 content
  mutation/redaction, forms fill/flatten/field edit, metadata/attachments/XFDF
  write, signature creation (verification stays core), optimize/compaction and
  preflight/audit.  `xfa` and `js-qjs` stay independent optional features;
  `edit` never enables them implicitly.  One feature bundles every edit module;
  modules inside it are plain Rust modules, never one Cargo feature per
  operation.  Hosts compile out/reject edit commands and bindings without
  `edit` with an explicit feature error, and the SDK documents conditional
  edit methods.
- **Alignment matrix (PdfCraft surface → Torcular `edit` scope).**

  | PdfCraft surface | Torcular target | Feature/scope | Current status / gap |
  | --- | --- | --- | --- |
  | `cos` + `content` + `edit` | object/content edit transaction, COW/snapshot, byte-span splice, incremental save | `edit` (A3/A7; shared kernel also used by translation) | primitives exist in `torcular-write` (`EditTransaction`, `content_edit`, translate spans); Cargo gating and public edit API normalisation pending |
  | `engine` + `render` | facade + renderer | core `torcular-engine`/render; edit methods gated | core exists; split edit methods behind `edit`, keep reader methods default |
  | `fonts` | font parse, subsetting, embedding | core + base writer | exists; editing font operations share the same subsetting path, no duplicate editor font stack |
  | `forms` | AcroForm fill/flatten/field/widget edit | `edit` | fill/flatten exists unconditionally; move field-edit surface behind `edit`, keep read model core |
  | `xfa` / `xfdf` | XFA packets/dynamic scripts + XFDF import/export | `xfa` feature + `edit` (XFDF write/import) | `xfa` exists; XFDF exists unconditionally; XFDF/write side to gate, XFA stays orthogonal |
  | `annot` | annotation read model + authoring/edit/AP regeneration | read model core; authoring/edit in `edit` | model/AP/subtypes exist; gate authoring/edit APIs; keep reads available to reader |
  | `redact` | text/image/annotation/object redaction | `edit` (A7) | exists in `torcular-write`/CLI; gate |
  | `sign` | signature create (verify core) | `edit` for creation; verification default | verification deep and landed; creation exists but is currently unconditional; PAdES-B vs C/LT profile decision remains |
  | `preflight` / audit | PDF/A preflight-lite/audit reports | `edit` (P2) | implemented (`preflight.rs`, profiles audit/pdfa-1/2/3, stable finding codes, CLI `preflight`, wasm `preflight`); fixture oracle covered by write/CLI tests; full veraPDF oracle remains external/known differences |
  | `optimize` | full rewrite/compaction/object streams/linearization/size | `edit` (P2; base full/incremental write stays core) | implemented (`optimize.rs`: GC, stream dedupe, Flate compression, object/xref streams, no-growth fallback; `linearize.rs`: Annex F linearized layout + hint stream with `--linearize`/wasm option; CLI/wasm `optimize`); `tricky.pdf` render byte-parity + size gate + pdfium/poppler/mutool linearized-output smoke |
  | `measure` / `compare` | document measure / compare | non-goal of engine (outside `edit`) | recorded non-goal; revisit only by explicit scope change |
  | `ocr` | OCR pipeline | external non-goal | engine consumes text layer; OCR is a separate host/pipeline |
  | `ui-egui` | editor UI | consumer product; no UI in engine | optional `edit` is a library; reader/editor UIs live in consumer repos |
  | 3D/PRC/rich media | — | non-goal | unchanged |

- **Deletes / guards.** No edit subcommand, wasm binding or edit-only jump in
  the default build; no edit-only dependency in the default dependency graph;
  no second save path (everything ends in A3/`EditTransaction`); no per-edit
  Cargo feature proliferation.  The default reader/writer/translation path
  stays byte-identical.
- **Acceptance.**
  1. Default build diff: `cargo tree`/binary/wasm inspection shows no
     edit-only dependencies, symbols or CLI/web edit entry points; all existing
     default tests, raster/text/XFA gates and wasm size budget unchanged.
  2. Feature matrix: `cargo test -p torcular-write --features edit`,
     `cargo test -p torcular-engine --features edit`,
     `cargo test -p torcular-cli --features edit`,
     `cargo test -p torcular-web --features edit` (plus
     `edit,xfa` and `edit,js-qjs` combinations) is green;
     `tools/sdk-consistency.py` passes with conditional declarations.
  3. PdfCraft-alignment gates: page operations round-trip manifest/geometry;
     form/annotation regenerated AP renders against pdfium with existing
     MAE ≤ 0.001 tolerance; redaction leaves no text hit and paper-white
     pixels; metadata/attachments/XFDF round-trip; signing self-verifies and
     verifies with pdfium/openssl while preserving the incremental prefix;
     preflight/audit matches its fixture oracle (veraPDF/known differences);
     optimize output stays inside render gate and does not grow size.
  4. Incremental edits keep untouched bytes byte-identical; wasm edit build is
     measured separately and never enters the default bundle.

- **Implementation addendum (2026-12-28).** `edit` is wired end-to-end
  (`torcular-write/edit` → engine → CLI/web; `torcular-gui` enables it through
  the workspace patch): default builds compile out edit-only dependencies
  (signing/XML), modules and wasm bindings; CLI returns explicit
  `built without edit feature` errors; web SDK marks edit methods
  `@requires edit`.  `EditTransaction`/save remains shared with translation/XFA
  write-back, and shared annotation/formfill/metadata internal helpers plus
  web pending-edit fields stay in the base build by design.  Feature tests:
  write 212 default / 357+1 ignored edit; engine 4 / 7; CLI 106 / 115;
  web 45 / 102 / edit+xfa 106 / edit+js-qjs 112; perf-lint 0; sdk-consistency
  172/163.  P2 preflight/optimize are now implemented as well (see the
  dated TODO entry): write edit 369+1 ignored, engine edit 8, CLI 6 new
  integration tests, web edit 103 / edit+xfa 107 / edit+js-qjs 113,
  sdk-consistency 174 facade methods; optimize render-parity and no-growth
  gates pass, preflight fixture oracle covers the lite profiles.  Remaining
  follow-ups are non-gating: full veraPDF oracle (tool not installed here).
  Linearized output generation is now implemented (`linearize.rs`,
  optimize `--linearize` / wasm `linearize` option) and validated with
  pdfium/poppler/mutool; the writer keeps every object in the first-page
  section so one linear range covers the document.

## 3. TODO (feature items)

| id | feature | needs | acceptance (oracle / metric / threshold) |
| --- | --- | --- | --- |
| T1 | page operations: import, merge, split, extract, delete, rotate, reorder | A4 | see A4; plus `torcular pages` CLI round-trip on 3 docs |
| T2 | annotation subtypes: Note, Underline, StrikeOut, Squiggly, Square, Circle, Line, Polygon, PolyLine | A5, A6 | each subtype: pdfium `tools/raster-live-diff.py` MAE ≤ 0.001; reopen shows the subtype and `/AP` |
| T3 | edit existing annotations (`/C`, `/CA`, `/BS`, `/F`, `/Contents`, rect) | A5 | only the edited keys change (object diff); regenerated AP renders ≤ 0.001 |
| T4 | search policies: match-case, whole-word, range, bounded text, char hit | A8 | hit sets equal pdfium on 20 fixtures; ≤ 1.05× time on `2202.05262` |
| T5 | `/Info` + XMP write | A11, A3 | veraPDF pass on 5 fixtures; pdfium reads back equal values |
| T6 | attachment add/remove/extract | A3 | name-tree correctness; reopen lists the same names; extracted bytes hash-equal |
| T7 | image extraction (all XObjects incl. masks/smask, indexed, ICC) | A8 | extracted PNG vs pdfium `FPDFImageObj_GetRenderedBitmap` MAE ≤ 1/255 |
| T8 | progressive render callback | A9 | final bitmap identical; first band within deadline; cancel ≤ 1 band |
| T9 | linearised loading / needed-ranges | A10 | ≤ 2 requests on a linearised fixture; identical result otherwise |
| T10 | signature creation (PAdES basic) | A12 | self-verified + pdfium + openssl; incremental prefix unchanged |
| T11 | redaction apply (content + annotations removal) | A7, A5 | no text hit remains under any quad; pixels are paper-white; manifest of removed objects |
| T12 | CLI/web parity sweep | A2 | every command has an SDK method (or a documented reason); no engine code in hosts |
| T13 | optional `edit` build feature + PdfCraft alignment boundary | A13, A3 | default build has no edit symbols/deps; `--features edit` matrix green; A13 alignment gates pass; CLI/web/sdk expose edit methods only with the feature |

## 4. Construction order

```
A1 errors ─┬─> A2 facade ──────────────────────────────> T12
           ├─> A3 edit/save ─┬─> A13 edit feature ──────> T13
           │                 │      ├─> A4 page tree ──> T1
           │                 │      ├─> A6 AP emitter ─> A5 ───> T2, T3, T11(A7)
           │                 │      ├─> A7 content kernel ─────> T11
           │                 │      ├─> A11 metadata ──────────> T5, T6
           │                 │      └─> A12 signatures ────────> T10
           ├─> A8 query ────────────────────────────────> T4, T7
           └─> A10 loader ──────────────────────────────> T9
A9 render job (no deps) ────────────────────────────────> T8
```

All T1/T2/T3/T5/T6/T10/T11 edit surfaces and the writer-side editing APIs are
inside the single `edit` build feature; T4/T7/T8/T9/T12 reader/infrastructure
items stay in the default build.  `xfa` and `js-qjs` remain independent
optional features and are never turned on by `edit`.  A13 lands before new
edit-facing API work; existing unconditional edit APIs are migrated behind the
feature without changing default output.

Phases, each ending in a green gate run:

- **P0 — A1.**  One commit family, no behaviour change.  Gate: full tests +
  the four gate scripts.
- **P1 — A3** (critical path) **∥ A8, A9, A10** (independent lanes).  A3 must
  land before any page/annotation/redaction work starts; until then those
  features wait rather than grow a fourth save path.
- **P2 — A2.**  Mechanical move of the hosts onto the facade, after the
  facade has real `Edit`/`Save`/`Query` to expose.  Rule: from here on a new
  CLI command without an engine method is rejected.
- **P3 — feature lanes.**  A4→T1, A6→A5→(T2, T3), A8→(T4, T7),
  A9→T8, A10→T9.  These may run in parallel; they touch disjoint crates.
- **P4 — write-side extensions.**  A11→(T5, T6), A7→T11, A12→T10.

Do **not** start T2/T3/T11 before A5/A6, do not start T1 before A4, and do not
add a second writer for any of them "temporarily".

## 5. Where the performance work lives (constraint 1)

Perf is not a separate backlog; it is the acceptance of the structural item
that creates the single code path:

| perf item | owned by | measure | guard |
| --- | --- | --- | --- |
| one-pass page query (no second extraction per caller) | A8 | wall clock + RSS on `2202.05262.pdf` text/search | manifest/JSON byte identity |
| band job reuse for viewport/tiles, no re-decode | A9 | `9_shapes` 1.30→0.72s baseline preserved; tile path ≤ sync path | final bitmap identical |
| save only what changed; incremental by default where legal | A3 | write time and output size on translate/annotate fixtures | prefix bytes unchanged in incremental mode |
| one AP emitter, no per-call font metrics | A6 | form-heavy fixture render time | AP stream byte identity |
| storage/interning (extend `ResourceCache`) | A5 | RSS on the 1000-widget fixture | same rendered output |

Each perf claim is recorded with the two numbers and the gate command in the
same note that records the merge (`docs/02-acceptance.md` style).

## 6. Out of scope

3D/PRC, rich media, measure/compare, OCR, editor UI / egui workbench,
PdfCraft's application-only surfaces, a dedicated print pipeline, encryption on
write, annotation editor UI.  Dynamic XFA/FormCalc lives in the independent
optional `xfa` feature (not in the default build), and redaction *editing UI*
is a consumer concern.  The four accepted reference differences stay accepted.

## 7. Open decisions that block scheduling

1. **Facade crate name and semver policy** (`torcular-engine` vs `torcular-api`)
   — decides A2's packaging, not its design.
2. **`RecoveryPolicy::Scan`** — accepting damaged files is a product decision
   that changes gate counts; A10 only provides the flag, not the default.
3. **Signature profile** — PAdES-B is the smallest useful target; C/LT need
   timestamps and OCSP responses written into the DSS (A12 scope question).
