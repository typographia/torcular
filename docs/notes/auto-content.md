# Content rules — auto/content (2026-11-09)

Scope: `spec/content.allium` rules C3, C13, C14, C16, C17, C5 and the M17
marker in `spec/forms.allium`.  Only
`crates/torcular-content/src/interp.rs` (plus its unit tests) changed; the
render, parser and writer crates are untouched.

## C3 `TransparencyGroupCompositesAlphaOnce` — implemented (verified)

The merged R7 work already buffers a form with `/Group /S /Transparency`:
the invocation fill alpha becomes the group constant, the contents start at
`ca = 1`, `BM = Normal`, and the caller's blend/soft mask applies to the
finished group buffer.  The old `[partial]` note (alpha read from
`/Group /ca`) was stale.  No production change; a regression test now pins
that an explicit `gs` inside the group still applies per mark while the
group alpha is applied once.

- Evidence: `run_form_with_ctm` (`form.group`), `Frame.alpha`,
  `DrawOp::Group`.
- Tests: `group_alpha_is_applied_once_to_the_form_buffer`,
  `a_form_without_group_inherits_alpha_per_object`,
  `a_transparency_group_resets_alpha_but_honours_inner_gs`.

## C14 `ActualTextReplacesFirstTextObjectOfASpan` — implemented

**Before.** Every glyph of every text object in the span was replaced by
one synthetic glyph per replacement character, all at the span origin.

**Now.** `apply_actual_text` follows pdfium
`CPDF_TextPage::ProcessMarkedContent` (cpdf_textpage.cpp:1176-1228):

- the replacement characters are laid out across the rect (union of the
  tight boxes) of the *first* text object in the span, one cell per
  character;
- an RTL source object slices the rect from its right edge with a negative
  step; otherwise the cells run left to right.  Direction comes from the
  first object's text (or a preceding RTL object plus an RTL replacement),
  exactly as in pdfium, not from the replacement string alone;
- text objects after the first contribute no characters (pdfium's
  `PreMarkedContent` returns `kDone` when the mark set repeats);
- non-printable ASCII becomes space, U+FFFD and above are dropped, and a
  replacement with no printable character removes the span's characters
  entirely;
- character origins stay at the first object's start (pdfium keeps the text
  object position; its bidi pass may reorder), and the last synthetic glyph
  carries the span's total advance.

**Decision / approximation.** Spans are tracked by the lexical `BDC`/`EMC`
pair; pdfium compares mark stacks on each text object.  A text object
nested inside a *different* marked-content span within the ActualText span
is therefore also replaced here, where pdfium would process it literally.
The paint ops of later text objects are unchanged: ActualText is a
text-page construct in pdfium; only the extracted characters are replaced.

- Tests: `actual_text_replaces_the_span_at_one_origin`,
  `actual_text_spans_the_first_text_object_and_hides_later_ones`,
  `an_rtl_text_object_lays_actual_text_out_from_the_right_edge`,
  `actual_text_replaces_non_printables_by_space_and_drops_fffd`,
  `actual_text_with_only_non_printables_removes_the_span`.

## C16 `SoftMaskFormIsClippedToItsBBox` — implemented

`build_form_display_list` (the `/SMask /G` path only) now wraps the mask
form content in a clip to the form's `/BBox` transformed by the CTM in
force at `gs` (the mask CTM).  Marks outside the box therefore mask
nothing.  Evidence: pdfium `cpdf_allstates.cpp:113-114` records the gs CTM
as the SMask matrix; ISO 32000-1 11.6.5.3 for the BBox clip.

- Test: `a_soft_mask_form_is_clipped_to_its_bbox` (display list embeds the
  clip; pixels inside the box are red, outside stay white).

## C17 `PatternMatrixAnchorsAtContentStreamStart` — implemented

The interpreter records `stream_ctm`, the CTM when the current content
stream began (`run` saves/sets/restores it; `run_form_with_ctm` starts each
form at its invocation CTM).  Tiling-pattern cells and shading-pattern
shadings now compose `/Matrix` with `stream_ctm` instead of the live CTM;
the filled path and its clip stay in the live CTM.  A `cm` after the stream
start moves the path but not the tile grid/gradient.  Evidence: ISO
32000-1 8.7.3.1; pdfium `SetCTMAtBeginningOfContent` and
`pattern_to_form = /Matrix * parent_matrix` (cpdf_pattern.cpp:34-37).

- Tests: `pattern_matrix_is_anchored_at_the_content_stream_start` (tiling),
  `shading_pattern_matrix_is_anchored_at_the_content_stream_start`.
- `sh` (direct shading) is unchanged: it has no pattern matrix and paints
  in the current user space.

## C13 `UnknownOperatorsAndOperandShortfallsAreTolerated` — implemented

