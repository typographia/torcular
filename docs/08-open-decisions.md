# 08 — Open decisions

Everything still undecided, in one place, so it does not live in a
conversation.  Each entry says what it blocks and what I would do.

## Decided 2026-11-03

| Id | Decision |
|---|---|
| A1 | **Specification first.**  ISO 32000 is the truth; pdfium and pdf.js are behavioural oracles.  A reference bug is not copied. |
| A2 | **Two IRs.**  `LayoutPage` for reading/translation, `DisplayList` for rendering.  The writer uses neither; it edits the object graph. |
| A3 | **Fixed-point layout.**  `i64` micro-points in the IR; `f32` only at the raster boundary.  Deterministic dumps and writer round-trips. |
| A4 | **Six crates to start**: `torcular-syntax`, `torcular-content`, `torcular-layout`, `torcular-render`, `torcular-write`, `torcular-cli`.  Split only when a crate earns it. |
| A5 | **No `unsafe` in the core**; wasm32-unknown-unknown is a hard build target.  A C-backed dependency is optional-native only. |
| A6 | **Writer starts incremental.**  Full rewrite is a separate, tested operation, never the default for an existing PDF. |
| A7 | **Translation anchors to baseline and advance**, not bbox centre.  Fit policy is recorded per line. |
| A8 | **Vendor `lopdf` as the initial syntax layer.**  `vendor/lopdf` is an MIT fork pinned from `../refs/rust/lopdf`; `torcular-syntax` is the stable facade.  This is a starting point, not a permanent dependency. |

## Blocks M0/M1

### P1. Parser: custom or `lopdf`?

**Decided:** vendor `lopdf` and maintain the fork in-tree.

`lopdf` is a mature object/stream editor, but its parser and document model are
not the layout model we need, and a rewrite that starts by wrapping it will
inherit its error recovery and object numbering.  The answer is not a version
range, but a fork we can change:

- `vendor/lopdf` is the full MIT source, pinned at `../refs/rust/lopdf`;
- `torcular-syntax` re-exports `Document`, `Object`, `Dictionary`, `Stream`,
  `LoadOptions` and `SaveOptions`, and owns the header/version helpers;
- local changes are recorded in `vendor/lopdf/CHANGELOG.torcular.md`;
- the writer may share the object model, but not the renderer's display list;
- if a module (xref recovery, filters, encryption) becomes a liability, it is
  replaced inside the fork rather than worked around.

This gives M0 a real parser on day one without giving up control of the syntax
layer.  The upstream tree remains the diff target, not a build dependency.

### P2. Font metrics backend

`skrifa`/`read-fonts` gives OpenType tables, variation axes and outlines.
`ttf-parser` is smaller but less complete.  Shaping for *writing* is separate
from metrics for *reading*.

**Proposal:** `skrifa` for metrics/outlines; `harfrust` for shaping translated
text; `subsetter` for embedding.  Keep a `FontBackend` trait so a wasm build can
swap implementations.

### P3. CMap and encoding data

CMaps are data files, not code.  The engine needs Adobe-GB1/Big5/Japan1/Korea1
and a Unicode mapping for predefined CMaps.

**Proposal:** vendor the CMap resources with their licences under
`assets/cmaps/`, load them through a `DataProvider` trait.  Do not parse them
from a system install at runtime.

### P4. Encryption

RC4 and AES-128 are small; AES-256 (PDF 2.0) needs a v5 security handler.

**Proposal:** pure-Rust `rc4`, `aes`, `sha2`; decrypt in `torcular-syntax`, expose
the permissions to the caller.  Writing encrypted output is M5, not M0.

## Blocks M2

### R1. Render backend

Options: `tiny-skia` (CPU, mature, fast enough), `vello` (GPU/wgpu, new),
`skia-safe` (C++, not wasm-clean), a custom scanline rasteriser.

**Proposal:** `tiny-skia` behind a `RenderBackend` trait for the first CPU
backend.  Keep the display list backend-neutral; add `vello` later.  A custom
rasteriser is a last resort, not the first.

### R2. Colour management

ICC profiles are common in print PDFs.  `qcms` is pure Rust but limited;
`lcms2` is C.

