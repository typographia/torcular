# 00 — Goal

**Torcular** (Latin: a press) is the project name.  It is the press that
renders a page and the press that writes it back.

## What this is

A pure-Rust PDF engine with four products over one object model, the fourth
an optional build feature:

1. **Reader** — parse the file, resolve the page tree and resources, execute
   content streams, and produce a device-neutral display list plus a
   translation-ready layout tree.
2. **Renderer** — rasterise the display list at a requested viewport, with a
   backend-neutral interface.  The first backend is CPU; a GPU backend is
   additive.
3. **Writer** — serialise the object graph, support full rewrites and
   incremental updates, and expose content-stream editing for translation.
   The base writer ships in the default build.
4. **Editor (optional `edit` build feature, off by default)** — the
   PdfCraft-aligned editing library over the same object graph: edit
   transactions, page-tree organisation, annotation authoring, form editing,
   content mutation and redaction, metadata/attachments/XFDF writes, signature
   creation, optimize and preflight.  It is a library surface, not an editor
   UI, and is compiled out of the default reader/wasm build.

The reference implementations are pdfium and pdf.js; PdfCraft is the
behavioural reference for the **editing surface and feature organisation**.
They are **behavioural references**, not the specification and not oracles for
geometry/raster/text.  ISO 32000-1/2 is the specification.  When the references
disagree, the specification wins and the divergence is recorded as a known
difference (docs/02-acceptance.md).

## Why a new engine

The immediate use case is **layout-preserving translation**:

- extract text with precise glyph origins, advances, baselines, matrices and
  font metrics;
- group glyphs into runs, lines and blocks without losing the source geometry;
- translate blocks, then place the translated text back by baseline and
  advance, not by centring it in a bounding box;
- write the result as an overlay, as an in-place content-stream edit, or as a
  rebuilt page.

pdfium and pdf.js can extract text, but neither exposes a stable, serialisable
layout IR designed for this write-back loop.  A Rust engine can also be a
library with multiple instances per process, no globals, deterministic output
and a wasm build.

## In scope

| Area | Scope |
|---|---|
| Syntax | PDF 1.7 and PDF 2.0 objects, xref tables and streams, object streams, filters, encryption |
| Document | page tree, resources, fonts, CMaps, ToUnicode, images, colour spaces, optional content |
| Content | text state, graphics state, paths, clipping, images, Form XObjects, patterns, shadings |
| Layout | glyph/run/line/block IR in PDF user space, reading order, source spans |
| Render | CPU raster backend; deterministic viewport transform; text and path rendering |
| Write | full rewrite, incremental update, object streams, content editing, font subsetting (default build keeps only what reading and translation write-back need) |
| Editing (optional `edit` build feature) | PdfCraft-aligned editing library, off by default: edit transaction/snapshot and incremental save, page-tree organisation (import/merge/split/extract/delete/rotate/reorder), annotation model/authoring/AP regeneration, AcroForm fill/flatten/field editing, content mutation, redaction, metadata/XMP/attachments/XFDF write, signature creation, optimize and preflight/audit. No editor UI. |
| Translation | overlay, in-place and reflow modes; fit and collision metrics |
| Platform | native Linux/Windows and wasm32; macOS explicitly unsupported; no C toolchain in the core; no global state; web adapters for Canvas2D, WebGL2 and later WebGPU |
| Optional semantics | sandboxed PDF JavaScript through QuickJS (`js-qjs`) or the host/browser runtime (`js-browser` on wasm; `set_js_provider`), XFA (`xfa`, static first and bounded dynamic FormCalc/scripts), and the editing library (`edit`); all off by default and outside the core. `edit` is independent of `js-qjs`/`js-browser`/`xfa` and never enables them implicitly. |
| Canonical output | deterministic raster output and, as a long-term goal, byte-identical PNG/display-list output from a canonical backend |

## Out of scope (deliberately, for now)

| Area | Why |
|---|---|
| JavaScript in the default build | The default reader must not run arbitrary JS.  The optional `js-qjs` feature runs a sandboxed QuickJS with no network, filesystem or DOM access; the opt-in `js-browser` wasm feature delegates to the embedder's JS realm and requires an isolated worker/CSP for untrusted files. |
| XFA in the default build | XFA is a separate XML UI stack.  The optional `xfa` feature starts with read-only rendering of static XFA packets; dynamic XFA editing is not promised. |
| 3D annotations, movies, sound | Not needed for page rendering. |
| OCR | A separate pipeline.  The engine consumes the text layer; OCR produces one. |
| Full PDF/A authoring | Validation is in scope (veraPDF), authoring is not. |
| Byte-identical rendering across unrelated backends | The practical gate remains SSIM/IoU.  Byte identity is a separate canonical-backend goal, not a requirement for every GPU/browser backend. |
| Byte-identical PDF output | Timestamps, object numbering and compression make this the wrong contract.  Round-trip semantics and incremental preservation are the contract. |
| Editor UI / desktop workbench | The PdfCraft-aligned editing engine is the optional `edit` build feature (a library).  A GUI/editor workbench is a consumer product, like the reader UI. |
| PdfCraft non-editor app surfaces (measure, compare, OCR, 3D) | Kept as non-goals of the engine: measure/compare/OCR/3D/rich media are outside the reader+translation+editing library; OCR stays an external pipeline. |

