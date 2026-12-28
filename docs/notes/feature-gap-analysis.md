# Feature gap analysis — pdfium / pdf.js / PdfCraft vs Torcular

> 2026-11-25.  Reference pins: pdfium `refs/engines/pdfium` (read-only), pdf.js
> `refs/engines/pdf.js` (pinned clone), PdfCraft `../pdfcraft` @ `6e910675`
> (behaviour reference only, MIT OR Apache-2.0; updated from `0839c1e`).  PdfCraft and pdf.js are never
> oracles; pdfium stays the geometry/raster oracle and pdf.js the text oracle.

## Scope note

Torcular's mission is layout-preserving translation plus a faithful
reader/renderer, not a full editing workbench.  App-level features that do not
serve that mission (OCR, 3D/PRC, measure, document compare, Bates numbering)
are listed as non-goals rather than gaps.

> **2026-12-28 addendum.** Several rows below predate the R6+/R7+/M4/M5
> work; read the dated TODO entries for evidence.  Current short status:
> enabled JavaScript object model covers pdf.js scripting doc/app/field
> methods (QuickJS/host provider), watermarks/OCG/host-file table fixedPrint
> accepted; dynamic XFA has bounded FormCalc/scripts, clocks/Uuid/Parse
> patterns; annotations (all nine subtypes + edit/AP regeneration), XFDF,
> redaction, page ops, metadata/attachments, signatures verify/create, linear
> loading hints and image extraction are in the engine; native band-parallel
> render (`render_parallel`) and WebGL2/WebGPU tile compositors exist;
> PdfCraft-aligned editing now ships behind one optional `edit` build feature
> (default off; `torcular-write` → `torcular-engine` → `torcular-cli`/
> `torcular-web`, ARCH-TODO A13/T13); default builds carry no edit-only
> dependencies or wasm bindings, and SDK edit methods are marked
> `@requires edit`.  A13 P2 preflight/optimize are now landed too:
> PDF/A-lite audit (`audit`/`pdfa-1`/`pdfa-2`/`pdfa-3` profiles, stable
> finding codes) and full-rewrite compaction (GC, stream dedupe, Flate
> compression, object/xref streams, no-growth fallback, and Annex F
> linearized output with bit-packed hint tables) through write, engine, CLI
> and wasm SDK, with CLI `tricky.pdf` render-byte parity, size gates and
> pdfium/poppler/mutool linearized-output smoke.  Remaining gaps are tracked
> in `TODO.md`: FormCalc Parse remaining locale/date-name subsets, windfoil
> large-page/tiled GPU path, full veraPDF oracle, and external/deployment
> items (fuzz ≥100h, npm publish, Acrobat private named-icon storage).
> Outline/bookmark editing (ids + add/update/remove/move with `/Count` rebuild)
> is also landed across write, engine, CLI and wasm SDK.  The windfoil worker bridge,
> named-icon tree, FixedPrint/annotation OC renderer support, FormCalc Parse
> timezone/alternatives/locale names, wasm budget gate (17MB), uncompressed-
> XMP fuzz scrubber, preflight and optimize are now landed.  Non-goals remain editor
> UI, PDFCraft measure/compare/OCR/3D, OCR pipeline and full compressed-stream
> attachment PII scrubbing (host process work).

## Current matrix (2026-11-25)

The 2026-11-07 table below is kept as history; this one reflects the current
tree and the item-level text layer added on branch `text-items`.

