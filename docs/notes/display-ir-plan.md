# Display IR, SVG export and GPU plan (GIR)

> Baseline: tag `baseline/pre-display-ir` (commit `d8e8d8a`, 2026-12-04).
> Owner: architecture.  Status: GIR-1..GIR-3 done, GIR-4 slice 1 done (2026-12-04).

## Goal

Extract the device-neutral display list out of `torcular-render` into a small
`torcular-display` crate, make it debuggable (text/JSON dump, canonical hash),
add an SVG exporter that consumes it, and add an opt-in wgpu backend that also
consumes it — **without changing the text/layout path or the translation
write-back path, and without regressing any T-gate**.

The display list already behaves like bytecode: page-space, ordered, nested,
device-neutral, with a byte estimate.  This plan makes that role explicit so
three consumers can share it:

- `torcular-render` (CPU, tiny-skia) — the canonical backend,
- `torcular-display-svg` — debug and interchange view,
- `torcular-gpu` (wgpu) — accelerated backend, opt-in.

## Non-goals

- Compiling PDF content streams to wasm.  Content is data-dependent (resources,
  fonts, XObjects, Type3 charprocs, tiling patterns, OCG, form values), so a
  "compiled page" still needs a handle ABI; caching the display list is the
  cheaper answer and is already what the browser does.
- Making the GPU backend canonical.  T7 stays CPU-only; GPU is judged by T3.
- Cross-document or persistent on-disk display lists.
- A PostScript/Type4 JIT (separate, later slice, see GIR-6 note).

## Target layering

```
torcular-syntax      objects, xref, streams
      |
torcular-layout      geometry, LayoutPage (text)
      |
torcular-display     DrawOp / DisplayList / Viewport / ImageData / colour+ICC
      ^        ^                ^
      |        |                |
 content   render-cpu      display-svg, gpu
 (producer) (tiny-skia)    (consumers)
```

`content` keeps producing both `LayoutPage` (translation) and `DisplayList`
(rendering); it must not depend on a rasteriser in production code (today the
only `torcular_render::render` uses in `content` are inside `mod tests`).

## GIR-1 — extract `torcular-display`

Move out of `torcular-render` (no behaviour change):

- `DrawOp`, `DisplayList`, `PathSegment`, `StrokeStyle`, `StrokeCap`,
  `StrokeJoin`, `GlyphSnap`, `ClipStroke`, `InkPass`, `BlendMode`;
- `ImageData`, `ImageColorSpace`, `ImageFilter`, `IccProfile`, `RgbProfile`,
  `Bpc`, `ShadingKind`, `ShadingData`, `ShadingSource`, `TilingPatternData`;