**Proposal:** ICC colour is implemented in-tree: matrix/TRC and LUT RGB
profiles (`icc.rs`, `rgb_lut.rs`), gray kTRC profiles, and CMYK LUT profiles
(`cmyk_icc.rs`, `lut.rs`) with mft1/mft2/mAB/mBA tags, A2B0/1/2 and
B2A0/1/2 tables, and mpet DToB/BToD float pipelines (lcms prefers those).
Images, fills/strokes, shadings and a CMYK group's /CS convert through the
profile; a mark whose space differs from an ICCBased group is linked through
the PCS, and an Indexed CMYK palette is linked the same way.  `ri`, ExtGState /RI,
/UseBlackPointCompensation (bool) and /UseBlackPtComp (ON/OFF/Default)
select the intent and BPC for fills, images, shadings and the group combine;
BPC defaults to lcms's policy (on for v4 profiles at perceptual and
saturation, off for relative/absolute and for v2), with an explicit OFF
disabling it; matrix/TRC and Gray shapers derive their black point with
BlackPointAsDarkerColorant, so a lifted TRC is compensated while ordinary
sRGB/D50 shapers are no-ops; absolute intent adapts the media white point.  All shading
types (axial/radial, sampled and mesh) keep their source components and are
reconverted at paint time; a 1<<20 source-pixel cap falls back to the
parse-time bake for unusually large meshes.  An Indexed image whose base is
an ICC profile keeps its palette source and converts it at decode time with
the current intent/BPC.  Default colour spaces are looked up per category across the
resource-scope stack and nested Device names (Indexed base,
Separation/DeviceN alternate, ICC /Alternate) resolve through them; 16-bpc raw
and JPX samples use the f32 ICC paths; a CalRGB image carries its parametric
shaper; a named image /ColorSpace resolves to its resource object.  JPEG
APP2 and JPX `colr/icc` profiles are used only when an image has no
`/ColorSpace`.  An output intent's /DestOutputProfile defines DeviceCMYK
and DeviceGray when no scope default does (Acrobat's behaviour; pdfium
ignores the entry).  Profiles with an unsupported tag type or PCS fall back
to their declared component count; the ps_cmyk near-black round trip replays
the profile's 16-bit tables and now matches lcms (see AGENTS.md).

### R3. Image codecs

JPEG, PNG and JPEG 2000 are required; JBIG2 and CCITT are common in scans.
Pure-Rust crates exist for JPEG/PNG; JPEG 2000 is less mature.

**Proposal:** `jpeg-decoder`, `png`, `flate2` first.  Add `hayro-jpeg2000`,
`hayro-jbig2`, `hayro-ccitt` as references or dependencies if their licences
and wasm support fit.  A decode failure is a diagnostic, not a page failure.

### R4. Transparency groups and blend modes

PDF blend modes and soft masks are not just alpha compositing.

**Proposal:** implement the separable blend modes in the CPU backend first;
treat non-separable modes as a documented approximation until a backend
supports them.

### R5. Web/wasm render backend

Options: CPU tiles to Canvas2D, a WebGL2 tile compositor, a vector WebGL2
backend, or WebGPU.

**Proposal:** keep `DisplayList` and the CPU rasteriser as the source of truth.
Ship CPU tiles through a worker/`OffscreenCanvas` to Canvas2D first, then a
WebGL2 tile compositor (textures, pan/zoom, blend), then WebGPU for vector
rendering.  Do not use Canvas2D `fillText`; browser font fallback would break
fidelity.  The web adapter is a separate crate and may use `web-sys`; the core
stays DOM-free.  A tile/damage/page-cache API is needed before GPU work.

### R6. PDF JavaScript engine

Options: QuickJS via `rquickjs` (C, mature), Boa (pure Rust, incomplete), V8
(too heavy for wasm).

**Proposal:** a `JsEngine` trait; QuickJS first behind `js-qjs`, with a
wasm-compiled QuickJS for the web adapter.  Off by default.  Sandbox: no
filesystem, network, DOM or host objects; memory/time limits; only an explicit
`app`/`this` allowlist.  AcroForm calculate/validate/format/keystroke first,
then document/page actions.  Keep Boa as a pure-Rust fallback for builds that
cannot link C; the exact engine is a build choice, not a PDF semantics choice.

**Implemented 2026-11-08 — `crates/torcular-js`.**  The boundary is
`JsProvider::eval(program)`: providers execute a self-contained program and
return its completion value.  Torcular generates the Acrobat field
environment (`event`, `this`, `getField`, `AFMakeNumber`,
`AFMakeArrayFromList`, `AFSimple_Calculate`) so every provider — browser host,
native embedder, QuickJS — sees identical semantics.  Two provider paths:

* **Host-delegated (default, no engine linked).**  `CallbackProvider` on the
  Rust side and `TorcularDocument::set_js_provider(callback)` in
  `torcular-web`.  In a browser the page/worker owns the realm; wasm only
  passes the program and reads the completion value.  Verified in headless
  Chrome against `merged_field_actions.pdf`.