| Capability | pdfium | pdf.js | PdfCraft | Torcular | Gap |
|---|---|---|---|---|---|
| Parser: xref streams/objects, recovery | ✅ | ✅ | ✅ | ✅ spec-strict, bounded object numbers | — |
| Encryption read (RC4, AES-128/256) + AES-256 write (`protect`) | ✅ | ✅ | ✅ | ✅ | write-time `edit` feature (no re-encrypt of encrypted input yet) |
| Fonts: TrueType/CFF/Type1/Type3 outlines | ✅ | ✅ | ✅ | ✅ | — |
| Hinting | ✅ FreeType | ✅ glyph compiler | ✅ fonts crate | ⚠️ TT hinter behind `TORCULAR_HINTING=1`, default off | C2 net negative vs pdfium; AA residual |
| CJK fallback faces | ✅ fontconfig + aliases | ✅ bundled cmaps | ✅ fonts crate | ✅ aliases + system fonts | bundled package ships no CJK (licensing/product) |
| Math/TeX glyph names | ✅ | ✅ | ✅ | ✅ 2026-11-08 | — |
| Shadings 1–7 | ✅ | ✅ | ✅ | ✅ | mesh/sampled source cap 1<<20 texels |
| Blend modes / transparency groups | ✅ | ✅ | ✅ | ⚠️ `xfermodes`/`xfermodes2` differ | group + soft-mask composition |
| Annotations: read + appearances | ✅ | ✅ | ✅ | ✅ read/AP; generation for FreeText/widget/shape/ink/markup | authoring UI and stamp/caret creation |
| AcroForm read/fill/flatten | ✅ | ✅ | ✅ | ✅ text/choice/button | full JS actions |
| PDF JavaScript | ✅ V8 | ✅ sandbox | ✅ js crate | ⚠️ field calculate/format/validate/keystroke | Acrobat app/doc/page API |
| XFA | ✅ partial | ✅ full | ✅ xfa crate | ⚠️ static packets only | dynamic layout/scripting |
| Structure tree / Tagged PDF | ✅ | ✅ | ✅ a11y | ✅ tree/roles/MCID→blocks | a11y DOM/reporting UI |
| Optional content (OCG) | ✅ | ✅ | ✅ | ✅ visibility | — |
| Signatures: verify/sign | ✅ | ⚠️ verify | ✅ sign | ❌ refusal only | non-goal for M5 |
| Redaction | ✅ | ✅ | ✅ redact | ❌ | P3 |
| Organize (merge/split/rotate/extract) | ⚠️ host | ⚠️ host | ✅ organize | ⚠️ writer round-trips, no verbs | P3 |
| Preflight / audit | ❌ | ❌ | ✅ | ⚠️ diagnostics | P3 |
| XFDF | ⚠️ host | ❌ | ✅ | ✅ export/import | — |
| OCR | ❌ | ❌ | ✅ | ❌ | non-goal (external pipeline) |
| 3D/PRC, measure, compare, Bates | ⚠️ | ❌ | ✅ | ❌ | non-goals |
| Web/wasm | ❌ | ✅ | ✅ | ✅ wasm + ranged + Canvas2D + worker | WebGL2 compositor planned |
| **Text layer granularity** | object (show op) | **item** | run/item | ✅ item API + item-line grouping (`text_item_lines`: gap split, mixed modes, slanted); viewer/selection consumes items | default text path still run-based |
| **Slanted / sheared text** | ✅ | ✅ item transform | ✅ | ✅ item keeps full matrix/angle | line orientation is 0/90/180/270 |
| **Mixed vertical + horizontal** | ✅ | ✅ | ✅ | ⚠️ items coexist; line layer skips mixed pages in T2 | line grouping must be per writing mode |
| **RTL** | ✅ | ✅ UBA | ✅ | ✅ item direction; pure RTL right-to-left and LTR lines reverse embedded RTL runs | full nested UAX#9 levels remain |

## Current priorities (2026-11-25)

1. **P1 — item-level text layer integration.**  `LayoutPage::text_items()` and
   `TorcularDocument::page_text_items()` now expose per-run items with the full
   `[a b c d e f]` matrix, continuous angle, writing mode and direction.  Next:
   make the viewer/selection layer consume items (pdf.js-style), and derive
   line/EOL grouping from items instead of the old run-only path.
2. **P1 — mixed vertical/horizontal + RTL line grouping.**  Item lines already separate by mode; stop skipping
   mixed pages in T2: group lines per writing mode/direction, keep item bidi
   levels, and compare against pdf.js item streams.  The two-column line
   merge (88 vs 110 lines on `10228056.pdf`) remains.
3. **P1 — `xfermodes` / `xfermodes2` transparency-group composition.**
4. **P1 — hinting parity** (default-off, tracked) and unembedded font
   substitution (`ch_1`, `5.5_simple_font`, `example_027/050`).
5. **P2** — annotation authoring/UI (stamp/ink/caret), full Acrobat JS API,
   dynamic XFA, encryption write, signature verify/sign, redaction.
6. **P2** — print pipeline, a11y DOM/report, PDF/A preflight.
7. **P3** — WebGL2 tile compositor, thumbnail decode-at-target-size,
   per-document CPU/memory budgets.

## Capability matrix (2026-11-07, historical)