## Success

- **Geometry**: on the corpus, at least 99% of glyphs agree with pdfium's
  `FPDFText_GetCharOrigin` and `FPDFText_GetMatrix` within 0.01 pt; every
  outlier is classified in `known_differences.toml`.
- **Pixels**: at 144 dpi, SSIM ≥ 0.995 and text-mask IoU ≥ 0.98 against
  pdfium, with anti-aliasing slack.
- **Writer**: read → write → read preserves the page tree, text geometry and
  annotations; an incremental update leaves every untouched byte untouched.
- **Translation**: translated lines stay inside their source block at the
  chosen fit policy; overflow, collision and baseline error are reported on
  every build.
- **Editing (optional)**: the default reader/writer/wasm build compiles
  without edit code or edit-only dependencies; `--features edit` (propagated
  through write/engine/CLI/web) enables the PdfCraft-aligned editing library.
  Edit gates cover page operations, annotation/form authoring and appearance
  regeneration, redaction, metadata/attachments/XFDF write, signature creation,
  optimize and preflight with semantic round-trips, incremental prefix
  preservation, pdfium render tolerance and veraPDF where applicable.
- **Library**: two engines in one process, no globals, `cargo test` on native
  and `wasm32-unknown-unknown`; CPU tiles render a 100-page document in a web
  worker, with WebGL2/WebGPU as optional compositors.
- **Canonical output**: T7 byte-identical PNGs from the canonical wasm32 CPU
  backend on a small corpus.
- **Optional semantics**: `js-qjs`, `xfa` and `edit` are off by default and
  never make the core reader depend on a C toolchain or a browser.

## Non-goals that people will ask about

- Not a drop-in replacement for pdfium's C API.  A compatibility shim can be
  added later; it is not the design centre.
- Not a PDF editor UI.  The PdfCraft-aligned editing engine is the optional
  `edit` library feature; a viewer/editor UI is a consumer.
- Not a text extractor only.  Rendering and writing are first-class, because
  translation needs both the geometry and the output.

## Delivery status snapshot (2026-12-29)

> 详细历史归档见 `docs/notes/archive/`，当前任务清单见 `docs/notes/TODO.md`、`docs/notes/alignment-vs-pdfcraft-pdfblood.md` 与 `docs/notes/reader-todo-and-arch-todo.md`。

### 已交付
- [x] Reader：PDF 1.7/2.0 解析、增量/xref stream、流式/惰性加载、结构树/OCG/表单/XFA 读取。
- [x] Text/Layout：字体/CMap/ToUnicode、bidi/竖排/阅读顺序、item 文本层、搜索与翻译 IR。
- [x] Renderer：CPU 解析式 AA、完整图形/颜色/图像/透明组/软蒙版/着色与 DisplayList/GPU 后端。
- [x] Writer：full/incremental 写回、内容流编辑、字体子集、签名保留与线性化输出。
- [x] Editor（可选 `edit`）：页面/注释/表单/redaction/sanitize/optimize/preflight/XFDF/签名与 LTV。
- [x] Translation：overlay/in-place/reflow/dual、布局 QA、shaping/TeX 辅助与外部 OCR/版面 provider 契约。
- [x] Optional semantics：有界 `js-qjs`/`js-browser`、`xfa` 静态+有界动态脚本、`edit` 独立 features。
- [x] Platform：native Linux/Windows、wasm32、web worker/查看器、WebGL2/WebGPU、T7 canonical 输出。
- [x] Verification：bearer corpus/raster/text/XFA/translation/fuzz/perf-lint/sdk-consistency/wasm 门禁与已知差异登记。

### 仍需推进
- [x] 渲染与 GPU 剩余参考对齐收敛（opt-in GPU `a11y_160f` 0.9914、DCT/ICC memo、tiling/stencil 决策见 `known-differences.md`）。
- [x] PS VM/JIT 与 PubSec/JS/文本层剩余边缘收敛（bounded JIT/VM-only 与 PubSec 诊断边界）。
- [x] Redaction/optimizer 深层边缘与加密输入单步重保护（含 linearization/optimizer 决策记录）。
- [x] PDF/A 完整 veraPDF 边界记录、wasm 签名身份 callback 与 XFA/TIFF/FormCalc 剩余项闭合。
- [x] 查看器跨线程取消与 GUI-3 连续视图 overlay/跨页选区完成；分发打包、常驻 fuzz ≥100h 与调研项记录为外部/opt-in 边界。