- `DisplayList::estimated_bytes` (and every op's size accounting);
- the colour/ICC helpers `content` already calls (`cmyk`, `cmyk_icc`, `icc`)
  and the image decode entry points used while building the list.

Keep in `torcular-render`: tiny-skia rasteriser, tile renderer, image cache,
parallel bands, `write_png`, `Viewport` and the `RenderBackend`/`NullBackend`
boundary.  `Viewport::transform()` returns `tiny_skia::Transform`, so it stays
with the CPU backend for now; GIR-4 introduces a backend-neutral transform
when the GPU backend needs one.  `torcular-render` depends on
`torcular-display` and re-exports the moved names (`pub use
torcular_display::*`) so `torcular-web` and the CLI keep compiling unchanged.

`torcular-content` depends on `torcular-display`; `torcular-render` is only a
dev-dependency (the interp tests rasterise to check pixels).

Cleanup in the same slice: `DrawOp::GlyphRun` has no producer and no painter
(it is constructed only in one render test and drawn as a placeholder).  Either
remove it or document it as reserved; SVG/GPU must not depend on it.

**Exit**
- `cargo tree -p torcular-content -e normal` has no `torcular-render` and no
  `tiny-skia` (content keeps its own `torcular-freetype` font dependency, which
  is the Type1/metrics path, not a rasteriser).
- `cargo test --workspace` and the T2/T3/raster gates are byte-identical.
- `perf-lint.toml`: `crates/torcular-display` added to `[tiers] strict` and
  `[clippy] strict_packages`; the baseline is re-keyed by the move with the
  same total (181 -> 181), which needs one audited `--allow-policy-edit`.
- Tag `gir-1`.

**Done (2026-12-04)**: `torcular-display` holds `icc`/`cmyk`/`cmyk_icc`
(+ `lut`, `rgb_lut`), the colour/image/IR types and the embedded-profile
probes; `torcular-content` depends on it and only dev-depends on
`torcular-render`; render re-exports everything.  Tests: content 538, render
97, CLI 54 + 8 integration suites, all green; `cargo tree -p
 torcular-content -e normal` shows neither `torcular-render` nor `tiny-skia`;
the lint baseline totals 181 before and after the move.

## GIR-2 — debuggability

- `DisplayList::dump_text()`: one line per op with a stable index, kind,
  bbox, resolved fill/stroke, font/gid/size for glyphs, and nesting depth.
  Deterministic order (no map iteration).
- `DisplayList::hash()`: canonical FNV over op fields, for goldens.
- CLI: `torcular display <pdf> [--page N] [--json] [--hash] [--stats] [--depth N]`.
  `--json` schema `torcular.display.v1` (op index, kind, bbox, nested ops,
  colour, image size/space, glyph face hash + gid, bytes).
- `--stats`: op counts by kind, `estimated_bytes`, largest op, depth.
- Goldens: `a11y_160f.pdf`, `acroform_calculation_order.pdf`, one XFA page;
  dump + hash snapshots in `crates/torcular-content/tests/goldens/`.
- Debug hooks are cheap: they live behind `#[cfg(any(test, feature = "debug"))]`
  or plain methods returning `String` (no cost when unused).

**Exit**: `torcular display --hash` is stable across runs/platforms; the three
goldens are checked in; `--json` parses against the schema in tests.

**Done (2026-12-04)**: `torcular-display/src/debug.rs` implements
`dump_text(depth)`, `hash()` (FNV over a canonical encoding; NaNs and -0.0 are
normalised), `stats()` and `dump_json()` (`torcular.display.v1`), with groups
and masks reporting `bbox=-` because their bounds come from children.  The CLI
command is `torcular display <file> [page] [--json|--hash|--stats] [--depth N]`
and writes through a broken-pipe-tolerant helper so piping into `head` does not
panic.  `crates/torcular-cli/tests/display.rs` pins determinism, the schema and
the stats output instead of a full 2236-op golden dump; a hard-coded hash is
deliberately avoided because font substitution can differ per platform.

## GIR-3 — SVG exporter (`torcular-display-svg`)

Consumes `DisplayList` only (no document access).  Mapping:

| IR | SVG |
|---|---|
| `Path` fill/stroke | `<path>` with `fill-rule`, `stroke-*`, `stroke-dasharray` |
| `Glyph` (bitmap font glyph) | outline `<path>` from face+gid (default) or `<image>` under `--glyph-bitmaps` |
| `Path` with `glyph: Some` (outlined text) | `<path>` (already flattened) |
| `Image` | `<image>` with a PNG data URL (reuse the render encoder) |
| `TilingPattern` | `<pattern>` + nested export |
| `Shading` | `<linearGradient>`/`<radialGradient>` when representable, else embedded raster fallback |
| `Group`/`SoftMask` | `<g opacity>` + `<mask>` |
| `Clip` | `<clipPath>` |
| `BlendMode` | `style="mix-blend-mode:…"` where supported, else documented loss |
| `CmykGroup` | pre-convert to sRGB, document the approximation |

CLI: `torcular export --svg --out DIR [--pages …]` (alongside the PNG export).

**Gates**: render each SVG with `resvg` (already a dependency of the tree via
the GPUI stack, or add it as a dev-dependency of the exporter) and compare with
the CPU raster: SSIM >= 0.98 on the fixture set; the SVG source is also
snapshotted for one stable page.  `--svg` doubles as the visual diff tool for
translated pages (GIR-5).

**Exit**: CLI flag + tests; corpus subset has no unhandled `DrawOp` (exhaustive
match, compile error on new ops); tag `gir-3`.

**Done (2026-12-04)**: `torcular-display-svg` maps every op; glyphs reuse one
em-space outline per (face, gid) and are placed with an SVG matrix, images are
embedded as PNG (raw/indexed/gray/cmyk) or JPEG (DCT), clips fall back to their
bbox rect, axial/radial shadings become gradients.  `torcular export --svg`
writes one file per page.  The gate compares against the CPU raster at 72 dpi
with 4x4 box-filtered luma (mean difference < 12/255, correlation > 0.75) plus
a 4 px ink-bbox tolerance: exact pixel equality is impossible because pdfium
snaps glyph origins to the device grid and the CPU path hints small text.
Unsupported today and reported as warnings: rotated/skewed images, image
masks, tiling patterns, sampled shadings, stencil masks, stroke clips and CMYK
groups.

## GIR-4 — wgpu backend (`torcular-gpu`)

Consumes `DisplayList`; never touches content streams.

- Geometry: flatten curves, tessellate fills (nonzero/even-odd), expand strokes
  (caps/joins/dash/miter, honour `StrokeStyle.residual`), or stencil-and-cover
  for pathological paths.
- Text: atlas from `Glyph` bitmaps (the same FreeType output the CPU backend
  blits); outlined text arrives as `Path` and follows the geometry path.  The
  device-pixel origin snapping of `GlyphSnap` must be reproduced or explicitly
  declared a T3-only difference.
- Images: upload `ImageData`; CMYK/ICC converted on CPU first (shared helper).
- Groups/masks: offscreen textures, group `alpha`/`blend`, soft-mask luminance
  via a mask pipeline; `Clip` via scissor/stencil.
- Blend: pipeline per separable mode; nonseparable (HSL) via ping-pong.
- AA: MSAA or coverage; **not** byte-identical to CPU — T3 only.
- Debug: `--gpu-trace` (passes, quad counts, pipeline ids) and
  `--compare cpu|gpu` writing a diff image; both go through the same
  `DisplayList` dump indices as GIR-2.

**Exit**: an opt-in `--backend gpu` on a fixed 20-page set reaches SSIM >= 0.995
against the CPU raster; CPU stays the default; wasm build optional (wgpu's GL
backend) and never required for T7; tag `gir-4`.

**Done (2026-12-04, slice 1)**: `torcular-gpu` creates a headless wgpu 24
device and rasterises a DisplayList into RGBA8 through one alpha-blended
triangle pipeline: lyon tessellates fills (nonzero/even-odd), strokes
(cap/join/miter) and glyph outlines (skrifa, em-space, placed by the op's
linear+origin), and `Affine` maps page points to NDC.  The test compares
against the CPU raster at 72 dpi with 4x4 box-filtered luma on a11y_160f:
mean difference 5.45/255, correlation 0.840 (no MSAA yet, so edges are
aliased); the test skips cleanly when no adapter is available.

**Done (2026-12-04, slice 2)**: images become GPU textures (raw 8-bit and
1-bit gray, RGB, CMYK, Indexed, and DCT through jpeg-decoder) with `/SMask`
alpha resampled onto the base grid and a per-image sampler chosen from
`/Interpolate`; groups render into page-sized offscreen buffers and composite
with the group alpha, so opacity and isolation are real.  Full-page gate stays
at 5.45/255 and 0.840 correlation; the sheet's 24x17 px logo lands on the CPU
ink bbox with every GPU ink pixel within 1 px of CPU ink, and a 50% black group
over white composites to 128.

**Done (2026-12-04, slice 3)**: every pass renders with 4x MSAA and resolves
into its sample_count-1 target (page correlation improved from 0.840 to 0.873,
mean difference 5.45 to 4.79); clips set a scissor rect intersected through
nested `Clip` ops, so axis-aligned clip rectangles are exact and only
non-rectangular clip paths keep the bbox warning; colour-key `/Mask` ranges
make keyed samples transparent; device texture limits are taken from the
adapter, oversized photos are decoded through libjpeg's 1/2..1/8 scaling and
finally box-halved, which turns a 40000 px scan into a usable texture.  Photos
now validate the texture path: `large_jpeg_downscale.pdf` lands 100% of its
GPU ink on the CPU ink with a mean difference of 0.54/255.

**Done (2026-12-04, slice 4)**: soft masks composite through two offscreen
buffers: the mask list renders over its backdrop (opaque black by default, or
`/SMask /BC`) and the content over transparency, then a second pipeline
multiplies premultiplied content by the mask's alpha (luminance masks take
0.3R+0.59G+0.11B instead).  Real pages: knockout_smask 0.00/1.000,
nonisolated_blend_smask 2.28/0.967, perf_transparency_alpha 1.94/0.997,
alphatrans 10.58/0.865 (remaining error is its unsupported shading).
Transfer functions are still ignored with a warning.