| Capability | pdfium | pdf.js | PdfCraft | Torcular | Gap |
|---|---|---|---|---|---|
| Parser: xref streams/objects, recovery | ✅ | ✅ | ✅ | ✅ | — |
| Encryption read (RC4, AES-128/256) | ✅ | ✅ | ✅ | ✅ | write-time crypto out of scope |
| Fonts: TrueType/CFF/Type1/Type3 outlines | ✅ | ✅ | ✅ | ✅ | — |
| Font `/Encoding /Differences` for outlines | ✅ | ✅ | ✅ | ✅ (2026-11-07) | — |
| **Hinting** (FreeType programs / TT hinting) | ✅ FreeType | ✅ glyph compiler | ✅ (via fonts crate) | ❌ unhinted | **P1, planned** — the dominant remaining T3 text-AA cluster |
| **CJK fallback faces / substitution** | ✅ fontconfig + aliases | ✅ bundled cmaps + std fonts | ✅ fonts crate | ⚠️ system walk only, no CJK aliases | **P1** — `ch_1` renders no glyphs (STKaiti/SimSun) |
| **Math/TeX glyph-name coverage** | ✅ AGL + aliases | ✅ | ✅ | ⚠️ partial (`fi` ligatures fixed 2026-11-07; TeX names missing) | **P1, planned** — `CM_Maths_Symbols`, `TeX_CM_Maths_Symbols`, StixTwoMath |
| Standard-14 embedded faces | ✅ Foxit | ✅ | ✅ | ✅ Foxit CFF | — |
| Shadings 1–7 | ✅ | ✅ | ✅ | ✅ (Type 4 pdfium-blank fixture) | — |
| Blend modes / transparency groups | ✅ | ✅ | ✅ | ✅ (2 registered fixtures) | refine group semantics (xfermodes) |
| Annotations: read + appearance streams | ✅ | ✅ | ✅ | ✅ read | — |
| Annotation appearance **generation** | ✅ | ✅ | ✅ | ❌ | P2 — needed to draw translation overlays as proper annots |
| Annotation types (stamp/freetext/ink/caret…) | ✅ all | ✅ display layer | ✅ | ⚠️ links + FreeText creation | P2 |
| AcroForm: read fields | ✅ | ✅ | ✅ | ✅ (730b2da) | — |
| AcroForm: fill / flatten / appearance | ✅ | ✅ | ✅ | ✅ text/choice/button | — |
| PDF JavaScript | ✅ V8/host | ✅ sandbox | ✅ js crate | ⚠️ provider + field actions (2026-11-08) | full Acrobat API / page actions queued |
| XFA | ✅ partial | ✅ full | ✅ xfa crate | ⚠️ static packets read (2026-11-08) | XFA layout/rendering queued |
| Structure tree / Tagged PDF (a11y) | ✅ | ✅ | ✅ a11y crate | ✅ tree + roles → blocks (a11y reporting later) | — |
| Optional content (OCG) | ✅ | ✅ | ✅ | ✅ visibility | — |
| Signatures: verify / sign | ✅ | ⚠️ verify | ✅ sign | ❌ refusal only | non-goal for M5 |
| Redaction | ✅ | ✅ | ✅ redact crate | ❌ | P3 |
| Organize (merge/split/rotate/extract) | ⚠️ host app | ⚠️ host app | ✅ organize crate | ⚠️ `write` covers round-trips | P3 as CLI verbs |
| Preflight / audit | ❌ | ❌ | ✅ preflight + audit crates | ⚠️ diagnostics only | P3 |
| XFDF import/export | ⚠️ host | ❌ | ✅ xfdf crate | ✅ CLI export/import | — |
| OCR | ❌ | ❌ | ✅ ocr crate | ❌ | non-goal (external MT pipeline) |
| 3D / PRC, measure, compare, Bates | ⚠️ | ❌ | ✅ | ❌ | non-goals |
| Web/wasm build | ❌ | ✅ | ✅ web target | ✅ wasm + Canvas2D tiles + worker + selectable DOM text layer | WebGL2 compositor planned |

## Prioritised work items

1. **P1 — hinting** (planned per product decision 2026-11-07).  Target the
   pdfium raster behaviour: FreeType applies TT hinting for TrueType and
   unhinted rendering for CFF (`FT_LOAD_NO_HINTING` only for non-TrueType, see
   `refs/engines/pdfium/core/fxge/cfx_face.cpp`).  A faithful subset is
   pre-hinted rasterisation of embedded TrueType through a pure-Rust hinter,
   or acceptance of the AA delta with tightened known-difference evidence.
   Implemented 2026-11-07 behind `TORCULAR_HINTING=1` (off by default):
   skrifa 0.45's embedded hinting (TrueType bytecode interpreter) wired for
   glyf-format faces with pdfium's policy (TT hinted, CFF unhinted,
   FT_RENDER_MODE_NORMAL target).  Measured on C2: net **negative** (733/18
   vs 735/16) — skrifa's interpreter diverges from pdfium's FreeType build,
   so unhinted outlines stay the default and the divergence is registered in
   known-differences.
   Math/TeX names: implemented 2026-11-08 — the Differences -> charset
   resolution gained a ToUnicode bridge (code -> char -> `uniXXXX`/`uXXXXX`
   charset entry), covering PDFlib-style math subsets (`CM_Maths_Symbols`
   charsets carry `uni2264`-style names while /Differences carries AGL
   names).  Verified: the Lancet paper's math pages render their symbols
   correctly; the remaining page delta is rasterisation AA only.
