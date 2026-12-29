# 04 — Roadmap（归档文件）

> **归档文件**：本文件保存 2026-12-29 压缩前的完整里程碑与状态记录，仅作长期追溯；当前路线见 `docs/04-roadmap.md`。

Every milestone has a measurable exit criterion.  No milestone is "80% done".

**Status 2026-11-03:** repository scaffold; `torcular-syntax` is a vendored
`lopdf` fork behind a facade; the layout/geometry skeleton, Allium specs and the
reference-pin tooling exist.  `torcular info` now walks the page tree, resolves
inherited page attributes and prints page count, MediaBox/CropBox, Rotate and
UserUnit.  M0 is not complete: other legacy CMaps, the full 400-document C1
comparison (now 155 pdfium pass / 6 pdf.js-confirmed / 1 known / 238 skips) and the
parser fuzz target remain.

## M0 — Syntax, objects, xref, page tree

- Lexer and object parser: numbers, names, strings, arrays, dictionaries,
  streams, references.
- xref tables and xref streams, object streams, free lists, trailer chain,
  `/Prev`, `/XRefStm`.
- Filters: Flate, LZW, ASCIIHex, ASCII85, RunLength; predictors.
- Page tree: inheritance of `/Resources`, `/MediaBox`, `/CropBox`, `/Rotate`,
  `/UserUnit`.
- CLI: `torcular info FILE` reports version, page count, page boxes, encryption
  version/revision/key length and permissions.  Reading commands accept
  `--password`; empty user passwords are decrypted during load.
- Fuzz target for the parser; no panic on malformed input.

**Exit:** every PDF in C1 parses; page count and page boxes match pdfium; the
parser survives the fuzz corpus without a panic.

## M1 — Content interpreter, fonts, text layout

**Status 2026-11-03, first slice:** text state (`Tf`, `Tc`, `Tw`, `Tz`, `TL`,
`Ts`, `Tr`), text positioning (`Td`, `TD`, `Tm`, `T*`), `Tj`/`TJ`/`'`/`"`,
simple-font `/Widths`, Type0/CID `/W` + `/DW`, `/ToUnicode`, predefined
`UniGB-UTF16-H/V`, `90ms-RKSJ-H/V`, `90pv-RKSJ-H/V` and `GBK-EUC-H` CMaps, vertical `/W2` origins, Adobe collection CID→Unicode fallback and
`LayoutPage` dumping are implemented.  `torcular text` extracts line text in
pdfium's visual order by default, or in the tagged structure tree's `/K` order
with `--order structure`; output is plain text, geometry JSON, or a
translation-map skeleton (`--map`), so the reader and the write-back path share
the same line keys.  `torcular search` returns matching lines with page and
geometry in either order.  See `docs/notes/text-order.md`.  `info`
reports `/Info`/XMP metadata and page labels, `outline` walks the bookmark
tree with resolved page numbers, `links` reports link-annotation rectangles
with URI, internal page or named/remote destinations, and `forms` lists AcroForm
field names, types, values, options and widget rectangles (plain or `--json`).
`attachments` walks `/Names /EmbeddedFiles`, decodes MIME/params, and can
save the embedded streams (plain or `--json`).  On
`tracemonkey.pdf` page 1 the first eight glyph origins match
`mutool draw -F stext` after the usual y-flip, and the `TJ` adjustments are
applied.  On `cidfont_cmap_overflow.pdf` the Type0 origins and advances match
`mutool` exactly.  Glyphs are grouped into runs, lines and blocks; word gaps
from `TJ` are preserved as synthetic spaces.  Vertical `/W2` placement now
matches pdfium for the predefined UTF-16-V CMap.  Column-aware reading order is
improved by matching each line against every open block (two-column
`tracemonkey.pdf` now groups into 7 blocks instead of 51); full bidi reordering
and other predefined CMaps remain.  Type3 works
through `/CharProcs`, `/FontMatrix` and `/ToUnicode`;
`embedpdf_chrome_type3_text` renders its CharProcs.

- Content lexer and operator dispatch; graphics-state stack (`q/Q`, `cm`).
- Text state: `Tf`, `Tfs`, `Tc`, `Tw`, `Tz`, `TL`, `Ts`, `Tr`, `Tm`, `Td`,
  `TD`, `T*`, `Tj`, `TJ`, `'`, `"`.
