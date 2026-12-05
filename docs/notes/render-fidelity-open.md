# Render fidelity: hinting, CJK substitution, path AA

These three are **not** conformance gaps.  ISO 32000-1 leaves glyph
rasterisation, substitute-face choice and edge coverage to the
implementation; the differences below are fidelity gaps against pdfium's
particular FreeType/Skia build.  None has a corpus page above 0.005 that is
attributable to it today (the raster gate is 829 checked / 808 pass / 21
golden-only / 0 fail, live-diff over 0.005: six pages, all registered
reference disagreements).

## TrueType hinting

**Reference.** pdfium has two FreeType load paths:

- **bitmap** (`CFX_Face::LoadGlyph`, `cfx_face.cpp:1210-1213`):
  `FT_LOAD_NO_BITMAP | FT_LOAD_PEDANTIC`, adding `FT_LOAD_NO_HINTING` only
  when `!IsTtOt()`.  Every SFNT TrueType glyph is hinted.
- **outline** (`CFX_Face::LoadGlyphPath`, `cfx_face.cpp:1326-1329`):
  `FT_LOAD_NO_BITMAP`, adding `FT_LOAD_NO_HINTING` unless
  `IsTtOt() && IsTricky()`.  `DrawTextPath` (`cfx_renderdevice.cpp:1320+`)
  uses this path, so **most large text is unhinted in pdfium**; only faces
  with `FT_FACE_FLAG_TRICKY` get a hinted outline.

**Torcular.** Small glyphs go through the FreeType bitmap path with
`hinted = glyph format is glyf` (`font.rs:render_face`), so TrueType bitmaps
already match pdfium's hinted stems.  Large text goes through outlines:
skrifa's unhinted outline reaches tiny-skia.  `TORCULAR_HINTING=1` wires
skrifa's TrueType bytecode interpreter, and the C2 run is **net negative**
(733/18 vs 735/16; two embedded-TT fixtures go 0.063/0.075), because skrifa's
interpreter does not produce FreeType's point positions.

**What the investigation shows.**  A global "hint every TrueType outline"
switch would be **wrong**: for an ordinary `glyf` face pdfium deliberately
loads the path unhinted, which is what skrifa already gives us.  The only
missing case is a **TRICKY** face (`FT_FACE_FLAG_TRICKY`, fonts whose design
depends on the bytecode interpreter), where pdfium hints the outline.  A Rust
hinter is still the wrong tool: skrifa's interpreter does not reproduce
FreeType's point positions (C2 733/18 vs 735/16, embedded-TT fixtures
0.063/0.075).

**Implemented (2026-11-28).**  `torcular-freetype::face_is_tricky` reads
`FT_IS_TRICKY` from the shared face cache, and the outline path now hands a
TRICKY `glyf` face to `glyph_outline_events(.., hinted = true)` while every
other face keeps skrifa's unhinted outline.  The CLI enables the
`freetype-hinting` feature by default; `TORCULAR_HINTING=1` still hints all
TrueType outlines for A/B, and `TORCULAR_NO_FREETYPE=1` disables the bridge.
The CFF-substitute FreeType branch is now gated by `TORCULAR_HINTING`, so
enabling the feature does not change ordinary pages.

Tests: `torcular-freetype` (7 passed) flags a Liberation Sans copy whose
family is renamed `cpop Test` as TRICKY, shows that hinting changes an
ordinary face's outline, and that the TRICKY face still produces one.  The
regression test `tricky_font_outline_uses_freetype_hinting` in
`torcular-content` compares the same glyph through the TRICKY and ordinary
copies: the TRICKY outline differs from skrifa's unhinted one and its first
point equals FreeType's hinted move-to.  No system or corpus font scanned so far is TRICKY (653
system faces, 0; the corpus uses mostly non-embedded faces), and the full
raster gate stays 829/808/21/0, so the branch is dormant until such a
document appears.

