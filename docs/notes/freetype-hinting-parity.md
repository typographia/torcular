# FreeType hinting parity — the pdfium facts and the route

The largest remaining T3 divergence class (~10 fixtures: the TCPDF
example family, 3bigpreview, the Acrobat annotation appearances) is
glyph outline shape: pdfium rasterises FreeType-hinted outlines through
ftgrays; Torcular draws the same fonts unhinted through tiny-skia.
The exact-coverage experiment (2026-11-12, 64b71bf) proved the
rasteriser alone cannot converge — the shapes differ BEFORE
rasterisation.  This note pins pdfium's exact FreeType semantics from
the reference source (refs/engines/pdfium) so the route decision is
fact-based.

## pdfium's glyph bitmap pipeline (cfx_face.cpp:967-1250,
## cfx_glyphcache.cpp:107-130)

1. **Face at a FIXED 64px**: `FT_Set_Pixel_Sizes(face, 64, 64)`
   (cfx_face.cpp:555).  There is no per-request size call on the
   bitmap path.
2. **The size rides in the transform**: `FT_Matrix ft_matrix;
   ft_matrix.xx = matrix.a / 64 * 65536; ...` (cfx_face.cpp:1182-1185)
   — the caller's device text matrix divided by 64, in 16.16 fixed
   point.  FreeType applies `FT_Set_Transform` after hinting, so the
   outline is grid-fitted at the 64ppem grid and then scaled by the
   matrix (a 12pt glyph hints at 64px and lands scaled by 12/64; the
   hint deltas survive as sub-pixel offsets — this is what moves the
   stems).
3. **Load flags** (cfx_face.cpp:1210-1212): `FT_LOAD_NO_BITMAP |
   FT_LOAD_PEDANTIC`; hinting enabled ONLY for TrueType-outline fonts
   (`if (!IsTtOt()) load_flags |= FT_LOAD_NO_HINTING;`) — CFF/Type1
   outlines load unhinted.  On load failure it retries with
   NO_HINTING and drops PEDANTIC.
4. **Substitute-font extras**: skew via the FT matrix
   (`ft_matrix.xy -= ft_matrix.xx * skew / 100`), embolden via
   `FT_Outline_Embolden` at an integer level, variation adjustments
   for built-in generic fonts.
5. **Rasteriser**: `FT_Render_Glyph(glyph, FT_RENDER_MODE_NORMAL)`
   — ftgrays AA into an 8bpp mask, cached per (font, matrix, glyph).
   MONO/LCD modes exist but the corpus path is NORMAL.
6. **Path extraction** (CalcGlyphPath, cfx_face.cpp:1290-1345):
   64px face + `FT_LOAD_NO_SCALE`... (the path variant loads at 64px
   with NO_HINTING unless TT&&!tricky) and walks
   `FT_Outline_Decompose` — the outline path a viewer sees is the
   SAME hinted outline.

## Implications for Torcular