- Fonts: simple, Type3, Type0/CID, `/Widths`, `/W`, `/DW`, `/W2`, `/DW2`,
  `/FontMatrix`, CMaps, ToUnicode, non-embedded substitute resolution.
- `LayoutPage` dump: glyph origin, advance, matrix, bbox, font, direction.
- CLI: `torcular layout dump FILE --page N --json`.
- pdfium dumper and `layout-diff` (docs/05-oracle.md).

**Status 2026-11-04:** the first 400 C1 resources give 155 pdfium passes, 6
pdf.js-confirmed text-page cases, 1 known font-substitution case and 238
skips (0.00% unexplained fail ratio).  The full 836-document C2 geometry run
gives 405 pass, 0 fail, 11 pdf.js-confirmed and 1 known (419 skip).  The T2 text gate adds 38 passes, 0
failures and 62 skips on the first 100 C1 resources and 120 passes, 0 failures
and 80 skips on the first 200 C2 resources; the first 400 C1 text run is 158
pass, 0 fail, 242 skip; the full 836-document C2 text run
is 494 pass, 0 fail, 342 skip (2026-11-09).  Pure vertical text is compared through the
pdf.js `ttb` transform origin; RTL lines are reordered with the Unicode
Bidirectional Algorithm, while mixed vertical/horizontal pages stay skipped.  Run/line grouping now uses the effective font size after
the text matrix and CTM, which fixed scaled annotation appearance text
(`annotation_stamp_with_ap.pdf`).  Lines carry an explicit text-axis
orientation (`spec/text-flow.allium`), so rotated text is grouped on its own
baseline instead of being merged into horizontal lines; `rotated_text_90.pdf`
now separates the four 0°/90°/180°/270° runs.  Short raised marks in a smaller
face are merged back into the neighbouring line with a local, adjacency-checked
rule, fixing `en_foxit.pdf` without collapsing table rows in `example_048.pdf`.
Run ordering now uses the first painted glyph, which fixes the interleaved
duplicate line in `example_001.pdf`.  Lenient loading now accepts a table
trailer without `/Size` instead of falling back to a full-file scan, so a
`trailer` keyword inside stream payload cannot replace the real catalog
(`bug_493126_endobj_bug.pdf`).  Form XObjects now save and restore the full
graphics state instead of only the CTM and resources; a watermark form that
leaves an extra `q` no longer scales the header forms that follow it
(`1_10_watermark.pdf`).  Line grouping now keeps a scaled display effect in
one text object together, splits rotated labels that are far apart along their
writing axis, and the oracle compares the individual pdf.js items rather than
only their `hasEOL` groups; this cleared the last C2 text failures, including
`3bigpreview.pdf` and `path_7.pdf`.  The standard-font CID map fixed non-embedded
Identity-H `Arial`/`Times`/`Courier` text such as `Reader`.  The reference notes are in
`docs/known-differences.md`; pdf.js is authoritative when pdfium's text page
drops or duplicates runs.  Predefined `UniGB-UTF16-H/V`, `90ms-RKSJ-H/V`, `90pv-RKSJ-H/V` and
`GBK-EUC-H` CMaps are parsed for CID mapping, vertical `/W2` origins,
Shift-JIS/GBK decoding and `/W` lookup.  Adobe-Japan1/GB1/CNS1/Korea1-UCS2
reverse maps provide text for Type0 fonts without `/ToUnicode`.  Non-embedded fonts now resolve through explicit
`--font-dir`/`TORCULAR_FONT_DIRS` paths, installed platform fonts, or the
bundled Liberation Sans/Serif/Mono package.  Standard-14 advances stay
specification-defined; real fonts supply outlines and non-standard advances.

**Exit:** T1 passes on C1–C3: ≥99% of glyphs within 0.01 pt, all outliers
classified.  The first translation overlay prototype can be built from the
dump.

## M2 — Graphics, colour, images, display list