* **Built-in QuickJS (`js-qjs` feature, native and `wasm32-unknown-unknown`).**
  `rquickjs` 0.14 ships the wasm shim, so a wasm-only host with no external
  JS environment can bundle the engine.  Each evaluation gets a fresh context
  on a shared runtime with a 32 MiB heap cap, 1 MiB stack cap and a 250 ms
  deadline; the wasm build adds one host import
  (`env.__rquickjs_host_now_us`).

Field `/AA` scripts (C/F/V/K) are parsed by `torcular-content` and exposed on
`FormField::actions`.  The sandbox exposes no filesystem, network, DOM or
loader (`typeof require/process/fetch/XMLHttpRequest` are `undefined` in the
qjs tests).  Sloppy global assignments match Acrobat.  Remaining scope (full
`app.*`/`doc.*`, document/page actions, validate value write-back) is in
`docs/known-differences.md`.

### R7. XFA scope

Options: ignore, static read-only rendering, or full dynamic XFA.

**Proposal:** optional `torcular-xfa`, read-only static packets first, with
AcroForm appearance fallback and no dynamic layout/editing promise.  XFA scripts
share the R6 sandbox when both features are enabled.  XFA is not part of the
core/wasm build by default.

**Implemented 2026-11-08 — `crates/torcular-xfa` (read-only slice).**  Reads
both `/XFA` representations: an array of name/stream pairs (direct or
indirect) and a single XDP stream, which is split into its top-level packets
(`template`, `datasets`, `config`, `localeSet`, …).  Values come from the
`datasets` packet's `<xfa:data>` leaves or from an XFDF `data` packet
(`field/@name` + `value`).  `dynamicRender=required` is reported as
`XfaKind::Dynamic`; it is not laid out.  Decompression is capped at 32 MiB per
packet and 64 MiB per document.  `torcular xfa <file> [--json] [--packet NAME]`
exposes the slice; rendering continues to use AcroForm appearances.  XFA layout
and dynamic execution remain out of scope (see `docs/known-differences.md`).

### R8. Canonical byte rendering

Options: treat pixels as advisory, guarantee same-build reproducibility, or
pursue cross-platform byte identity.

**Proposal:** three levels.  T3 SSIM/IoU for every backend; same-build
deterministic output; a canonical wasm32 CPU backend with pinned fonts, no
hinting/system fonts, fixed tile/blend order and fixed PNG settings as the
long-term byte-identity target.  GPU backends are compared to the canonical
raster, never required to match its bytes.  Do not block M5 on this.

## Blocks M3

### W1. Xref strategy

Full rewrite can choose xref tables or xref streams.  Incremental update must
match the original file's format.

**Proposal:** preserve the input format by default; `--xref=stream` or
`--xref=table` overrides only in full mode.

### W2. Object streams

Object streams complicate incremental updates and signatures.

**Proposal:** read them in M0; write them in full mode only.  Incremental mode
appends regular objects and a compatible xref, even if the original used
object streams.

### W3. Content-stream editing granularity

Replacing a `Tj` string in place is simple but can break if the string uses a
different encoding or the font is subset.

**Proposal:** edit at the `TextRun` level: locate the show operator, rewrite the
whole operator with the new encoded string, and update the font resource.  If
the run crosses a `TJ` array, rewrite the array, not one number.

## Blocks M4

### T1. Translation fit policy order

Options: expand into margins, condense horizontally, shrink font, increase
leading, reflow, overflow to next page.

**Proposal:** expand → condense (to 90%) → shrink (to 80%) → reflow → overflow.
Record the chosen policy per line.  Never shrink below 80% without a warning.

### T2. Font substitution matching

Matching em size is wrong when the replacement font has a different x-height.

**Proposal:** match x-height for Latin, cap-height for all-caps/headings, and
em box/line height for CJK.  Measure with the actual font, not a heuristic.

### T3. Bilingual output

Overlay can keep the original text under the translation, or hide it with a
background patch.  Hiding preserves readability but loses the source text.

**Proposal:** default to a white/background patch only when the source text is
opaque and the block is not over an image; otherwise offer bilingual overlay as
an explicit mode.

## Later

### D1. Naming

The workspace is `pdf/`, the crates are `pdf-*`, and the project is currently
"Torcular".  A real name is a marketing decision, not a technical one.  It
does not block M0.

### D2. PDF 2.0 timeline

PDF 2.0 features are listed in `docs/07-spec.md` §11.  They are additive; none
blocks M0–M3.

### D3. Threading

Single-threaded core first.  `rayon` over independent pages only, behind a
feature; wasm never enables it.

### D4. API stability

No semver promise before M2.  The `LayoutPage` schema is versioned from day
one, because the oracle and the engine share it.
