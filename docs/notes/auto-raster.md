# Raster rules closed — auto/raster (2026-11-09)

Scope: `spec/raster.allium` rules R7, R9, R11, R1's remaining pattern
tint and R13's rectangle aliasing.  R6/R8/R10/R12/R14/R15 are untouched
and keep their `[partial]` markers.

## R13 `EvenOddClipAndRectangleAliasing` — implemented

**Before.** `W*` already carried the even-odd rule through `DrawOp::Clip`
(the old `[partial]` note was stale), but every clip was anti-aliased, so
a rectangular clip did not collapse to an integral device rect.

**Now.** A clip whose path is a simple axis-aligned rectangle (or a
form/image bbox with no segments) maps its bbox to the device and fills
the floor/ceil integral rect with anti-aliasing off, matching pdfium's
`SetClip_Rect`.  General paths keep the 8-bpp coverage mask, and a
degenerate path yields an empty mask (clips everything).

**Evidence.** `cpu.rs` `clip_device_rect`, `is_axis_aligned_rectangle`,
the `DrawOp::Clip` arm.

**Regression tests.** `a_fractional_rectangle_clip_is_aliased`,
`a_clip_group_masks_outside_pixels`, `even_odd_clip_masks_the_overlap`,
`even_odd_clip_keeps_its_rule`.

## R1 `StencilMasksPaintInTheFillColour` — implemented (pattern tint closed)

**Before.** An `/ImageMask` decoded and tinted with the last solid fill
colour; a selected tiling/shading pattern was ignored.

**Now.** When an `/ImageMask` is painted while `self.fill_pattern` or
`self.fill_shading_pattern` is set, the content stream emits
`DrawOp::StencilMask` instead of a solid-tinted image.  The raster paints
the pattern marks into a transparent page buffer, builds a page-sized
alpha mask from the stencil (image matrix through the viewport transform,
nearest sampling), and paints the pattern through that mask with the
graphics-state alpha and blend applied once.  This matches pdfium
`DrawPatternImage` (`cpdf_imagerenderer.cpp:330-390`) and pdf.js's
`source-in` mask canvas (`canvas.js:4080-4120`).

**Evidence.** `DrawOp::StencilMask`, `Interpreter::emit_stencil_pattern`,
`unit_square_segments`, the raster `StencilMask` arm and
`image_device_transform`.

**Regression test.** `an_image_mask_is_tinted_with_the_fill_pattern`
(display list and pixels).  The solid-colour and `/Decode` paths remain
covered by `image_mask_paints_sample_zero_and_inverts_with_decode` and
`image_mask_uses_the_fill_colour_tint`.

## R7 `GroupAlphaIsAppliedOnceToTheGroupBuffer` — implemented

**Before.** A form's group alpha was read from the non-standard
`/Group /ca` (or `/CA`) entry, so the real invocation alpha (the fill
constant of the graphics state at `Do`) was baked into every mark inside
the form.  Nested forms could therefore apply the caller alpha more than
once.

**Now.** `FormData` carries `group: Option<FormGroup>` parsed only when
`/Group /S` is `/Transparency`.  At `Do` the form content is wrapped in a
group frame whose constant alpha is the caller's `fill_alpha`; inside the
group `fill_alpha`/`stroke_alpha` are reset to 1 and the blend mode to
`Normal` (pdfium `cpdf_renderstatus.cpp:690-696,794` and the EmbedPDF
fix at `cpdf_renderstatus.cpp:421-445`; pdf.js `canvas.js:3448-3468`).
A form without `/Group` keeps per-object alpha, as the rule requires.

**Evidence.** `crates/torcular-content/src/interp.rs` (`FormGroup`,
`run_form`, `push_frame_to_parent`), `crates/torcular-render/src/cpu.rs`
(`DrawOp::Group` applies `opacity` once to the composited buffer).

**Regression tests.** `group_alpha_is_applied_once_to_the_form_buffer`,
`a_form_without_group_inherits_alpha_per_object` (content/display-list
and pixel level), `group_alpha_is_applied_once_to_the_group_buffer`
(raster).

## R9 `IsolationAndKnockoutFollowGroupFlags` — implemented

**Before.** Every group buffer started transparent; `/I` and `/K` were
not read.

**Now.** `/I` and `/K` are read only when `/S /Transparency`
(`cpdf_pageobjectholder.cpp:444-460`; pdf.js `canvas.js:520-531`).
`DrawOp::Group` carries `isolated` and `knockout`:

