# Translation / write-back gap register

Dispatch basis for the translation phase.  The renderer is closed (see
`docs/notes/render-gaps.md`); this file tracks the write-back path only.

## Baseline (2026-11-28, `deps/parity-audit`)

- `torcular translate --map` matches a flat string map against layout
  blocks/lines and writes **overlay** text.
- default and `--reflow` paint an opaque white rectangle behind each line or
  block (`OverlayText.cover`, `main.rs` translate loop).  Text over an image,
  tiling pattern or shading therefore loses that artwork under a white patch.
- `--bilingual` omits the cover but keeps the source text visible.
- `--in-place` replaces existing text operators; it keeps the page object but
  cannot change the font/encoding of a line whose target needs another face.
- `--surgical` strips per selection rectangle since T-REGION-1 (only the
  translated lines lose their show operators); without a selection it still
  strips the whole page.
- the clone/strip machinery exists and is used by `translate-dual`
  (`torcular_write::translate::clone_page_without_text`, `scan_text_spans`,
  `strip_text`), but the map-based `translate` command does not use it.
- `torcular layout regions` (text lines + image/vector/tiling/shading regions
  with `background` flags) is consumed by translate since T-REGION-1: the same
  `torcular_content::page_regions` call feeds `layout regions` and the
  translate report (`regions.pages`).
- QA is `--report` (scale/overflow/collision) and `--verify` (extraction);
  there is no mask-out pixel diff or region IoU.

## Open tasks

### T-WB-1 — non-destructive mono write-back (P0 — CLOSED)

**Why.**  A white cover is destructive: it hides the image/pattern/shading
under the line.  The conservation rule is "everything outside the translated
text is byte-identical in the render", not "cover the source".

**Scope.**
- Add a page-level `strip_text_in_place(document, page_id)` to
  `torcular-write` that splices the page's content streams (and text-bearing
  Form XObjects) exactly like `clone_page_without_text`, but rewrites the
  **existing page object** so `/Annots`, structure links and page identity
  survive.
- Add `torcular translate --surgical` (working name): strip text, append the
  translated overlay to the same page, no white cover.  Keep the current
  default/overlay and `--in-place` paths unchanged for compatibility.
- Handles text in Form XObjects (rewritten as new shared-safe objects), inline
  images protected, and streams that cannot be decoded counted in the report.
- No map-format change in this task.

**Acceptance.**
- One text-over-pattern page and one text-over-image page: rendering the
  output vs the source has zero diff outside the union of translated line
  boxes (72 dpi), and the output text is extractable (`--verify`).
- Page object ids, `/Annots` and page count are preserved in mono output.
- `cargo test -p torcular-write` and CLI tests pass; existing translate output
  byte-identical when `--surgical` is absent.
- Report: stats (removed text objects/bytes, cloned forms, unscanned streams)
  and the two pixel-diff numbers.

**Status — CLOSED (2026-11-28).**  Branch `wb-surgical` (`307191f` + `b87f0d3`),
fast-forwarded into `deps/parity-audit`.  Independent verification repeated the
102 write tests, the 2 CLI tests and the default/surgical fixture runs.
Closure evidence:

- `torcular_write::translate::strip_text_in_place` rewrites the existing page
  object: `/Contents` is replaced by the same q/Q-wrapped, text-free streams the
  clone path builds, `/Resources` is rewritten only when a text-bearing Form
  XObject had to be replaced (forms become new objects, so other pages sharing
  them keep their text).  Page id, page-tree position, `/Annots`,
  `/StructParents` and `/Count` are untouched.
- `torcular translate --surgical` strips only the pages that have translations,
  appends the overlay to the same page objects and never paints a cover.
  Stats go to stderr and to `--report`/`--dry-run` under `surgical.pages`
  (`removed_text_objects`, `removed_bytes`, `kept_inline_text_objects`,
  `kept_clip_text_objects`, `cloned_forms`, `shared_streams`,
  `unscanned_streams`).