`check_operands` runs before every operator: a per-operator arity table
reports unknown operators, short operand lists (with the note that missing
operands read as 0) and surplus operands.  Interpretation always continues;
unknown operators are skipped and the parser keeps operand lists per
operator so surplus values cannot leak into the next command.  `d0`, `d1`,
`BX`, `EX`, `MP` and `DP` are listed as known no-ops so Type3 metrics and
compatibility/marked-point operators are not misreported.

- Tests: `unknown_operators_are_diagnosed_and_interpretation_continues`,
  `operand_shortfalls_are_diagnosed_and_interpretation_continues`,
  `surplus_operands_are_diagnosed_without_poisoning_the_next_operator`.
- Decision: handlers keep their existing tolerance (numeric operands default
  to 0; operators needing a complete set, such as `cm`/`Tm`, are dropped on
  a shortfall) rather than zero-filling every missing matrix entry.

## M17 `AnnotationAppearanceMapsBboxToRect` — implemented

`run_annotations` (the paint path; `forms.rs` is the field model) now:

- normalizes `/Rect` (min/max) before mapping;
- maps the transformed `/BBox` to `/Rect` with pdfium `CFX_Matrix::MatchRect`
  semantics: `scale = rect/aabb`, translation `rect.left - aabb.left*scale`,
  and scale 1 on a degenerate axis instead of dropping the annotation;
- applies `/F` bit 5 (NoRotate) as a rotation about the rect's top-left by
  the page rotation, matching `AnnotGetMatrix` (cpdf_annot.cpp:52-77).

- Tests: `annotation_rect_is_normalized_before_mapping_the_appearance`,
  `a_degenerate_appearance_bbox_maps_with_scale_one`,
  `no_rotate_counter_rotates_the_appearance_about_the_rect_top_left`.
- Note: only `/AP /N` appearances are painted (unchanged); a degenerate
  `/BBox` still draws with scale 1, but the form's own zero-area BBox clip
  may leave it invisible, which matches the reference behaviour.

## C5 `StrokePatternsPaintWithTheStrokePattern` — remains partial

Stroke patterns are parsed (`stroke_pattern`, `stroke_shading_pattern`) but
never painted.  Closing this needs either a pattern paint path on a stroked
`DrawOp::Path` or a stroked clip in `torcular-render`, which is outside this
change's ownership.  Clipping a pattern to the path's bbox would paint the
whole filled area instead of the stroke band, so the rule stays `[partial]`
rather than shipping a visibly wrong result.

## Files changed

- `crates/torcular-content/src/interp.rs` — `stream_ctm`, `apply_actual_text`
  rewrite, soft-mask BBox clip, pattern anchoring, operand diagnostics,
  annotation placement (rect normalization, MatchRect, NoRotate), tests.
- `spec/content.allium` — C3/C13/C14/C16/C17 markers, C5 rationale.
- `spec/forms.allium` — M17 marker.
- `docs/notes/auto-content.md` — this file.

## Commits (branch `auto/content`)

- `de02d2a` feat(content): close C3/C13/C14/C16/C17 and M17
- (this docs commit) docs(content): record C3/C13/C14/C16/C17/M17 closure

## 2026-11-09 shading fixes (T3 C2)

Two shading regressions surfaced by the full C2 pixel run:

1. **Unusable shading patterns.**  A `/PatternType 2` whose `/Shading`
   cannot be built (a mesh-type dictionary with no stream, a missing
   `/Function`) is now registered with `shading: None`.  Selecting it makes
   the fill paint nothing and keeps the stroke; previously the name was
   dropped and the fill fell back to the last solid colour, painting the four
   pdfium `bug_481_*` fixtures completely black.  pdfium keeps the found
   `CPDF_Pattern` in the colour state and draws nothing
   (`cpdf_streamcontentparser.cpp:1258-1273`,
   `cpdf_renderstatus.cpp:454-505`).
2. **`sh` ignores `/Background`.**  pdfium reads the background only when
   the shading is used through a `/PatternType 2`
   (`cpdf_rendershading.cpp:1021-1035`, `!IsShadingObject()`).  The `sh`
   handler used to fill the clip region with it, so
   `2_shading_type4_h.pdf` rendered a blue page while pdfium leaves it white.

Both changes are covered by regression tests
(`a_shading_pattern_without_a_usable_shading_paints_nothing`,
`the_sh_operator_does_not_paint_the_shading_background`) and Allium rules.
A malformed one-operand `Tf` (`0000000298 Tf`) follows pdfium's stack order:
the last operand is the size (not 0), and with no resource name the current
font is unchanged.  Layout glyphs are still recorded, but no outline or
placeholder box is painted, so `annots_action_handling.pdf` keeps its 44
text-page glyphs while the bug_481 fixtures stay blank
(`a_one_operand_tf_reads_the_last_number_and_paints_nothing`).

Remaining C2 pixel failures are reference rasterisation differences, not
logic: the text-heavy TCPDF examples and `ch_1` differ in glyph
antialiasing coverage, and `gradient_many_stops` is a 199-stop gradient where
pdfium samples pixel corners and tiny-skia samples pixel centres (a
half-pixel t shift that is visible at ~2 px per stop).
