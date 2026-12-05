# Cross-layer rules closed — auto/cross-layer (2026-11-09)

Scope: the last five `[partial]` rules that needed content → render plumbing:
C5, R6, R8, R14 and R15.  Owned files:
`crates/torcular-content/src/interp.rs`,
`crates/torcular-render/src/lib.rs`,
`crates/torcular-render/src/cpu.rs` (plus their tests).
`spec/content.allium` and `spec/raster.allium` were updated with evidence and
`[implemented]` markers.  No vendor/forms/layout/web code changed.

## Status summary

| Rule | Status | Regression tests |
|---|---|---|
| C5 `StrokePatternsPaintWithTheStrokePattern` | implemented | `stroke_pattern_paints_the_stroke_band_with_the_tiling_pattern`, `stroke_pattern_paints_the_stroke_band_with_the_shading_pattern`, `a_stroked_clip_masks_to_the_stroke_band` |
| R6 `InterpolateSelectsBilinearAndMinificationIsAreaAveraged` | implemented | `interpolate_flag_reaches_the_image_data`, `pdfium_stretch_bilinear_samples_when_interpolating`, `a_large_source_image_forces_bilinear_sampling` (existing stretch tests unchanged) |
| R8 `LuminanceSoftMaskUsesRec601AndTransfer` | implemented | `a_soft_mask_uses_its_bc_backdrop`, `a_luminosity_soft_mask_carries_its_bc_backdrop`, `soft_mask_backdrop_converts_bc_through_the_group_cs`, existing Rec.601/transfer test |
| R14 `PatternCellIsRasterisedOnceThenReplicated` | implemented | `tiling_pattern_cell_is_emitted_once`, `uncoloured_tiling_pattern_carries_the_paint_colour`, `a_tiling_pattern_cell_replicates_over_the_step_grid`, `an_uncoloured_tiling_pattern_cell_is_tinted` |
| R15 `GlyphOriginsAreSnappedWithAdvanceCorrection` | implemented | `glyph_run_snaps_origins_and_corrects_the_advance`, `a_glyph_is_painted_at_its_snapped_device_origin`, `fill_only_text_carries_glyph_snapping_data`, `stroked_and_pattern_text_keeps_the_exact_outline_origin` |

`tools/spec-status.py --strict` reports 100 implemented, 0 partial, 0 missing,
0 violated, 0 unmarked.

## C5 — stroked paths paint with the stroke pattern

**Before.** Only fills consulted the selected tiling/shading pattern; a
pattern selected by `SCN` painted the stroke with the last solid colour.

**Now.** `DrawOp::Clip` gained `stroke: Option<Arc<ClipStroke>>`
(`width` + the existing `StrokeStyle`).  The rasteriser builds the clip mask
by stroking the path into a coverage pixmap (pdfium `SetClip_PathStroke`), then
intersects it with the parent mask.  `Interpreter::emit_stroke_pattern` wraps
the tiling/shading pattern marks in that stroked clip and uses the stroke
alpha.  A patterned stroke is emitted after the fill, and no solid stroke is
painted over it (pdfium cpdf_renderstatus.cpp:454-505, 648-660, 1278-1305).
Glyph stroke patterns take the same path.

**Decision.** The clip representation was preferred over a new "pattern paint
on a path" op because it is exactly pdfium's model and it also serves any
future clipped pattern.  The pattern extent is the path bbox expanded by
`width/2 * miter_limit` (the furthest a join can reach); the stroked mask
does the exact clipping.

## R6 — `/Interpolate`, bilinear, area average

**Before.** `/Interpolate` was not parsed; magnification was always nearest.

**Now.** `ImageData.interpolate` carries the flag from `image_data_depth`
(inline images included via the shared parser).  `stretch_weights_with`
produces pdfium's two-tap 16.16 bilinear weights when magnifying and the flag
is set, and keeps the 16.16 area-average weights for minification and nearest
sampling at the destination centre otherwise
(cstretchengine.cpp:116-126, 144-200, 296-315).  `image_forces_bilinear`
forces the flag for sources whose decoded bitmap exceeds
`kHugeImageSize = 60_000_000` bytes (cpdf_imagerenderer.cpp:438-446;
cpdf_dib.h:39).  The fallback draw path (destination too large to pre-scale)
now also honours the flag when choosing its filter quality.

**Decision.** The formal rule pins `MinificationFilter = AreaAverage`, so
`/Interpolate` changes magnification only.  pdfium's Skia backend uses linear
minification when the flag is set, while its `CStretchEngine` keeps the area
weights; this engine follows the stretch engine because that is the reference
used by the existing parity tests.  The huge-image test is `bpp/8 * w * h`
over 60 MB, with 24 bpp RGB, 32 bpp CMYK and 8 bpp Gray/Indexed, matching the
DIB bpp pdfium probes.

## R8 — `/SMask /BC` and the mask group `/CS`

**Before.** A luminosity mask always cleared to opaque black; `/BC` was not
read.

**Now.** `ExtGState.soft_mask_backdrop` parses `/BC` and converts it through
the mask form's `/Group /CS` (`soft_mask_backdrop`): DeviceGray (1),
DeviceRGB (3) and DeviceCMYK (4, shared table).  Missing components read as
zero.  A missing/unusable group or a refused family (Lab, Separation, DeviceN,
non-normal ICCBased) returns opaque black, exactly like pdfium
`GetBackgroundColor` (cpdf_renderstatus.cpp:1604-1638).  Alpha masks keep a
transparent clear.  `DrawOp::SoftMask.backdrop` carries the RGB colour and the
rasteriser fills it before rendering the mask group.