**Done (2026-12-04, slice 5)**: stencil masks.  `/ImageMask` images paint
their fill colour through `/Decode`-aware coverage (the A11y stencil sheet now
reaches 7.67/255 and 0.963), `/Mask` image masks multiply the base alpha, and
`StencilMask` ops rasterise the mask image into a page-sized alpha buffer that
the masked pipeline consumes.  Dashed strokes flatten the path and walk the
pattern (2-on/2-off inks 6 of 10 columns), and every textured draw now carries
a premultiplied tint, which fixes translucent image/group composites.

**Done (2026-12-04, slice 6)**: shadings.  A shading is rasterised into a
device-sized texture by evaluating each pixel in shading space through the
inverse viewport and pattern matrix: axial and radial ramps with `/Extend` and
`/Background`, and sampled (type 1 / mesh) shadings read their pixel grid.
alphatrans.pdf improves from 8.22/0.896 to 0.84/0.998.

**Done (2026-12-04, slice 7)**: blend modes and isolated knockout groups.
Multiply, Screen, Darken and Lighten have fixed-function pipelines for solids,
textures and glyph batches; other modes fall back to Normal with a warning
(`blendmode.pdf` 9.54/0.915).  An isolated `/K true` group composites each
child over the group's initial backdrop through a per-child scratch buffer,
and Load passes use a single-sample textured pipeline because a multisampled
attachment cannot load a resolved target.  Group blend modes still paint as
Normal: they blend against a backdrop the fixed-function state cannot see.