- every group starts from an empty buffer, and the group alpha and the
  blend mode in force at `Do` are applied once, when the buffer is
  composited (`cpdf_renderstatus.cpp:690-694,786-804`; pdf.js `endGroup`);
  the content itself runs at Normal whatever the group was invoked with
  (`cpdf_contentparser.cpp:129-133`; pdf.js `canvas.js:3646-3651`);
- non-isolated knockout: each child is rendered against the initial
  backdrop and merged with its *geometric* coverage (the child re-rendered
  at full constant alpha), matching pdfium's AGG group-knockout math
  (`cfx_agg_devicedriver.cpp:1507-1524,540-600`) and pdf.js
  `#compositeKnockoutSurface` (`canvas.js:1663-1753`).  The backdrop
  bitmap is wired into the group device for knockout only
  (`cfx_agg_devicedriver.cpp:1513`), which is also why the other engines
  paint an inner /Multiply mark against transparency rather than against
  the page.

Tiling pattern cells are transparent groups; with an empty backdrop
knockout is the identity of source-over, and the tile-expansion group
now carries the knockout flag (`cpdf_rendertiling.cpp:61`).

**Evidence.** `FormData.group` parsing, `Frame.isolated/knockout`,
`DrawOp::Group` fields, the `DrawOp::Group` raster arm and `coverage_op`.

**Regression tests.**
`transparency_group_flags_reach_the_display_list`,
`a_non_transparency_group_is_not_a_transparency_group`,
`isolated_group_starts_from_an_empty_backdrop`,
`a_group_composites_the_blend_in_force_at_do`,
`knockout_group_composites_children_against_the_initial_backdrop`.

**Page isolation.** The page raster now starts transparent and is
flattened onto white after the last operation (`flatten_over_white`,
ISO 32000-1 11.4.7; pdf.js draws onto a transparent canvas).  Bare paper
is therefore not a backdrop: a group's /Screen or /Multiply that reaches
unpainted paper is applied against transparency, which is what pdfium,
pdf.js and MuPDF all do, and what the Gartner cover page needs.  This
replaced the earlier “fresh white-filled page buffer”, which happened to
agree on every corpus page except the two blend-against-paper cases.

**Known approximation.** Knockout still reads the backdrop that
`copy_canvas_region` hands it, so a semi-transparent page backdrop is
composited twice inside the knockout element (the pdf.js issue-13520
limitation).  Not observable on opaque page content.

## R11 `MatteUnpremultipliesSoftMaskColour` — implemented

**Before.** `/Matte` was never read.

**Now.** `ImageData.matte` carries the `/Matte` array from the image's
`/SMask` dictionary (it is expressed in the parent image's colour space).
After the mask alpha is applied, `decode_image` computes
`(value - matte) * 255 / alpha + matte`, clamped, per RGB channel; the
matte is converted from Gray/RGB/CMYK/Indexed first, and alpha 0 becomes
white (pdfium `cpdf_dib.cpp:879-890` and
`cpdf_imagerenderer.cpp:292-312`; pdf.js `image.js:737-772`).  The
unmatted straight colour is then premultiplied for tiny-skia as before.

**Evidence.** `interp.rs` `image_data_depth` (parse),
`cpu.rs` `matte_rgb` and the matte step in `decode_image`.

**Regression tests.** `matte_unpremultiplies_the_soft_mask_colour`
(values and clamping), `smask_matte_reaches_the_image_data` (plumbing).

## Files changed

- `crates/torcular-render/src/lib.rs` — `ImageData.matte`,
  `DrawOp::Group { isolated, knockout }`, `DrawOp::StencilMask`.
- `crates/torcular-render/src/cpu.rs` — group buffer/backdrop/knockout
  raster path, `coverage_op`, matte unpremultiply, stencil-masked pattern
  raster path, `image_device_transform`, rectangle clip aliasing
  (`clip_device_rect`), tests.
- `crates/torcular-content/src/interp.rs` — `FormGroup` parsing,
  invocation-alpha group frames, alpha/blend reset inside groups, `/Matte`
  plumbing, `emit_stencil_pattern`, `unit_square_segments`, tests.
- `spec/raster.allium` — R1/R7/R9/R11/R13 markers and evidence.
- `docs/notes/auto-raster.md` — this file.

## Commits (branch `auto/raster`)

- `550c5b8` feat(render): transparency group alpha, isolation/knockout,
  /Matte (R7/R9/R11)
- `fbc62fd` docs(raster): record R7/R9/R11 closure and open decisions
- `feccfd2` feat(render): tint image masks with the selected fill pattern
  (R1)
- `fe43839` feat(render): alias rectangular clips to the integral device
  rect (R13)