2. **P1 — math/TeX glyph names** (planned 2026-11-07).  `CM_Maths_Symbols`,
   `TeX_CM_Maths_Symbols`, `StixTwoMathSymbols` rely on TeX glyph names
   (`periodcentered`, `lessequal`, `union`, `radical`…).  Add an AGL/TeX alias
   table to the Differences → name resolution so math runs map into the
   embedded subsets.
3. **P1 — CJK substitution aliases** — implemented 2026-11-07.  Known CJK
   families (STKaiti/SimSun/KaiTi/FangSong/SimHei/YaHei…) alias to installed
   CJK-capable faces (Noto CJK, Source Han, WenQuanYi) and never fall back to
   the western generic faces, which lack CJK glyphs.  Native renders now show
   real CJK glyphs (`ch_1.pdf` over-8: 72.69% → 11.12% with system fonts).
   Policy (2026-11-07): the **default bundle ships no CJK faces** — wasm
   accepts the minor substitution delta; native/local builds may embed CJK
   faces or use the installed system fonts (already working).  The
   deterministic T3 gate stays bundled-only and keeps the fixture registered.

Parser robustness note (2026-11-07): the vendored lopdf now tolerates a
bare `%PDF` header (no dash/version) and the CLI emits an empty layout for
recovered documents with no usable page tree, matching pdfium's behaviour on
such inputs (four previously skipped fuzzer files now compare).  The last
four skips are files with **no catalog object at all**, where pdfium's repair
synthesizes a catalog and page tree; that deep-repair synthesis is queued.

Auxiliary tool: `storytold/craft-anything` (shallow clone in
`../local/craft-anything`) — its 320 CLI/MCP inspection tools can study
reference behaviour (pdfium/pdf.js/PdfCraft binaries and sources) when a
question needs evidence beyond reading the pinned sources directly.  It is an
aid, never an oracle.
4. **P2 — structure tree (Tagged PDF) reading**: parent-tree → marked-content
   association gives translation better block semantics and unlocks a11y
   reporting later.
5. **P2 — annotation appearance generation** for the annotation types the
   translation overlay creates (freetext/stamp), per pdfium's
   `CPDF_Annot::GenerateFormFieldAppearance` pattern.
6. **P2 — AcroForm fill/flatten** with appearance generation (needed before
   XFDF).
7. **P3** — redaction verb, organize verbs, preflight-lite reporting,
   WebGL2 tile compositor (M5 track), JS/XFA per R6/R7.

Web text selection (2026-11-08): the demo overlays a transparent DOM text
layer on the canvas.  `TorcularDocument::page_text_runs` returns per-line
geometry in PDF points, including invisible (render mode 3) OCR text, so a
scanned PDF with a text layer can be selected and copied.  Image-only scans
still have no text; OCR itself remains an external, non-goal pipeline.

Optional tracks delivered 2026-11-08:

- **JavaScript (R6 first slice)** — `torcular-js` owns the provider boundary
  and the AcroForm action environment.  The default build links no engine:
  `torcular-web` exposes `set_js_provider(callback)` so the browser executes
  the generated program.  The `js-qjs` feature adds QuickJS (native and
  `wasm32-unknown-unknown`) with a memory cap and a per-action deadline.
  Field `/AA` calculate/format/validate/keystroke scripts are parsed by
  `torcular-content`; `torcular js` lists them and can run one.  The full
  Acrobat object model (`app`, `doc`, page actions, rich text) is not
  implemented and is registered in known-differences.
- **XFA (R7 first slice)** — `torcular-xfa` reads both `/XFA` shapes, splits a
  single XDP stream into packets, extracts `datasets`/XFDF static values and
  reports `dynamicRender`.  No XFA layout or rendering; AcroForm apperance
  streams remain the page source.

## Non-goals (recorded so they do not resurface silently)

OCR, 3D/PRC and model3d, measure, document compare, Bates numbering,
signature *creation*, host-app features (thumbnails/print dialogs).  These are
PdfCraft app features outside Torcular's engine/CLI mission; if ever needed
they belong to an embedding application.

## Feeding the roadmap

- The 2026-11-08 pdfium/pdf.js re-extraction added six subsystem specs
  (`spec/fonts|content|raster|forms|document|parser-security.allium`, 100
  rules).  `docs/notes/spec-extraction.md` is the authoritative gap register
  with evidence, status and owners; the matrix below stays the one-line
  capability view.
- Hinting and math names: tracked as M2 render-fidelity items (see TODO).
- CJK substitution: M1 font resolution item.
- Structure tree: M1 parsing item with M4 (translation) benefits.
- The rest: optional tracks per `docs/08-open-decisions.md` (R5–R8).