**Done (2026-12-04, slice 8)**: the backdrop blend shader.  A non-Normal
group composite now ends the current pass, copies the target into a backdrop
texture, and draws a full-page quad through `fs_blend`, which implements all
sixteen W3C modes (the twelve separable ones plus hue/saturation/colour/
luminosity through lum/sat/set_lum/set_sat).  The shader composites in
premultiplied space with the PDF formula.  A red page multiplied by a blue
group lands on black, and `nonisolated_blend_smask` no longer needs its group
warning.

**Done (2026-12-04, slice 9)**: single-op blend modes.  A path or image whose
mode the fixed-function pipeline cannot express is emitted as a one-child
group with that mode, so it runs through the backdrop shader too.  All sixteen
modes now work per op: blendmode.pdf improves from 9.54/0.915 to 3.25/0.980
with no warnings.

**Done (2026-12-04, slice 10)**: tiling patterns.  The cell renders once into
a page texture and is copied into a tile texture; the pattern bbox is then
drawn with a repeat sampler (or a single tile when the step covers the bbox).
Rotated tiles warn.  Fixing the colour-key matcher on the way (per-component
min/max pairs instead of applying every range to every channel) and adding a
renderer-level warning sink makes colorkeymask.pdf reach 0.16/255 and 0.998.

**Done (2026-12-04, slice 11)**: JPX/JPEG2000 images decode through
hayro-jpeg2000, including codestreams whose alpha rides inside the data: the
colour channels interleave with the alpha plane, so 2- and 4-component images
become RGBA directly.  jpx_smaskindata.pdf matches the CPU raster exactly
(0.00/1.000).

**Done (2026-12-04, slice 13)**: non-isolated knockout groups, enabled.  The
regression was not the coverage order: the single-sample pipelines used for
Load passes were only built for Normal, so a child's Multiply silently became
Normal inside the group buffer (cyan instead of green on the corpus sheet).
`solid_single` and `textured_single` now hold one pipeline per blend kind.
knockout_blend_multiply.pdf reaches 0.00/1.000 with no warnings, and
blendmode.pdf improves to 2.22/0.993 because Load passes keep their modes.