- Strip now removes only text-showing operators (`Tj TJ ' "`) and keeps the rest
  of the text state (font, matrices, `Tr`).  Text objects that select a clipping
  render mode (Tr 4-7) are kept whole: their glyph outlines *are* the clip that
  artwork is painted through (3bigpreview's gradient `Clips`), and removing them
  repainted the whole clip rectangle.  The clone path keeps its old behaviour.
- Pixel gate (torcular render at 72 dpi, source vs `--surgical` output, diff
  outside the union of block boxes / source ink boxes / drawn target boxes):
  - `3bigpreview.pdf` p1 (text over shading/pattern): 0 / 484704 px outside, 37
    blocks, 24 text objects / 4013 bytes removed, 3 clip-text objects kept.
  - `3_interpolate_image.pdf` p1 (text over an image): 0 / 353646 px outside.
  - `test-corpus/10228056.pdf` p1 (21 pages, 4 link annots): 0 / 484704 px
    outside; page ids, page count and per-page `/Annots` counts identical.
  `--verify` passes on all three; non-surgical `--reflow` and
  `--reflow --bilingual` output is byte-identical to the pre-change binary and
  the non-surgical `--report` JSON is identical.

**Known limits.** (a) Surgical strips every text object on a translated page,
so a page whose map does not cover all of its text loses the untranslated
lines; region-scoped stripping belongs to T-REGION-1 (closed below).
(b) The compact-run default-path bug is fixed by T-WB-2 below.

### T-WB-2 — default (non-reflow) source extraction (P0 — CLOSED)

The default mono path concatenated `run.text`, which is empty for compact
runs (after `0d2084d`), so it found no translations.  It now uses the existing
`line_text` helper (lazy glyph-range resolution).  Verified on
`3_interpolate_image.pdf`: default `translate` writes 2 translated lines and
`--verify` passes; `--reflow` output is unchanged.

### T-REGION-1 — consume layout regions (P1 — CLOSED)

**Why.**  Translation needs to know what is text and what must survive.

**Scope.**
- `translate` uses the layout-regions computation internally (no flag): text
  lines and graphic regions come from one `page_regions` call shared with
  `torcular layout regions`.
- A line with `overlaps[].background == false` and high `ratio` (text on an
  image/pattern) is reported separately; surgical strip must not remove the
  graphic, and reflow must not move the line out of its region.
- No pixel work; geometry only.

**Acceptance.**  On `3bigpreview` and a caption-on-image fixture, the report
marks the over-graphic lines, the preserved regions are unchanged, and no
translated line box leaves its text region.

**Status — CLOSED (2026-11-28).**  Commit `003cd26`, fast-forwarded into
`deps/parity-audit`.  Independent verification: `torcular-write` 110 passed,
content 393, CLI 3; the half-map fixture reproduced 18 translated lines, 19
text objects / 2604 bytes removed, `--verify` green.

- `torcular_content::page_regions(layout, display_list, page)` is the single
  region computation; `layout regions` serialises it and `translate` reuses
  it.  `layout regions` output is byte-identical to `cdc7ee2` on
  `3bigpreview.pdf` p1 and `3_interpolate_image.pdf` p1.
- `translate` runs one `for_page` pass per page (`finish_page`), so the same
  layout feeds the text units and the display list.  Each placement now
  carries `bbox` and `region: { kind, over_graphic, overlaps }`, and the
  report adds `regions.pages[]` (the exact `layout regions` boxes, plus
  `text_lines` / `over_graphic_lines`) and `surgical.selection` (the
  rectangles the strip used).
- `torcular_write::translate::strip_text_spans_in_place(document, page_id,
  &[Rect], &FontSearch)` deletes only show operators (`Tj TJ ' "`) whose
  page-space box is covered at least 50% by a selection rectangle; text
  objects holding selected and unselected rows are split at the operator, so
  the unselected rows keep their glyphs and the text state stays.  Geometry
  is resolved by `torcular-write/src/select.rs` (CTM/text-matrix walk over
  the decoded streams, page fonts, Form XObjects at `Do`).
  `strip_text_in_place` and `PdfWriter::append_text_overlay_surgical` keep
  their whole-page behaviour; `append_text_overlay_surgical_selected` takes
  the per-page rectangles.
- `line_selection_box` (CLI) grows a degenerate line box (single glyph with
  no ink box, Type 3 run) to its baseline/em box; exact line boxes are used
  as-is.

**Evidence (debug build, 72 dpi).**

- `3bigpreview.pdf` p1: 424 text lines, 45 regions, 89 over-graphic lines.
  Half map (18 of 37 blocks translated, 215 selection rectangles):
  19 text objects / 2604 bytes removed, 322 show operators selected, 176
  kept, 19 left (clip render modes).  Of the 476 source text items, the 168
  whose origin is outside every selection rectangle are all still in the
  output (0 lost); the page extracts 150 lines = 18 translations + 132
  untouched.  `--verify` passes.  Lost ink outside the selection union:
  99 px of 81k changed at 0 pad, 20 px at 1 pt pad, 2 px at 2 pt pad (all
  anti-aliased edges of the two demo glyphs the sheet paints over other
  text).  The acceptance mask is therefore the selection union dilated by
  1 pt; the tight-mask 99 px is AA fringe, not removed content.
- `3bigpreview.pdf` p1 full map (37/37 blocks): rendering the output and the
  `cdc7ee2` whole-page `--surgical --reflow` output differs by 0 px (the file
  is 24 bytes larger: four zero-advance show operators are kept, no ink).
  Default (non-surgical) `--reflow` is byte-identical for the full and half
  maps.
- `3_interpolate_image.pdf` p1, reflow map with only `CalRGBTransparent`:
  one text object / 25 bytes removed, the untranslated `Interpolate
  Transparent` line is still extracted, translation verifies.
- `test-corpus/10228056.pdf` p1 full map: 21 pages, the 4 p1 link annotations
  and the 1 p20 link annotation survive.
- 12 of the 18 `3bigpreview` placements are flagged `over_graphic: true`
  (e.g. `Text` at `[397.95, 77.56]` on the image region `[396.88, 77.01,
  463.88, 132.77]`, ratio 1.0); `regions.pages[0].regions` has 45 entries,
  equal to `torcular layout regions`.

**Known limits.** (a) Translation units stay block/line (the map is keyed by
line/block text); text lines are the strip unit and the reporting join, not a
replacement map contract.  (b) An unresolved font, a vertical writing mode or
a clip text object (`Tr` 4-7) keeps its show operators and is counted
(`unresolved_show_ops`); a form reached from several matrices gets the union
of its selections (`shared_forms`).  (c) A show operator whose box overlaps a
translated line by less than 50% stays, so a large display glyph that merely
crosses a translated line is preserved.

### T-QA-1 — mask-aware QA (P1 — CLOSED)

**Scope.**  Extend `--report`/`--verify` with:
- mask-out pixel diff (source vs output outside translated line boxes, 72 dpi);
- paragraph/region IoU;
- overflow/collision remain.
**Acceptance.**  T-WB-1 fixtures report diff = 0 and IoU >= 0.95; a
deliberately overlapped translation reports a non-zero collision.

**Status — CLOSED (2026-11-28).**  Commits `f238cf9` + `a1ab4e8`,
fast-forwarded into `deps/parity-audit`.  Independent rerun: CLI 12 passed;
`3bigpreview` half map reported 34 / 484704 px outside (7.0e-5), mean IoU
0.3366, mean coverage 0.8096, 7 warnings, `--qa-strict` exit 0.

- `translate --qa` re-parses the written output and renders the source and
  output page with the same `torcular_render` path as `torcular render`
  (interpreter setup, annotation pass, XFA fallback), at 72 dpi by default
  (`--qa-dpi`).  Nothing is rendered on `--dry-run`; the report carries
  `qa.skipped = []` and `qa.reason = "dry-run: no output file to render"`.
- Mask = surgical selection rectangles ∪ source unit boxes ∪ drawn target
  boxes, each dilated by 1 pt (T-REGION-1's acceptance mask).  Per page the
  report has `mask_pixels`, `outside_total` (page pixels, the T-WB-1
  denominator), `outside_diff_pixels`, `outside_ratio`,
  `inside_changed_pixels`, and per placement `box_iou`, `coverage`,
  `region_iou`, plus max/mean/min IoU and min/mean coverage.
- `--qa-strict` exits 1 when `outside_ratio > --qa-tolerance` (default
  1e-4) or a line-level placement's box IoU/coverage is below 0.9; without
  `--qa-strict` the report is informational and the exit code is unchanged.
  `--qa-strict --dry-run` exits 2 (nothing to verify).  The `qa` section is
  only emitted when `--qa`/`--qa-strict`/tuning flags are present, so existing
  reports keep their exact fields.

**Evidence (debug build, 72 dpi, page 1).**

- `3bigpreview.pdf` half map (18 of 37 blocks, identity targets sanitised to
  the overlay font's coverage): 34 / 484704 px outside (ratio 7.0e-5, the
  T-REGION-1 reference is 20 px at 1 pt), mean IoU 0.337, mean coverage 0.810,
  `--qa-strict` passes.
- `3bigpreview.pdf` full map (37/37): 0 / 484704 px outside, mean IoU 0.266,
  mean coverage 0.794, 13 reflow coverage warnings, `--qa-strict` passes.
- `3_interpolate_image.pdf` p1 single-line map (default path): 0 / 353646 px
  outside, box IoU 0.769, coverage 1.000, `--qa-strict` passes.
- Deliberate bad placement: map `{"A": "Translated"}` on `3bigpreview`
  p1 produces 13 line placements whose draw box is far from the source ink
  box (IoU 0.0, coverage 0.0–0.25); `--qa-strict` prints the failures and
  exits 1, while plain `--qa` reports and exits 0.
- Unit tests cover 1 pt dilation, pixel spans, IoU (identical/partial/disjoint),
  outside counting, the strict exit mapping, and the reflow coverage gate.
  `cargo test -p torcular-cli`: 12 passed.

**Known limits.**  (a) Reflow placements are reported but not gated on IoU:
their source box is the sparse block union, so a small drawn box has low IoU
even when it is inside the block.  `coverage` (share of the drawn box inside
the selection/source boxes) is reported and warned below 0.9; on
`3bigpreview` it exposes pre-existing reflow overflow for vertical/curved
  blocks (draw boxes reaching negative y), which is a T-TYPE-1 geometry issue,
  not a QA false positive.  That overflow is fixed by T-TYPE-1a (`4834b0e`):
  all 37 full-map placements now report coverage 1.000.  (b) Rotated pages are listed under `qa.skipped` and
fail `--qa-strict` rather than being measured in the wrong coordinates.
(c) The mask includes source block boxes, so on `3bigpreview` it covers ~84%
of the page; the outside ratio is measured on the remaining page area, as in
T-WB-1.

### T-TYPE-1a — reflow placement geometry (P1 — CLOSED)

**Why.**  T-QA-1 exposed a real write-back defect: on `3bigpreview` full map
13 reflow placements have drawn boxes outside their selection/source boxes
(coverage < 0.9).  The reflow engine anchored every wrapped line at the
first line's baseline and stepped down by `size * 1.2`, which is wrong for
sparse, vertical and curved blocks and can run off the page.  This was not a
QA false positive.

**Scope.**
- Place wrapped lines from each source line's own baseline/origin instead of
  a single `start_y` ladder.
- Clamp each drawn box to the page and to its block/region; never emit a
  negative-y box.
- Keep the current translation count and text; no map change, no shaping.

**Acceptance.**  `3bigpreview` full map: zero placements with coverage < 0.9,
no negative-y box; `--qa --qa-strict` passes; outside ratio <= 1e-4.  Half
map and `3_interpolate_image` single-line fixture do not regress.  Tests for
horizontal, vertical and negative-baseline blocks; a block whose lines span a
large vertical range.

**Status — CLOSED (2026-11-28).**  Commit `4834b0e` + docs `da8a1e5`,
fast-forwarded into `deps/parity-audit`.  Independent rerun: CLI 18 passed;
full map 0 / 484704 px outside, mean coverage 1.0000, mean IoU 0.5825,
206 translated lines, `--qa-strict` exit 0; no coverage<0.9 and no
negative-y box.

- Each wrapped line is anchored on its own source line: `origin.x` + the
  line baseline for horizontal text, and the line box centre for rotated
  glyphs, whose `Line::baseline` is the projection of the origin on the
  writing axis (an x for vertical text) and must not be used as a y.  Lines
  past the last source line continue below it at the same `size * 1.2`
  pitch.  Every em box is clamped into the block box (plus any degenerate
  source line box it does not already contain) and the page, so a placement
  cannot land at negative y or outside its permitted area.
- A block that still cannot fit at the 5 pt floor is reported under the new
  `reflow_skipped` report array and its source lines are left in place; the
  block is not stripped with nothing to draw in its place.
- `wrap_text` breaks a word wider than the column per character before the
  size is shrunk, so a long Latin run in a narrow swatch column fits instead
  of overflowing (`ClipsClipsClips` went from a 246 pt box in an 81 pt block
  to 9 wrapped lines inside it).
- The report keeps both boxes per placement: `legacy_draw_bbox` is what the
  old first-baseline ladder would have painted, `draw_bbox` is the new one.

**Evidence (debug build, 72 dpi, page 1, `--surgical --reflow --qa
--qa-strict`).**

- `3bigpreview` full map: coverage < 0.9 went 13 -> 0, negative-y boxes 9 ->
  0, mean coverage 0.7942 -> 1.0000, mean IoU 0.2659 -> 0.5825, 0 / 484704
  px outside, 13 -> 0 warnings, `--qa-strict` exit 0, translated lines 196
  -> 206 (17 shrunken, 0 collisions).  No block was skipped on this map.
- `3bigpreview` half map: 34 / 484704 px outside (7.0e-5, unchanged), mean
  coverage 0.8096 -> 1.0000, warnings 7 -> 0, `--qa-strict` exit 0,
  translated lines 115 -> 119.
- `3_interpolate_image.pdf` p1 single-line map (default path, no `--font`):
  0 / 353646 px outside, box IoU 0.7693, coverage 1.0000, `--qa-strict`
  exit 0 — byte-for-byte the previous numbers.
- `cargo test -p torcular-cli`: 18 passed (12 existing + 6 reflow geometry:
  horizontal multi-line, rotated anchor, curved block, page-bottom clamp,
  extra lines past the last source line, too-narrow block skipped).

**Before -> after coverage (full map).**

```
source                              before  after
Text Under Stroked TextSS ...        0.820   1.000
ClipsClipsClips RGB Color ...        0.286   1.000
Text Image R G B C M Y K             0.724   1.000
Text Mask Gray Scale ...             0.614   1.000
Outlined Text A A                    0.533   1.000
Level 2 Pattern Compound ...         0.652   1.000
Reversed Type 1 RGB Image            0.695   1.000
s p i r a l . F o u r s c o r ...    0.000   1.000
Text OverPattern RadialGradient ...  0.563   1.000
Blend thru Clip Blend ...            0.256   1.000
A A A A A A ... (table)              0.242   1.000
Tekton MM 503 BD 850 EX              0.000   1.000
F o u r s c o r e ... (curve)        0.000   1.000
```

### T-TYPE-1b — line-breaking and box-growth quality (P2 — CLOSED)

**Why.**  T-TYPE-1a fixed placement, but `wrap_text` still breaks CJK at any
character (including before closing punctuation), never grows a box before
shrinking, and tries to lay RTL/vertical text out horizontally.

**Scope (no new dependencies).**
- CJK 禁则: a line may not start with `，。、；：！？）》】」』` etc., nor end
  with an opening bracket; numbers/units stay together; optional 0.5 em
  punctuation compression.
- Box growth: before shrinking below the source size, try expanding the em
  box right/down/left within the page and its block/region, avoiding
  preserved regions; report growth and cap it (e.g. 1.2x).
- RTL/vertical lines are marked `unsupported_layout` and left untouched
  (source text kept) instead of being drawn horizontally.
- Kerning/shaping: report whether the font exposes pair adjustments without
  adding a dependency; the rustybuzz shaping and TJ output is T-TYPE-1b2, not
  this task.

**Acceptance.**  A CJK paragraph fixture has no forbidden line starts/ends;
shrink count on `3bigpreview` full map does not increase; box growth is
reported; QA strict still passes; tests for 禁则, growth, RTL/vertical.

**Status — CLOSED (2026-11-28).**  Branch `wb-type` (`b368cda`), merged as
`4d00883` into `deps/parity-audit`.  Independent rerun: CLI 34 passed; full
map outside 0, mean coverage 1.0000, 54 translated lines, 8 shrunken, 23
unsupported, `--qa-strict` exit 0; the v2 duplicate-source map still resolves
`s1`/`s2` and reports `s3` unmatched.

- `wrap_text` treats CJK punctuation as single tokens: a closing mark never
  starts a line (the preceding CJK glyph is pushed down with it, or the mark
  hangs when no glyph can move) and a trailing opening bracket is moved to the
  next line.  Number + unit tokens (`100%`, `20℃`, `20mm`) are merged and
  never split.  Punctuation compression is not implemented.
- `plan_reflow` grows the em box right, then down, then left before any size
  shrink, capped at 1.2x per axis and bounded by the page and preserved boxes
  (other blocks' lines, this block's unsupported lines, non-background
  graphics).  The report gains `growth` (dx/dy/directions/bbox),
  `allowed_bbox`, and the wrapped line strings.
- RTL (`TextRun.dir == Rtl`), vertical (`TextRun.vertical` or a geometric
  run of >=3 single-glyph CJK lines sharing an x) and non-zero orientation
  lines are left untouched and listed under `unsupported_layout` with
  `reason`/`source`/`unsupported_lines`/`kept_lines`.  A mixed block
  translates its horizontal lines and never strips the unsupported ones.  An
  unsupported-only page writes the source unchanged instead of failing as "no
  translations".
- The QA mask is now separate from the strip selection: the strip stays
  translated-lines-only, while the diff mask covers every source text line so
  a substitute-font raster difference on preserved text is not reported as
  translation spill.  Without this, `3bigpreview` outside counts wobbled
  between 0 and ~3000 px on identical output (the QA eager render of untouched
  CJK is not byte-stable against the source render); the coverage gate still
  compares each draw box with the source-text area.
- Evidence (72 dpi, debug): `3bigpreview` full map with `--surgical --reflow
  --qa --qa-strict` gives outside 0 / 484704 px, mean/min coverage 1.0000,
  0 warnings, 54 translated lines, 8 shrunken (was 17), 0
  grown, 23 unsupported records (13 rotated, 10 vertical).  A CJK paragraph
  fixture (17 wrapped lines) has 0 forbidden line starts/ends and keeps
  `100%`/`20mm` intact; a growth fixture fits at the source size with
  dx +34.5 / dy +2.8 pt; an RTL fixture is reported `rtl` and its Arabic
  source survives in the output.  `cargo test -p torcular-cli`: 26 passed.
- Cumulative note: v1 map *shape* is still accepted unchanged, but
  T-TYPE-1b intentionally changes layout output (禁则/扩框/unsupported) from
  the T-MAP-1 base.  "Byte-identical" in T-MAP-1 is per-task against its own
  base, not cumulative.
- Vertical CJK detection covers both single-glyph columns and multi-glyph
  lines whose glyph origins stack on one x column (three or more CJK glyphs
  total; `vertical_cjk_detection_handles_multi_glyph_stacked_lines`).
  Punctuation compression is opt-in via `--punctuation-compression`;
  kerning/shaping output is T-TYPE-1b2 (closed for one-to-one runs).

### T-MAP-1 — translation map v2 (P2 — CLOSED)

**Why.**  The flat `{"source":"target"}` map cannot express duplicate source
strings at different positions, per-segment geometry, styles or continuation.

**Scope.**
- Accept a v2 object: `{"schema":"torcular.translate-map.v2","pages":[{"page":1,
  "segments":[{"id":"s1","bbox":[l,b,r,t],"source":"...","target":"...",
  "style":{"size":12,"font":"..."},"continuation":"id"}]}]}`.
- Keep the v1 flat object accepted unchanged (detect by shape).
- v2 segments match by page + bbox overlap/containment + source; duplicate
  source texts at different positions are independent; unmatched segments
  are reported.
- Optional style.size overrides the source size for that segment; absent
  keeps the source style.  continuation is echoed in the report only.
- Preserve v1 output byte-for-byte; no QA/layout changes.

**Acceptance.**  v1 fixture output is byte-identical; a v2 map with two
segments sharing the same source text at different bboxes translates both
independently; a bbox-selected subset leaves other lines untouched; report
carries segment ids; tests for both shapes and bbox matching.

**Status — CLOSED (2026-11-28).**  Commits `311b70d` + `0707ebe`,
fast-forwarded into `deps/parity-audit`.  Independent rerun: CLI 26 passed;
v1 PDF and report byte-identical to the pre-change binary; v2 duplicate
source test produced `s1 -> IMAGE-A`, `s2 -> IMAGE-B`, `s3` unmatched.

- `TranslateMap` accepts both shapes: a JSON object with a `pages` array is
  v2, anything else is parsed as the v1 flat map and goes through the old
  lookup unchanged (v1 PDFs and reports are byte-identical).
- v2 matching requires page + bbox + source: the intersection must cover at
  least 50% of the smaller box (`MAP_BBOX_MIN_RATIO`), and source comparison
  normalises whitespace.  Each layout unit consumes at most one segment, so
  duplicate source strings at different bboxes are independent.  Default
  (line) and `--reflow` (block) paths both accept v2; a line-bbox segment
  inside a multi-line block is matched by the reflow line fallback, which
  joins that block's matched line targets.
- `style.size` overrides the source size for the segment (default only
  overrides `font_size`/scale; reflow uses it as the wrapping size).
  `style.font` is echoed in the placement/report; switching the output face
  is out of scope.  `continuation` is echoed only.
- placements gain `id` (plus `continuation` / `font` when present); the v2
  report gains `unmatched` entries with `page`, `id`, `source`, `target`,
  `bbox` and a reason (
o matching line or block` / `empty target`).
  v1 reports get no new keys.
- Evidence on `3bigpreview.pdf` p1 (debug build): a 2-segment map with the
  same source `RGB Image` at `[162.46,209.66,225.53,223.21]` and
  `[90.5,745.4,135.55,755.08]` places `IMAGE-A` / `IMAGE-B`; `--surgical`
  removes exactly those two show operators and leaves the other 276 extracted
  lines identical.  A single-block segment (`Masked Overlap RGB Image`,
  block bbox) with `--reflow --surgical` replaces only that block's two
  lines with `BLOCK19`.  v1 fixtures (`3bigpreview` full default, half
  `--reflow` and `--reflow --surgical`, `3_interpolate_image` default) are
  byte-identical to the pre-change binary, reports included.
- Limitation: default mode is line-level.  A block-sized segment whose
  source is the joined block text only matches in `--reflow`; conversely
  reflow still translates (and strips) a whole block even when the segment
  selected one of its lines.

### T-DECISIONS-1 — per-paragraph decision log (P2 — CLOSED)

`torcular translate-dual --decisions FILE` writes `translate_decisions.jsonl`:
one line per paragraph in final reading order with `page`, `block`, `order`,
`id`, `role` (cell-aware) / `class`, `bbox` (points, 3 decimals), `action`
(`translate` / `translate_continued` / `skip_policy` / `skip_empty` /
`skip_provider` / `pending`), `status`, `src_hash` / `dst_hash` (FNV-1a 64)
and `layout` / `reordered`.  The policy predicate is one function
(`Paragraph::is_translatable`) shared by the provider path, the pair-import
path and the log, so the three can never disagree.

- The log enters the report as `decisions` and the CLI strips it from the QA
  JSON (it is a separate artifact); without `--decisions` nothing is emitted.
- Determinism: `a11y_160f.pdf`, `--mock zh`, two runs → identical log bytes;
  the log is JSONL with sorted keys, so a diff is per-paragraph.
- XyCut now shares Native typography (
ative_prose` matches both), so a
  single-column page is byte-identical across `--layout native|xycut`
  (`tricky.pdf`, both mocks) while a reordered page differs; the log records
  `reordered=true` on the reordered pages only (`a11y_160f.pdf`).
- Role protection is the same predicate: formula/code/table/header/footer stay
  skip_policy (
role_table_skips_furniture_formulas_code_and_tables); XY-Cut
  column order is pinned by xy_cut_orders_two_columns_after_a_full_width_band
  (header band, then left column, then right column; second call is a no-op).
- Evidence: write 277 lib tests + 3 decisions tests green; CLI 73 tests green.

### T-XPAGE-1 — cross-page continuation merge (P2 — CLOSED)

A sentence that runs from the bottom of one page to the top of the next is
translated once: cross_page_pairs detects the pair (eligible class, not a
cell, no placeholder, ends_open + starts_continuation, not code),
merge_cross_page_units sends the joined text to the provider, and
split_translation splits the translation back at the page break by source
length ratio, snapped to the nearest sentence end or word boundary within
40 % of the offset.  Both paragraphs are marked merged and the decision log
records ction=translate_merged.  count_cross_page_units is now the same
detection (one implementation), and one fixture exercised the old path with
no continuation at all.

- Acceptance: cross_page_merge_translates_once_and_splits_back (one
  provider call with the joined sentence, both halves non-empty and rejoining
  to the translation, second pass merges nothing);
  _sentence_split_across_pages_is_translated_once (two-page PDF,
  cross_page_units=1, two 	ranslate_merged decisions with distinct
  target hashes).
- Evidence: layout 125 (feature build), write 283 lib, CLI 73 green.

## Accepted / out of scope

- OCR of scanned pages (external provider), formulas (TeX sibling engine),
  barcode/table XFA, annotations/write-back of forms, encrypted output.
- XFA pages are translated by overlay: the XFA template/datasets are not
  rewritten, so an XFA-capable reader still shows the original field text
  under the translation.  Rewriting datasets is a separate product task.
- Rotated pages (`/Rotate != 0`) are skipped by `--qa` (coordinate systems
  differ); they are not gated yet.
- `translate-dual` already exists for bilingual page assembly; its QA is
  separate from this register.
- T-TYPE-1b2 (P3, CLOSED 2026-11-29): rustybuzz shaping now reaches the
  writer: a plain one-to-one line is painted as a TJ array whose adjustments
  put every glyph on its shaped advance.  Ligatures and complex scripts still
  paint unshaped (measurement-only until shaped GIDs); 0.5 em closing-punctuation
  compression is available opt-in through `torcular translate
  --punctuation-compression` (`OverlayText.punctuation_compression` emits the
  TJ adjustment after each compressed punctuation glyph; measurement subtracts
  the same 0.5 em).

## Closure rule

No P0/P1 item may remain open before the translation phase is called done.
P2 items become the next dispatch wave after the write-back backbone is
verified.  Every closure records its command, pixel-diff/IoU numbers and
commit hash in this file.

## M4 remaining-gap wave (2026-12-26)

- `LayoutAnalysis` JSON (`torcular-layout/src/doc_ir/analysis.rs`) is applied
  by `translate_dual_staged_with_analysis`/`translate_dual_with_layout` before
  grid/unit association; it carries region/line/table/cell labels, synthesis
  of OCR lines and table grids into the IR.  CLI accepts `--analysis FILE`.
- Association `out_region` uses the actual placed output-line boxes
  (`typeset.rs::output_lines_bbox` → `dual.rs`), clamped to the page and
  falling back to the source region.
- Reflow/default translation excludes over-graphic non-background lines and
  emits anchored `mode:"over_graphic"` placements without painting white
  covers; `--qa-ink` adds an opt-in bounded text-only ink coverage diagnostic.
- Native `torcular layout detect` now exports the portable translation
  contract directly: `--analysis-out FILE` converts its top-left detector
  regions into bottom-left page-point `LayoutAnalysis` (`AnalyzedRegion`
  with y flip, page clamp, reading order and confidence; DocLayoutV4 labels
  `display_formula`/`inline_formula`/`vertical_text`/`reference_content`/
  `vision_footnote` are mapped by `class_for_label`), so the same model
  output can feed `translate-dual --analysis` without a hand-written adapter
  (`--analysis` also accepts raw single-/multi-page `layout detect` JSON
  directly);
  the stale `layout-head` feature import of the removed `open_document`
  helper is fixed and the feature now `cargo check`s.  Smoke-tested end to end:
  `layout detect --analysis-out` with `doclayoutv3.onnx` on `tricky.pdf`
  produced the converted `paragraph_title` region, and `translate-dual
  --analysis` consumed it (`2 pages, 2 paragraphs translated, 0 overflowed`).
- Shape-ligature writer now accepts strictly decreasing RTL clusters with
  zero placements: joined Arabic runs publish shaped glyph ids, cluster
  ToUnicode and painted advances instead of falling back to unshaped `Tj`
  (`shaped` overlay option; write 324 lib tests).
- Formula subprocess helper landed: `tools/tex-formula-render.py` compiles a LaTeX math body with an external pdflatex standalone document (`-no-shell-escape`, timeout/size caps) and can render-check ink; hooking it into `PhRender::Formula`/CDM gating remains open.
- Still open: TeX engine for `PhRender::Formula` + CDM gating and ORT-Web
  wasm / native release sidecar channel; OCR inference remains external
  (engine consumes the JSON contract).  Coverage gate v2 is now in
  `tools/doclaynet-coverage.py` (per-class cell recall when cells carry
  class/category, structured `--json-out`, `--min-recall`/`--min-precision`/
  `--max-failures` with non-zero exit on failure).
- Verification: layout 128 feature lib, write 299 lib (1 ignored), CLI 77
  tests plus smoke `translate-dual --analysis`/`--stage pages --analysis` and
  `--qa-ink`; temporary artifacts removed.