**Status 2026-11-03, first slice:** paths (`m/l/c/v/y/h/re`), fill/stroke,
fill rules, line width, gray/RGB/CMYK colours, `q/Q`/`cm` and the display list
are lowerered.  `torcular render --out page.png --dpi 144` rasterises with a
`tiny-skia` CPU backend.  Embedded TrueType and OpenType-wrapped CFF glyph outlines are drawn through
`skrifa`; bare Type1C and Type1 programs are parsed and executed through the
vendored-compatible `stet-fonts` path.  `arial_unicode_ab_cidfont` matches
`mutool`, `tracemonkey.pdf` renders Type1 text, and Type3 CharProcs are
executed through a small Type3 path interpreter.  Type3 now renders real
outlines; non-embedded fonts use the resolved substitute program when one is
available, and unsupported glyph programs paint nothing (pdfium has no placeholder
marks; the glyph stays in the layout for selection).
Images are decoded for raw Gray/RGB/CMYK samples and DCT JPEG (including
filter chains such as ASCIIHex → Flate → DCT); `embedpdf_decoded_images.pdf`
and `bug_1646.pdf` render.  Rectangular clips (`W`/`W*` + `n`) become nested
`Clip` groups and are applied as tiny-skia masks.  Arbitrary path clips are
currently reduced to their bounding box.  `ExtGState` `/ca` and `/CA` constant
alpha is applied to fills, strokes and images.  Axial and radial shadings (Type 2/3, Device Gray/RGB/CMYK, Type 2/3
functions) are lowered to gradient stops and painted with `tiny-skia`;
image `/SMask` alpha is applied; transparency groups and ExtGState soft masks
remain.

- Paths (`m/l/c/v/y/h/re`), fill/stroke, dash, cap, join, clipping.
- Colour spaces: DeviceGray/RGB/CMYK, ICCBased, Indexed, Separation,
  DeviceN, patterns, shadings.
- Images: inline images, XObjects, masks, soft masks, `/SMask`, `/Matte`.
- Form XObjects, transparency groups, blend modes.
- `DisplayList` lowering and a CPU raster backend.
- CLI: `torcular render FILE --page N --dpi 144 --out page.png`.

**Status 2026-11-07:** the T3 smoke gate (`tools/pixel-corpus.py`) renders
page 1 of the first 100 C1 resources against native pdfium at 72 dpi: 82 pass,
1 fail, 17 skip, fail ratio 1.20%.  The remaining C1 case is a Brotli image
that pdfium leaves blank.  Malformed tiling patterns without `/XStep`/`/YStep`
load with zero steps and leave the marked path unfilled, as pdfium does, and
pattern resources can no longer recurse through form cycles without bound.
Page rotation, Indexed/sub-byte images, colour-key masks, Brotli
predictors, optional-content visibility and annotation appearance streams are
implemented.  The full 836-document C2 run gives **821 pass, 10 fail and 5
skip (1.20%, 2026-11-09)**; the remaining skips are files pdfium also
refuses, and the failures are antialiasing or gradient-sampling
differences.  JBIG2 (107 fixtures) and JPEG 2000 images now decode through
the pure-Rust `hayro-jbig2`/`hayro-jpeg2000` crates; the bundled Foxit
standard-14 CFF faces and the 9⁴ Adobe CMYK table match pdfium's standard-font
shapes and DeviceCMYK colours.  Type 4 PostScript control flow, Type 6/7 patch
meshes, text rendering modes 4–7, pattern-filled text, form BBox clipping,
form-scoped pattern resources, soft-mask `/TR` transfer functions,
per-operation blend modes, tiling-pattern matrix order, shading `/Extend`/`Background`
domain clipping and mirrored sampled shadings are implemented.  Blend modes
are now carried by each marking operation as a graphics-state parameter;
`xfermodes3.pdf` passes the 72 dpi gate, while `xfermodes.pdf` and
`xfermodes2.pdf` still differ on transparency-group/soft-mask composition
(see `docs/known-differences.md`).  Images
resample through pdfium's stretch-engine policy (outer-integer-rect placement,
per-axis area-average minification, nearest magnification), matching the
oracle on downscaled photographs.  The remaining clusters are LUT/CMYK ICC profiles, CJK
reference fallbacks, a malformed Type 4
mesh fixture pdfium leaves blank, a 199-stop gradient that pdfium aliases
through 256 shading steps, and antialiasing-only text differences where the
outlines match but the rasteriser differs.

**Exit:** T3 passes on C2 at 144 dpi; the first 100 PDFs render without a
crash; text-mask IoU is reported per page.

## M3 — Writer