**Decision.** The group `/CS` is used to convert the backdrop only; the mask
group's marks are still composited as RGBA because the interpreter already
resolves each colour operator to RGB.  A CMYK backdrop therefore matches the
reference table, while a group whose content relies on a non-RGB colour space
for compositing is treated as RGB.

## R14 — tiling pattern cell rasterised once, then replicated

**Before.** The content layer expanded the tile grid and re-ran the pattern
form per tile, emitting ordinary path/image ops per tile.

**Now.** `DrawOp::TilingPattern` carries
`TilingPatternData { cell: Arc<DisplayList>, matrix, bbox, x_step, y_step,
colored }`, the pattern colour for uncoloured cells, and the composite
alpha/blend.  The content layer runs the cell once at the pattern origin
(`build_form_display_list_at`, which now delegates to `run_form_with_ctm` so
a form `/Group` also works for mask forms).  The rasteriser renders the cell
once into a pixmap sized to its outer device rect, replicates it with integer
blits over the rounded `/XStep`/`/YStep` grid (signed steps supported), tints
an uncoloured cell from its alpha channel, and composites the tiled screen
once with the op's alpha/blend (pdfium CPDF_RenderTiling::Draw,
cpdf_rendertiling.cpp:82-276).

**Decisions / limitations.**
- The cell bitmap is placed with the ceil device size and a translation, not
  pdfium's `MatchRect` rescale; the difference is subpixel.
- Cell pixmaps are capped at the existing 16 M-pixel intermediate limit and
  the tile grid at 10,000 tiles (pre-existing cap); larger patterns paint
  nothing rather than exhausting memory.
- The old per-op group wrapper around the tile expansion was removed: alpha
  and blend now apply once to the replicated screen, which also avoids the
  previous double application when marks inherited the caller alpha.
- Cells are rasterised once per emitted pattern op.  They are not cached
  across draw ops; the rule only requires one cell rasterisation per pattern
  fill.

## R15 — glyph origins snapped with advance correction

**Before.** Only unrotated glyph paths had their origin snapped (in the
rasteriser); no advance correction, rotated text unsnapped.

**Now.** `DrawOp::Path.glyph: Option<GlyphSnap>` carries the unsnapped page
origin, the page advance to the next glyph, the text-object run id and the
effective font size.  `draw_ops` groups consecutive glyph paths of one run;
`glyph_run_shifts` rounds every device origin (all page rotations), walks the
run right-to-left and moves a glyph one pixel towards its successor when the
true spacing exceeds the snapped spacing by more than 0.5
(cfx_renderdevice.cpp:52-92 `AdjustGlyphSpace`).  The shift is applied as a
page-space translation of the glyph path derived from the inverse viewport
translation, so rotated pages work.  Runs whose device origins are neither in
one column nor one row are snapped but not corrected, matching the reference.

**Decisions.**
- Only mode-0, non-Type3 fill text carries `GlyphSnap`, matching pdfium's
  DrawNormalText path; stroke/fill+stroke (2 Tr etc.), Type3 and pattern text
  go through the outline path and keep their exact position.
- Text whose effective size exceeds 50 device units is not snapped, matching
  pdfium's outline threshold (cfx_renderdevice.cpp:1190-1211).
- The run id is the text-object id, so corrections span multiple `Tj`/`TJ`
  operators in one BT/ET block.

## Files changed

- `crates/torcular-render/src/lib.rs` — `ClipStroke`, `DrawOp::Clip.stroke`,
  `ImageData.interpolate`, `DrawOp::SoftMask.backdrop`,
  `TilingPatternData` + `DrawOp::TilingPattern`, `GlyphSnap` +
  `DrawOp::Path.glyph` (replacing `glyph_origin`).
- `crates/torcular-render/src/cpu.rs` — stroked clip mask, bilinear weights
  and huge-image force, `/BC` fill, tiling cell rasterisation/replication and
  tinting, glyph-run grouping, snapping and advance correction, tests.
- `crates/torcular-content/src/interp.rs` — pattern colour/paint type,
  stroke-pattern emission, `/Interpolate` and `/BC` + `/CS` parsing,
  one-shot pattern cell emission, `GlyphSnap` plumbing, tests.
- `spec/content.allium`, `spec/raster.allium` — markers and evidence.
- `docs/notes/auto-cross-layer.md` — this file.

## Commits (branch `auto/cross-layer`)

- `832331b` feat(render,content): paint stroke patterns through a stroked
  clip (C5)
- `7f59de0` feat(render,content): carry /Interpolate and force bilinear for
  huge images (R6)
- `e819122` feat(render,content): carry /SMask /BC through the mask group /CS
  (R8)
- `81182b4` feat(render,content): rasterise tiling pattern cells once and
  replicate (R14)
- `addb2f5` feat(render,content): snap glyph origins with advance correction
  (R15)
- (a small clippy/docs commit follows this file)

## Verification

```sh
cargo fmt --all
CARGO_TARGET_DIR=/home/nzinfo/.cargo/targets/torcular-wt-cross cargo test -p torcular-render   # 154 passed
CARGO_TARGET_DIR=/home/nzinfo/.cargo/targets/torcular-wt-cross cargo test -p torcular-content   # 43 passed
CARGO_TARGET_DIR=/home/nzinfo/.cargo/targets/torcular-wt-cross cargo clippy -p torcular-render -p torcular-content --all-targets -- -D warnings
CARGO_TARGET_DIR=/home/nzinfo/.cargo/targets/torcular-wt-cross cargo test --workspace
tools/spec-status.py --strict   # 100 implemented, 0 partial
```