- The parity target = hinted outline points + ftgrays coverage.
- Matching exactly requires FreeType (the TT bytecode interpreter
  included in pdfium's build).  A pure-Rust reimplementation of the
  interpreter + ftgrays is the "big project" fallback; the pragmatic
  route is a FreeType FFI behind a cargo feature (native builds, like
  cjk-bundled-fonts):
  1. `freetype-hinting` feature: load the embedded/substituted font
     bytes into an FT_Face, set 64px, per-glyph
     `FT_Load_Glyph(NO_BITMAP|PEDANTIC [+NO_HINTING for non-TT])`
     with the matrix = device text matrix / 64, decompose the hinted
     outline, and hand those points to the existing renderer (the
     rasteriser stays tiny-skia — residual = ftgrays-vs-skia AA only).
  2. The plumbing cost: outlines are produced per glyph in font
     space at record time (torcular-content font.rs), while hinting
     needs the DEVICE size.  Either hint at record time per
     (font, glyph, ppem) with a cache, or move glyph outline
     production to render time.  The display-list contract
     (`DrawOp::Path { glyph }`) already carries origin/advance; the
     outline would become pre-scaled.
  3. Verification: A/B example_007 (TCPDF, TT hinted today) — the
     glyph-edge divergence (~16-19% pixels) should collapse to the
     rasteriser-only residual; then re-run both T3 gates.

- NOT matching pdfium: pdf.js (canvas uses its own rasteriser with
  its own hinting-off pipeline) — pdfium is the render oracle, so the
  FreeType route is the alignment target regardless of pdf.js.

## Status

- Fork `coreseekdev/hayro` exists for the decoder-side divergences
  (JBIG2 damaged-stream recovery, JPX fixed-point dequant/IDWT) —
  patches wired via [patch.crates-io] (torcular-patches branch at the
  0.4.0/0.5.0 tag, 3f3825c3); the actual decoder fixes are open.
- **FreeType FFI: implemented behind `freetype-hinting`** (crates/
  torcular-freetype, safe wrapper over freetype-sys; the workspace
  unsafe-forbid lint stays intact) with the 64px-face + transform +
  TT-hinting semantics wired into both the embedded-TrueType and the
  substitute branches of `Font::outline_to`.
- **Mechanism PINNED by the single-glyph experiment (2026-11-13)**:
  one "H" Helvetica 24pt at Td 20 50 renders with an IDENTICAL dark
  bbox (22..35 x 33..49) and equal total ink (25510 vs 25367) but a
  different coverage DISTRIBUTION — torc 71 partial-pixels, pdfium
  171; pdfium's glyph top rows carry less ink (16/255 vs torc full).
  The outlines are equivalent (the hinting A/B moved nothing) and
  advances/spacing are not implicated at the single-glyph level; the
  divergence is the glyph AA phase: pdfium's coordinates come out of
  the 64px-face + 16.16 transform (grid-fitted at 64ppem, scaled in
  fixed point) and are rasterised by ftgrays, while Torcular scales
  in float and rasterises with tiny-skia — a sub-pixel phase
  difference on every glyph edge, accumulating to the 16-19% counts
  on text-heavy pages.
- **The convergence route**: render glyphs through FT_Render_Glyph
  (ftgrays) at RENDER time with the device matrix — bitmaps, not
  outlines.  This breaks the display list's device independence (the
  current list carries page-space outlines and scales at render), so
  it needs font identity + gid plumbed into the glyph ops plus a
  render-time (face, quantised-matrix) bitmap cache.  A multi-step
  project; the outline-level FFI bridge (opt-in `freetype-hinting`)
  stays as the foundation — the bitmap step reuses its face cache.
- **THREE-WAY RASTER VERDICT (2026-11-13, the policy answer)**: with a
  pdf.js raster oracle (node + @napi-rs/canvas, tools/oracle/
  pdfjs-raster.mjs), example_007 three-way: pdf.js vs pdfium 20.06%,
  pdf.js vs torcular 16.43%, torcular vs pdfium 18.41% divergent
  pixels — pdf.js is FARTHER from pdfium than Torcular is, and the
  coverage statistics agree across all three rasterisers (partial
  pixels 321.8k / 321.9k / 323.3k; total ink within 4%).  The glyph
  AA differences are each rasteriser's sub-pixel fingerprint, not an
  engine defect; a byte-exact target would need FT bitmaps for pdfium
  AND a Cairo-equivalent for pdf.js simultaneously.  POLICY: the
  glyph-AA class is judged statistically (partial-pixel count and
  total ink), which Torcular already meets; the registered entries
  carry the standard.  pdf.js is not a relaxation target here — it is
  farther from pdfium than we are.
- **Second negative result (2026-11-13)**: routing glyph fills through
  the tiny-skia fork's `fill_path_exact_aa` (the ftgrays-style
  analytic-coverage rasteriser, 64b71bf) with the SAME outlines made
  example_007 WORSE — 20.90% divergent pixels vs 18.38% for the
  regular rasteriser.  Exact analytic coverage of the correct outline
  still does not reproduce pdfium's glyph AA; the coverage
  distribution comes from FreeType's own fixed-point cell sweep and
  its 8-bit rounding, which only a bit-exact ftgrays port (or FT
  bitmaps at render time) reproduces.  The experiment code was
  removed; this note records the conclusion.
- The bridge was measured NEUTRAL on the standard-14 fixtures
  (18.38% unhinted vs 18.45% bridged) — expected, since the outlines
  agree; it remains the right tool for embedded-TrueType fixtures,
  where pdfium's bytecode hinting is a real difference.