**Status 2026-11-03, first slice:** full write (traditional xref table, optional
object streams) and incremental append are implemented through the vendored
lopdf writer.  A read → full write → read round trip preserves the page count
and page boxes; an incremental no-op keeps the original bytes as a prefix.  A
full write refuses to invalidate a detected signature.  Content-stream editing
and translation write-back are the remaining M3 work.

**Status 2026-11-03, overlay primitive:** `torcular overlay in.pdf out.pdf
--text ... --page N --x X --y Y --size S` appends a new content stream and a
standard Helvetica font resource without touching the original stream.  It is
ASCII/WinAnsi and embedded-TrueType CJK overlays work, with line-map,
cover/bilingual and block-level `--reflow` modes; font subsetting and
fit/collision QA are implemented.  ActualText spans are read as their
replacement text, including RTL bracket mirroring, and malformed streams
without `/Length`, missing dictionaries and null font resources are recovered.
True content-stream replacement is implemented: `translate --in-place`
rewrites matching `Tj`/`TJ` operators with the page's own font, shrinks the
font size per line when the translation is wider, and replaces the page
`/Contents`.  Show operators on one baseline are matched as a single line even
when `Td`, `TD`, `T*`, `Tm` or `TL` reposition text between fragments, so a
producer that splits a sentence into several operators no longer needs
overlay/reflow; an explicit per-operator map still takes precedence.  The
positioning operators are kept, preserving the line matrix for the following
text.  `Tj`, `TJ`, `'` and `"` are all editable, large TJ gaps synthesize the
word spaces that layout extraction sees, and vertical Type0 text is replaced
with the `/W2` advance and the vertical TJ sign.  With `--font`, targets the
page's own font cannot encode switch to an embedded, subset Type0 fallback for
that run and restore the source font afterwards, so CJK translations can
replace Latin source text in place; the subset is built once and shared by
every page.  Text inside Form XObjects is included: page and nested form
resources are walked recursively, each form's stream is edited in place, and a
shared form is translated once for all of its invocations.  Without a fallback
font a missing glyph remains an error.  `--incremental` appends only changed and
new objects for overlay, reflow and in-place, preserving the original file
prefix for signed documents; a recovered xref falls back to a full rewrite.

- Full serialiser: objects, streams, xref table, trailer; deterministic output.
- Incremental update: append objects, new xref, `/Prev`; preserve the original
  prefix byte-for-byte.
- Object streams and xref streams.
- Content-stream editing: replace `Tj`/`TJ`, append a content stream, add an
  overlay Form XObject, replace a font resource.
- Annotation and metadata preservation.
- Signature awareness: detect `/ByteRange`; refuse a rewrite that would
  invalidate it.

**Status 2026-11-03:** the full-write round-trip smoke gate
(`tools/writer-roundtrip.py`) reports 85 pass, 0 fail, 15 skip on the first
100 C1 resources; page count and every page box survive the write/read cycle.

**Exit:** T4 passes on C0–C3.  A full rewrite of every C1 PDF re-reads with
identical page tree, text geometry and annotation geometry.  An incremental
no-op update is a byte-identical file.

## M4 — Translation write-back

- Modes: overlay, in-place, reflow.
- Fit policy: same size, condense, shrink, expand line height, reflow,
  overflow to next page.
- Font measurement and substitution: x-height/cap-height matching, CJK em box,
  shaping with HarfRust, subsetting with `subsetter`.
- Paragraph grouping and re-breaking; RTL and vertical writing.
- QA: baseline error, overflow, collision, line-count delta, text-mask IoU.

**Exit:** T5 passes on a 50-document translation sample; no translated text
leaves the page box or collides with a figure without a reported warning.

## M5 — Conformance, performance, wasm

**Status 2026-11-07:** the web adapter `torcular-web` keeps a parsed
`TorcularDocument` alive across calls and renders pages tile by tile from a
cached raster, with `page_version`/`invalidate` as the damage API
(`examples/worker.js` drives it from a worker onto a transferred
`OffscreenCanvas`).  Both blit paths convert the CPU raster's premultiplied
pixels to the straight alpha `ImageData` expects.  The core and adapter build
for `wasm32-unknown-unknown`; the release wasm and `wasm-bindgen --target web`
output are verified.  The WebGL2 tile compositor remains.

