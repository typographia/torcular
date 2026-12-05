# Raster partials — second pass (auto/raster2, 2026-11-09)

Scope: close the remaining `spec/raster.allium` partials.  Ownership was
`crates/torcular-render/src/lib.rs`, `crates/torcular-render/src/cpu.rs` and
their unit tests, plus `spec/raster.allium`; `torcular-content` was not
modified.

## Status summary

| Rule | Status after this pass | Tests |
|---|---|---|
| R12 `CmykImagesCompositeWithDarken` | withdrawn: the hint is not observable | `a_cmyk_image_paints_with_its_own_blend` |
| R10 `ImageOwnSMaskSuppressesTheGraphicsStateSMask` | implemented | `image_own_smask_suppresses_the_graphics_state_soft_mask` |
| R8 `LuminanceSoftMaskUsesRec601AndTransfer` | partial (non-default /BC not plumbed) | `luminance_soft_masks_use_rec601_weights_and_transfer`, existing `a_soft_mask_modulates_the_group_alpha` |
| R6 `InterpolateSelectsBilinearAndMinificationIsAreaAveraged` | partial (needs content plumbing) | existing `stretch_weights_sums_to_one`, `pdfium_stretch_*` |
| R14 `PatternCellIsRasterisedOnceThenReplicated` | partial (needs content plumbing) | none |
| R15 `GlyphOriginsAreSnappedWithAdvanceCorrection` | partial (needs content plumbing) | none |

## R12 `CmykImagesCompositeWithDarken` — withdrawn

**What pdfium does.** `CPDF_ImageRenderer` sets `blend_type_ =
BlendMode::kDarken` for DeviceCMYK/Separation/DeviceN images on its direct
path (`cpdf_imagerenderer.cpp:155-184`): an ExtGState must be in force,
fill overprint on, `/OPM 0`, unit `/CA` and `/ca`, a Normal blend, no own
`/SMask` and no pattern tint.  The hint is then handed to the device
(`StretchDIBitsWithFlagsAndBlend`, `cpdf_imagerenderer.cpp:505-513`).

**What pdfium paints.** The device does not apply it: a white DeviceCMYK
image drawn over a blue page comes out white, with or without
`/op true /OPM 0`, and with or without an ExtGState at all.  pdf.js and
MuPDF agree.  Emulating the hint therefore darkened every CMYK image that
had page content beneath it.  Measured: `125944523.pdf` (a CMYK logo over
text) 0.00061 -> 0.00195 against pdfium, and a synthetic
white-CMYK-over-blue page painted (0,0,255) instead of (255,255,255).

**Now.** The override is gone; a CMYK image composites with the
graphics-state blend like any other image.  The overprint parameters
(`/OP`, `/op`, `/OPM`) are not parsed, because nothing else consumes them
and the hint's gate turned out to be unobservable.

**Evidence.** `crates/torcular-render/src/cpu.rs`, `DrawOp::Image` arm;
probes in `docs/notes/raster-parity.md`.

**Regression test.** `a_cmyk_image_paints_with_its_own_blend`: a white CMYK
image over blue covers the blue, exactly like the RGB image.

**Still open.** `torcular-content` classifies Separation and DeviceN image
colour spaces as RGB (and assumes three raw components); the renderer never
sees them as `ImageColorSpace::Cmyk`.  That is a content-layer
classification/decoding gap, unrelated to the blend.


## R10 `ImageOwnSMaskSuppressesTheGraphicsStateSMask` — implemented

**Before.** `DrawOp::SoftMask` rendered the whole masked span into one
buffer and multiplied the ExtGState mask over it, so an image's own
`/SMask` and the graphics-state mask both applied.

**Now.** The soft-mask arm splits the span into masked runs and exempt
images.  An image carrying its own `/SMask` is painted straight to the
canvas at its position in z-order (a parent clip or outer mask is still
passed through), while the surrounding runs are rendered into a temp buffer
and composited through the luminance/alpha mask.  Clip groups inside the
span are split along the same boundaries, so a `W n` clip wrapped around an
exempt image is retained on that image while the sibling marks keep the
graphics-state mask.  Other objects in the same span keep the
graphics-state mask, and the exempt image is not unmasked retroactively.

**Evidence.** `crates/torcular-render/src/cpu.rs`, `DrawOp::SoftMask` arm,
`contains_exempt_image` and `split_soft_masked_ops`; pdfium
`cpdf_renderstatus.cpp:681-688` clears `pSMaskDict` when the image
dictionary has an `SMask` key before the object is rendered.

**Regression test.**
`image_own_smask_suppresses_the_graphics_state_soft_mask`: a fully opaque
red image with an opaque own `/SMask` inside a 50% luminance graphics-state
mask stays red; the same image without an own `/SMask` is blended to pink;
and the exempt image wrapped in a left-half clip stays red inside the clip
and is absent outside it.