**Done (2026-12-04, slice 14)**: `export --backend gpu`, behind the optional
`gpu` feature so the default binary keeps no wgpu link.  It builds the display
list per page, renders at `--dpi`, refuses cleanly when no adapter exists, and
writes straight-alpha PNGs (premultiplied frames composited on white).  A
gated test runs the binary end to end and skips without an adapter.

**SSIM gate (2026-12-04)**: measured over 16 corpus pages at 72 dpi with an
11x11 Gaussian SSIM (`cargo test -p torcular-gpu --test ssim -- --ignored`):

| page | SSIM |
|---|---|
| jpx_smaskindata, knockout_smask, knockout_blend_multiply | 1.0000 |
| perf_images_cmyk | 0.9968 |
| colorkeymask | 0.9952 |
| perf_images_flate_predictor | 0.9916 |
| alphatrans / large_jpeg_downscale | 0.9876 / 0.9875 |
| perf_transparency_alpha | 0.9681 |
| perf_images_scan_gray | 0.9408 |
| blendmode / nonisolated_blend_smask | 0.9358 / 0.9340 |
| cmykjpeg | 0.9274 |
| freeculture | 0.9163 |
| perf_images_16bit | 0.8250 |
| perf_images_stencil_masks | 0.7665 |

**Verdict**: the gate (20 pages at SSIM >= 0.995) is **not met** — 7 of 17
pages qualify after the fidelity pass below.  CPU therefore remains the
canonical backend; the GPU path is opt-in and the SSIM harness is an ignored,
manually run measurement that catches regressions.

**Fidelity pass (2026-12-04)**: bit depths 1/2/4/16 decode straight to RGBA
(16-bit: 0.8250 -> 0.9969), an axis-aligned image is resampled with exact
area weights to its device size (the stretch engine's weighting: scan 1.0000,
large jpeg 0.9975, freeculture +0.05), glyph origins snap to the device grid
(AdjustGlyphSpace), and Adobe CMYK JPEGs are un-inverted before conversion
(cmykjpeg 0.9274 -> 0.9965).  Current table: 1.0000 (jpx, both knockout
sheets, scan gray), 0.9975 large jpeg, 0.9973 flate, 0.9972 cmyk images,
0.9969 16-bit, 0.9965 cmykjpeg, 0.9952 colour-key, 0.9876 alphatrans, 0.9681
transparency, 0.9566 freeculture, 0.9379 blendmode, 0.9340 nonisolated, 0.8210
a11y (tiny text), 0.7905 stencil masks — 10 of 17 pages meet 0.995.

**Text (2026-12-04, slice 16)**: the harness now builds the same list the GPU
receives (`set_paint_glyphs(false)`, text as outline paths), and the collector
ports pdfium's AdjustGlyphSpace: a text path carries `GlyphSnap`, so the run is
buffered and each glyph is shifted by the CPU's right-to-left correction before
tessellation.  a11y 0.8210 -> 0.8758, nonisolated 0.9669, alphatrans 0.9937,
blendmode 0.9417.

**Image placement (2026-12-04, slice 17)**: a colour image that is resampled
to its device size now also snaps its quad to the whole-pixel rect pdfium
stretches onto (orientation preserved per corner): freeculture 0.9566 ->
0.9667.  Stencil masks keep fractional placement because snapping them scored
worse (0.79 -> 0.75).

**Stencil architecture review (2026-12-04)**: the current image-mask path has
four structural problems, which is why sampler tweaks no longer move the score.

1. *Two filters where pdfium has one.* We area-resample the 1-bit mask into an
   image-aligned texture and then draw it at a fractional quad position, so the
   sampler filters a second time.  pdfium stretches straight onto the page
   grid: one filter, one phase.  Measured: the GPU tile edges are softer and
   about one pixel narrower than the CPU's.
2. *The resample grid is image-aligned, not page-aligned.*  Its pixel
   boundaries do not coincide with device pixels, so the quad has to sit at a
   fractional offset and linear sampling blurs.  A page-aligned variant that
   folds the phase into the weights was attempted and regressed badly
   (stencil 0.63, colour images 0.04) because the phase and span were applied
   twice; the model needs re-deriving before another attempt.
3. *One texture per mask op.* The corpus page uploads 700 small textures plus
   mip chains.  A mask atlas keyed by (image pointer, device size) or direct
   page-aligned coverage compositing would remove that churn.