- PDF 2.0 features: xref streams, object streams, `/UserUnit`, `/ActualText`
  (text extraction and RTL mirroring now implemented), structure tree,
  optional content.
- Encryption: RC4, AES-128, AES-256 reading through the vendored lopdf
  security handlers; `--password` is wired into `info`, `layout`, `text`,
  `search` and `render`.  Writing an encrypted output is still out of scope;
  write commands reject originally encrypted input.
- Colour management for LUT/CMYK ICC profiles; matrix/TRC RGB profiles are
  implemented in `crates/torcular-render/src/icc.rs`.
- wasm32 build; no C toolchain; no threads required.
- A web adapter: CPU tiles rasterised in a worker/`OffscreenCanvas` and
  composited with Canvas2D; optional WebGL2 tile compositor; WebGPU after that.
- Benchmarks: parse, layout, render, write; memory ceiling and tile budget.
- Determinism check: two runs, two processes, same bytes for the canonical
  CPU backend.

**Exit:** C1–C4 pass; wasm build renders a 100-page document in a browser
worker; `cargo test` and `cargo clippy` are clean on native and wasm.

## M6 — Release

- API documentation and examples.
- A stable `torcular` CLI: `info`, `layout`, `render`, `write`, `validate`.
- A conformance report checked into `docs/reports/`.
- A `known_differences.toml` with no unexplained entries.

## Render fidelity backlog (2026-11-07 comparison)

A three-reference comparison (pdfium / pdf.js / PdfCraft) is recorded in
`docs/notes/feature-gap-analysis.md`.  Delivered from that queue: CJK
substitution aliases, structure-tree reading + block boundaries, FreeText
appearance generation, AcroForm fill/flatten.  TrueType hinting is
implemented behind `TORCULAR_HINTING=1` but off by default — skrifa's
embedded interpreter diverges from pdfium's FreeType build and the net
corpus effect is negative (registered in known-differences).  Remaining:
math/TeX glyph-name coverage for the TeX math-symbol fonts, then the
rasterisation-level AA delta on the standard-14 cluster (FreeType's CFF
engine vs tiny-skia), which hinting does not address.

## Optional tracks (after the core reader)

These do not block M5 and are separate Cargo features/crates.  The default
build stays pure-Rust, no-C, no-JS.

### O1 — PDF JavaScript

- `torcular-js` with a `JsEngine` trait; first engine QuickJS via `rquickjs`
  (`js-qjs`, optional native and wasm-compiled QuickJS).
- Sandbox: no network, filesystem, DOM or host objects; memory and time limits.
- Cover AcroForm calculate/validate/format/keystroke scripts and document/page
  actions before arbitrary document scripts.
- JS is off by default; tests compare field values and appearances against
  pdfium where its JS build is available.

### O2 — XFA

- `torcular-xfa` with read-only static XFA packet rendering first, AcroForm
  appearance fallback, and no dynamic XFA layout/editing promise.
- If both O1 and O2 are enabled, XFA scripts use the same sandbox.
- XFA never enters the wasm core build unless explicitly requested.

### O3 — Canonical byte rendering

- A separate canonical CPU backend and hash manifest for a small corpus.
- Fixed glyph outlines, no system fonts/hinting, fixed tile/blend order, fixed
  PNG settings and no metadata.
- Practical target: byte-identical wasm32/CPU output; every GPU/browser backend
  is compared to it through SSIM/IoU rather than byte equality.
- Medium-term same-build reproducibility; long-term cross-platform canonical
  bytes.  This is not a gate for M5.

## Ordering rationale

M0–M1 are the geometry core: without them, rendering and writing hide the bugs
that matter.  M2 adds ink.  M3 adds output.  M4 is the product use case and is
only meaningful once M1–M3 are stable.  M5 is hardening, not a feature dump.

## Stop conditions

- If T1 cannot pass on C1 after the font and matrix work, the layout model is
  wrong; stop and re-scope before writing the renderer.
- If incremental writing cannot preserve the original prefix, do not ship a
  "full rewrite" as a substitute; signatures and audit trails depend on it.
- If the core wasm build needs a C toolchain, the dependency is wrong; replace
  it.  Optional `js-qjs`/`xfa` features may link C or load a wasm-compiled
  QuickJS, but they must never become mandatory.