**Recommendation.**  Keep it; revisit only with a real TRICKY fixture.  Do not
switch the general outline path to hinting and do not revisit skrifa hinting.

## CJK substitution

**Reference.**  A non-embedded font may be substituted; the standard fixes no
face, metrics or fallback order.  pdfium resolves through fontconfig and the
host's installed faces, so its choice is machine-dependent
(`fx_linux_impl.cpp`).

**Torcular.**  The deterministic bundle ships Latin faces only; known CJK
families alias to installed CJK faces when system fonts are enabled
(`ch_1` over-8 drops 72.69% -> 11.12% with system fonts).  `3bigpreview`'s
Japanese Mincho run is the registry example: pdfium's substring match finds a
system face, ours picks AR PL UMing Light, and the glyph ink differs by design.

**Options.**  (a) keep the deterministic bundle and accept the fixture (the
gate stays reproducible); (b) bundle a CJK face (size, licence); (c) make
system-font mode the native default while keeping the deterministic bundle
for wasm/gates.  **Recommendation:** (a) as the default, document (c) for
product builds; do not try to imitate fontconfig's tie-break.

## Path anti-aliasing

**Reference.**  Skia's analytic AA computes exact trapezoid coverage per
pixel (`SkScan_AAAPath`); pdfium's path fills use it.  tiny-skia uses 4x4
supersampling: 16 coverage levels, with measured edge errors up to +/-32 grey
levels (skia-safe A/B: 0.7 coverage -> 63 vs 76; 0.1 -> 255 vs 229).

**The old attempt.**  The fork's first `scan::exact_aa` integrated whole
scanline spans, not pixel area; wired in it made `ch_1` 0.00093 -> 0.11863
and `3bigpreview` 0.00743 -> 0.04678.  That version was not a candidate.

**Implemented (2026-11-27).**  `scan::exact_aa` is now a cell-accumulation
rasteriser: each pixel row is cut at every integer column, the active edges
are sorted at the slice midpoint, and the trapezoid areas are accumulated
with 1/256 sub-pixel precision; NonZero/EvenOdd use the winding count, not a
clamped signed area.  Curves flatten at 0.2 device px, and the output feeds
the existing `blit_anti_h` RLE interface.  It is the default fill rasteriser;
`TORCULAR_SUPERSAMPLE_AA=1` restores 4x4.

**A/B (829 pages, same binary).**  165 pages better, 66 worse, 598 unchanged;
the worst regression is +2.5e-5, the best improvements -0.0011
(`2_uncolor_tiling` 0.00405 -> 0.00298, `action_hide_show_form` 0.00187 ->
0.00075, `xfermodes2` 0.00586 -> 0.00520).  The >0.005 count stays six and
the raster gate stays 829/808/21/0.  `ch_1` 0.00093 -> 0.00066.

**Cost and limits.**  Synthetic path fills are 1.5-1.7x slower
(`examples/aa_bench.rs`, 1000 circles/stars at 512x512); end-to-end `ch_1`
at 144 dpi goes 0.04 s -> 0.05 s.  Self-intersecting edges are sorted once
per slice, so a crossing inside one slice keeps a small local area error.
Curve flattening has a 0.2 px chord bound (small circles lose ~1% area).
The crate's full no_std build is still blocked by an unrelated `std::env`
debug path in `pipeline/highp.rs`; this module itself builds under
`no-std-float`.

**Recommendation.**  Default on; keep the opt-out for performance-sensitive
builds and re-check wasm frame times.

## Decision summary

| Item | Spec position | Reference delta | Recommendation |
|---|---|---|---|
| TT hinting (large text) | implementation-defined | only TRICKY faces are hinted by pdfium | unhinted is correct; add a TRICKY-only FreeType outline branch if a face needs it |
| CJK fallback | implementation-defined | host fontconfig dependent | keep deterministic bundle; document system-font mode |
| Path AA | implementation-defined | 4x4 quantisation vs analytic | analytic coverage is the default; `TORCULAR_SUPERSAMPLE_AA=1` opts out |