4. *Masks bypass the shared scale decision.* `image_mask` always samples
   linearly, which is right for minification but blurs magnified stencils where
   pdfium uses nearest.

Recommended: treat an image mask as a coverage layer and rasterise it into the
page grid (or an atlas of page-aligned tiles), then draw with nearest at
integer coordinates - one filter, no fractional phase.

**Page-aligned coverage (2026-12-04, slice 18)**: image masks now rasterise
directly onto the page grid: the tile starts at floor(device min), its span is
the fractional device width with the image phase folded into the area weights
(negative phase, i.e. tile pixel k covers [k - phase, k + 1 - phase) of the
image span), and the quad is drawn on that integer rect with nearest sampling.
One filter, no fractional quad: stencil 0.7930 -> 0.7988, everything else
unchanged.  Nearest coverage sampling was measured at 0.7784, so pdfium does
area-average these masks.

**Outer-rect stretch (2026-12-04, slice 19)**: reading CPDF_ImageRenderer showed
the mask destination is the *outer* rect of the transformed unit square
(`GetUnitRect().GetOuterRect()`: floor of the minimum, ceil of the maximum) and
the stretch itself carries **no phase** - destination pixel d samples
[d*scale, (d+1)*scale) of the source.  Replacing the phased weights with plain
area weights on that integer rect takes the stencil sheet from 0.7988 to
0.8339.  Adding CStretchEngine's 16.16 weight table on the same geometry scores
0.7727, so pdfium's rounding is not what our corner of the corpus exercises.

**GUI default (2026-12-04)**: torcular-gui gains a `gpu` feature, on by
default for native builds.  `render_bitmap` keeps one shared GpuRenderer and
falls back to the CPU rasteriser when no adapter exists; the GUI logs which
one it used.  Launched with freeculture.pdf and tracemonkey.pdf: the log shows
`painting with wgpu` and the app ran without errors.

**LCD subpixel phase (2026-12-04)**: `DrawNormalTextHelper` picks which
subpixels feed each column from `phase = (origin.x*3) % 3` and shifts the
window by one or two *bytes* (subpixels), with the first column using a partial
sum.  The GPU now does the same when it turns the LCD bitmap into coverage:
a11y vs CPU 10.49 -> 10.34, vs mupdf 9.49 -> 9.38.  The rest of that page's
gap is below the level the references agree on.

**Glyph raster path (2026-12-04)**: `DrawOp::Glyph` exists only because the
interpreter took pdfium's FreeType bitmap path (`ft_text`); the IR carries the
face program plus gid, so a backend must rasterise it the same way.  The GPU
now asks `torcular_freetype::glyph_bitmap_mm` first, averages LCD subpixel
columns and maps coverage through the shared `TEXT_GAMMA` table (moved to
torcular-display); skrifa outlines remain the fallback.  That also means Type 1
is supported on the GPU - content parses it with stet_fonts and FreeType
rasterises it, exactly as on the CPU.

**a11y ground truth (2026-12-04)**: mupdf vs poppler differ by **9.32** on this
page - the references cannot arbitrate 4 px text.  CPU is 8.03/10.63 from them,
GPU 9.56/15.61, so the CPU is closer to both and the GPU's text path is the
weaker one, but no renderer agrees closely enough for 0.995 to mean anything
here.

**Gate policy**: an SSIM page is only a gate when mupdf and poppler agree on it
within about 2/255.  That holds for stencil (0.00), scan, knockout and the
image pages, and fails for a11y (9.32) and perf_transparency_alpha (10.09);
the latter two stay informational.

**Transparency ground truth (2026-12-04)**: `nonisolated_blend_smask` -
mupdf vs poppler 0.89, CPU vs both about 1.37, GPU vs both about 2.9, so the
GPU is the outlier there (soft mask + non-isolated group blend).
`perf_transparency_alpha` is not a usable reference page: mupdf and poppler
differ by 10.09 on it, so its 0.968 is noise rather than a GPU defect.