**Decision for a human.** Suppression is keyed on the decoded `/SMask`
(`ImageData.smask.is_some()`), because the display list does not carry raw
dictionary-key presence.  If an `/SMask` key exists but the mask stream
fails to decode, pdfium still discards the graphics-state mask; Torcular
would apply it.  Carrying a `has_smask_key` flag would close that corner
(content-layer plumbing).  An image nested inside a transparency
`DrawOp::Group` (a form) does not suppress the mask: pdfium applies the
mask to the form object, and the group is left indivisible.  A
non-`Clip`, non-image wrapper with its own semantics would need the same
treatment if one is added.

## R8 `LuminanceSoftMaskUsesRec601AndTransfer` — partial (narrowed)

**Before.** The mask group rendered into a transparent buffer and
`tiny_skia::MaskType::Luminance` converted it with Rec.709 weights
(0.2126/0.7152/0.0722) and unpremultiplication.

**Now.** A luminosity mask group renders over an opaque black backdrop (the
default `/BC`), and `luminance_mask` converts the composited channels with
pdfium's Rec.601 byte weights `(30R + 59G + 11B) / 100`
(`FxRGB2GRAY`, `fx_dib.h:210`; `cpdf_renderstatus.cpp:1575-1590`).  The
`/TR` LUT is still applied after the luminance conversion, indexed by the
luminance byte.  Alpha-subtype masks keep the alpha-channel path and the
same transfer LUT.

**Evidence.** `luminance_mask`, the `DrawOp::SoftMask` arm; pdfium
`cpdf_renderstatus.cpp:1531-1536` (`Clear(background_color)`) and
`1604-1613` (default `/BC` is opaque black).

**Regression test.** `luminance_soft_masks_use_rec601_weights_and_transfer`:
a pure red mask gives 76/255 coverage (Rec.601, not Rec.709), and a
transfer LUT with only index 76 opaque proves the LUT is applied after the
Rec.601 conversion.  `a_soft_mask_modulates_the_group_alpha` still covers
the grey luminance path.

**Exactly what is missing (gap R8).** A non-default `/BC` cannot be
represented: `torcular-content` does not read the `/SMask /BC` array and
`DrawOp::SoftMask` has no backdrop field.  Closing the rule needs
`SoftMask` to carry the backdrop colour (converted through the mask group's
`/CS`) from `interp.rs`; the renderer already fills a backdrop, so the
change would be a field plus the parser.  The mask group's `/Group /CS` is
likewise not carried, so a non-RGB mask group is decomposed as RGB.

## R6 `InterpolateSelectsBilinearAndMinificationIsAreaAveraged` — partial

Already implemented: `stretch_weights` uses pdfium's 16.16 area weights
(summing to exactly `1 << 16`) for minification and nearest sampling at the
destination pixel centre for magnification; arbitrary/rotated matrices use
the bilinear transform.

**Exactly what is missing.** `/Interpolate` is not parsed by
`torcular-content` and is not a field on `ImageData`/`DrawOp::Image`, so
the bilinear override cannot be selected.  The very-large-source bilinear
force (`cpdf_imagerenderer.cpp:443-446`, `kHugeImageSize = 60_000_000`
bytes) is also not modelled.  Needs an `interpolate: bool` (or an image
sampling policy enum) plumbed from the image dictionary into the display
list.

## R14 `PatternCellIsRasterisedOnceThenReplicated` — partial

The content layer expands the tile grid itself in
`Interpreter::emit_tiling_pattern` and re-runs the pattern form per tile,
emitting ordinary path/image ops per tile.  The display list has no
pattern-cell representation, so the rasteriser cannot rasterise the cell
once and replicate it.

**Exactly what is missing.** A `DrawOp` pattern variant carrying the cell
`DisplayList`, `/Matrix`, `/BBox`, `/XStep`/`/YStep`, the paint type
(coloured/uncoloured) and the tiling type, emitted by `interp.rs`; the
rasteriser would then render the cell to an offscreen bitmap once, clip
tiles to the path and replicate it, tinting an uncoloured pattern with the
fill colour.  This is a content-layer data-model change, not a renderer
fix.

## R15 `GlyphOriginsAreSnappedWithAdvanceCorrection` — partial

An unrotated glyph path already snaps its origin to the device pixel grid
in the `DrawOp::Path` arm (`glyph_origin`, only when `viewport.rotate ==
0`).

**Exactly what is missing.** Rotated-text snapping and the
accumulated-fractional-advance correction.  The display list carries only
the bbox and origin, not the unhinted advance or the accumulated error, so
the rasteriser cannot reconstruct the drift.  Needs `interp.rs` to carry a
per-glyph unsnapped advance and/or accumulated error (or the snapped origin
computed there).

## Files changed

- `crates/torcular-render/src/cpu.rs` — CMYK `effective_blend` in the
  `DrawOp::Image` arm; `luminance_mask`; `/BC` black fill and Rec.601
  conversion in the `DrawOp::SoftMask` arm; masked-run splitting and
  `image_with_own_soft_mask`; three regression tests.
- `spec/raster.allium` — R12/R10 markers closed; R8 narrowed; R6/R14/R15
  partial notes state the exact missing plumbing and evidence.
- `docs/notes/auto-raster2.md` — this file.

## Commits (branch `auto/raster2`)

- `0c1e820` feat(render): CMYK Darken, image SMask precedence, Rec601 soft
  masks (R12/R10/R8)
- (docs commit follows this file)