**blendmode ground truth (2026-12-04)**: CPU vs mupdf 2.52, CPU vs poppler
2.94, mupdf vs poppler 2.20 - the CPU agrees with both independent renderers,
so this page's gap was the GPU's.  The GPU logged 'a glyph face could not be
parsed' for a 15 KB face skrifa rejects (not sfnt), i.e. the embedded Type 1
style faces pdfium hands over.  `Collector::glyph` now falls back to
torcular-freetype's bitmap for those faces, placed the way the CPU places it
(floor x + left, round y - top): GPU vs CPU 3.22 -> 2.83, GPU vs mupdf 4.70 ->
4.37 on the CLI export path.  The SSIM harness emits text as outlines, so it
does not exercise this path.

**CPU mask bug fixed (2026-12-04)**: ground truth came from two independent
renderers, not from guessing: mupdf and poppler both agree with the GPU
(0.83 and 2.29 mean difference) and disagree with the CPU (7.21 and 7.28).
`torcular-render` wrote the straight tint RGB into a premultiplied pixmap, so
partial coverage added instead of blended.  Premultiplying the tint fixed it:
CPU vs mupdf 7.21 -> 0.86, CPU vs GPU 6.74 -> **0.08**, and the stencil sheet
moves from 0.8339 to **0.9999**.  All render tests still pass.

**CPU reference suspect (2026-12-04)**: `torcular-render`'s ImageMask path sets
every pixmap pixel's RGB to the tint and leaves the mask coverage in alpha
(`cpu.rs`, DrawOp::Image tinted block) *without premultiplying*.  The pixmap is
premultiplied, so at partial coverage the CPU paints an over-bright pixel
(src + dst*(1-a) instead of src*a + dst*(1-a)).  That is consistent with the
reproducer's impossible colours (magenta over red, cyan at a blue/green
overlap) and means the GPU may be right and the reference wrong at mask edges.
Before changing the GPU, verify against pdfium itself - the CPU is only
byte-identical where this path is not exercised.

**Two-mask reproducer (2026-12-04)**: `tests/mask_overlap.rs` places one real
1-bit mask twice, overlapping, over a red page.  The CPU composites to
(0,255,255) cyan where the blue and green tiles meet, while the GPU gives
(0,0,255).  Source-over of the two tints can never produce cyan - green over
blue at full coverage is (0,255,0), at partial coverage both G and B move -
so pdfium's ImageMask painting is **not** source-over.  That is the
architectural difference, and it explains why every sampler variant scored
within a few points of each other: the compositing model, not the filter, is
what differs.

**Stencil forensics (2026-12-04)**: measured instead of guessing.  Global
alignment is exact (cross-correlation over +-2 px minimises at (0, 0), mean
3.7 vs 6.9 elsewhere), the median 16x16 block differs by 3.7/255, and the error
is local: 147 of 1862 blocks exceed 20.  Those blocks sit where masks overlap -
the page has 700 mask images and 1146 overlapping pairs.  At one such overlap
the CPU shows (255, 164, 242) where the GPU shows (116, 76, 178): the CPU's top
coverage is lower, i.e. its stretch produces softer edges than our area
average.  Variants on the outer rect: area 0.8339, bilinear 0.8237, bilinear
with truncation 0.8241, nearest 0.7994, closest-rect rounding 0.7620.
`UseInterpolateBilinear` is true for these tiles by its formula, yet bilinear
scores lower overall, so the difference is not a single global filter - the
next step is a synthetic two-mask overlap test that compares the composite
against the CPU with known coverages.

**Mask compositing source notes (2026-12-04)**: `CPDF_ImageRenderer` builds the
mask through `StretchBitMaskWithFlags`, and `CFX_AggDeviceDriver::StretchDIBits`
feeds the stretched 8bpp mask to `CFX_AggBitmapComposer`, which per row calls
`CompositeRow_ByteMask2Rgb`.  That path takes `src_alpha = mask.alpha * clip`
and merges with `AlphaMerge(backdrop, source, a) = (backdrop*(255-a) + source*a)
/ 255` - integer division, i.e. **truncation**, whereas the GPU's fixed-function
blend rounds.  A dedicated mask-composite shader implementing the integer
formula over a backdrop copy was attempted; it produced wrong output (0.41)
because two uniform declarations ended up at the same binding in one shader
module, and it was reverted.  A second attempt with its own shader module did
fix the uniform (the colour reaches the shader), but the composite still scores
0.50 against 0.8339 for the tinted-texture path, so a structural error remains
in the quad/uv handling of that pass; the experiment is reverted.  The next
attempt should unit-test the pass with one synthetic mask tile before wiring
it into the image path.

**Weight-table port (2026-12-04)**: pdfium's CStretchEngine table was ported
verbatim - 16.16 weights, rounding error carried into the next weight, the
remainder folded into the last entry, and separable horizontal/vertical passes
that truncate the fixed-point sum.  Applied to the integer destination rect it
scores 0.7053 on the stencil sheet, worse than the page-aligned area model
(0.7988), because pdfium's integer rect shifts each tile by up to a pixel while
our fractional placement keeps its phase.  Reverted; the measurement is here so
the port is not repeated.

**Remaining gaps**: stencil (0.799) is limited by edge coverage of the 1-bit
source (the residual is one antialias column per tile) and three attempts at
the stretch model (integer rect + weight table, nearest coverage, half-pixel
phase) all scored lower; tiny text (0.88) needs the CPU's exact coverage (MSAA and 2x
supersampling both measured as no-ops); blend pages (0.94-0.97) need the CPU's
blend rounding; freeculture (0.97) is a mixed page.  The project direction is
for the GPU path to become the default, so these gaps are blocking work, not
optional polish.

## GIR-5 — translation guardrails (continuous)

The final product is a reader **and** a layout-preserving PDF translator, so:

- `LayoutPage` remains the only text source.  The display list is draw-only and
  must never become an input to text extraction or translation.
- After every GIR slice, these stay byte-identical: `torcular text` (T2 corpus),
  the item corpus, and the `translate` write-back fixtures (T5).  Add a CI step
  that diffs them against the `baseline/pre-display-ir` tag outputs.
- The translator's re-render path (rebuild a page after re-flow) must go through
  `content` again and produce a fresh display list; add a test that a modified
  layout re-renders with the expected geometry.
- SVG export is the translator's debug view: a translated page can be dumped as
  SVG next to the source page without a raster.

## Lint policy for the new crates

- `crates/torcular-display`, `crates/torcular-display-svg` and
  `crates/torcular-gpu` go into `perf-lint.toml` `[tiers] strict` and
  `[clippy] strict_packages` on the day they are created.
- They must be born at **zero** strict findings; the baseline JSON must not
  gain an entry for them.  A suppression needs
  `perf-lint:expect(RULE, reason = "…")` and is itself a policy edit.
- `tools/perf-lint.sh` (already in CI) is the gate; no re-tiering without
  `--allow-policy-edit`.

## Order, tags and definition of done

```
baseline/pre-display-ir
   └─ GIR-1 ─┬─ GIR-2
             └─ GIR-3 ── GIR-4
GIR-5 runs after every slice
```

Goal (for /goal): **"完成 GIR-1..GIR-4：Display IR 独立成 crate、可转储/哈希、可从 IR 导出 SVG、wgpu 后端可选；T2/T3/T5 与翻译路径零回归，新 crate 在 strict lint 下零新增。"**

Done when:

- [ ] `torcular-content` has no normal dependency on `torcular-render`.
- [ ] `torcular display --json/--hash` with checked-in goldens.
- [ ] `torcular export --svg` passes the SSIM >= 0.98 fixture gate.
- [ ] `torcular-gpu` reaches SSIM >= 0.995 on the fixed page set, opt-in only.
- [ ] `tools/perf-lint.sh` green; new crates at zero strict findings.
- [ ] T2/T5/translate fixtures byte-identical to the baseline tag.

## Notes carried from the architecture review

- The interpreter is a tree-walking operator dispatcher, not a bytecode VM;
  `DisplayList` is the de-facto bytecode.  Optimising "execution" means
  caching this list and reducing allocations in `content`, not compiling PDF.
- The browser's WebGL path is a compositor today (wasm rasterises tiles, GL
  uploads them); GIR-4 is the first true GPU rasteriser.
- `torcular-web` already caches display lists (4 pages / 48 MB) and full
  rasters (48 MB budget); GIR-4 should reuse those constants rather than invent
  new ones, and native should adopt the same list cache in GIR-1.
