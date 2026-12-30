# P3 product backlog

Render P0/P1/P2 and translation write-back P0/P1/P2 are closed.  This file
holds the remaining product-level capabilities; they are not renderer or
write-back backbone blockers, but they decide what "translation product" can
claim.

## P3-ANN-1 — annotation text write-back (P1 of this wave — CLOSED)

**Why.**  `translate` runs the page content interpreter but not
`run_annotations`, so annotation text is never in the layout and never
translated.  `torcular-write` can *create* a FreeText annotation
(`annotation.rs:create_free_text_annotation`), but there is no edit-existing
path.

**Scope (this slice).**
- After the page translation, walk `/Annots`:
  - `/FreeText`: match `/Contents` through the map (v1 key or v2 page+bbox
    where bbox is `/Rect` + source), replace `/Contents` (and `/RC` when it
    mirrors the text), regenerate `/AP /N` from the existing style (DA,
    colour, alignment, border) using the writer's FreeText appearance code.
  - `/Text` and markup (Highlight/Underline/Squiggly/StrikeOut): update
    `/Contents` only; they have no page-visible text to regenerate.
  - Widgets (/Subtype /Widget) are reported as skipped; field values are
    P3-ANN-2.
- New annotations stay out of scope; do not alter appearance streams for
  annotation types whose text is not edited.
- Report: translated/skipped/unmatched annotation counts and ids; no change
  to page-content placement or QA.

**Acceptance.**
- `annotation_freetext.pdf`: `/Contents` translated and the regenerated AP
  renders the translated string (72 dpi annotation-only diff), with all
  non-annotation pixels identical.
- `annotation_text.pdf` and a Highlight-with-content fixture: `/Contents`
  updated, page raster unchanged.
- v1 map and v2 segment (`page` + `/Rect` bbox) both work; unmatched
  annotation is reported.
- Tests: FreeText AP regeneration, /Text and markup dictionary update, widget
  skipped, v1/v2 matching.

**Status — CLOSED (2026-11-28).**  Commit `e9189e5`, fast-forwarded into
`deps/parity-audit`.  Independent verification: `torcular-write` 115 passed,
CLI 36 passed; a v2 map on `annotation_freetext.pdf` changed `/Contents` to
`Bonjour annotation`, created `/AP /N`, and the annotation `/Rect` outside
diff was **0 px** (892 px changed inside); `/Text` and Highlight fixtures
update `/Contents` with 0 px page diff; no-annotation documents still match
the pre-change binary byte-for-byte.

- `torcular-write` gains `page_annotations` and
  `update_annotation_texts`, plus overlay/surgical/in-place variants that
  apply annotation edits in the same serialization.
- FreeText AP is rebuilt from the existing `/DA`, `/C`, `/Q`, `/BS` and
  `/Rect` with the standard Helvetica face; `/RC` is mirrored only when it
  matched the original `/Contents`.
- v1 flat maps match by whitespace-normalized source; v2 matches by page +
  `/Rect` bbox (0.5 overlap) + source and consumes the segment.  Widgets are
  counted in `annotations.skipped_widget`; unmatched annotations are listed.

**Limits.**  FreeText AP uses Helvetica only, so CJK `/Contents` is written
as UTF-16BE but its AP still needs an embedded font (P3-FONT follow-up).
Widgets are P3-ANN-2.  Inline (direct-dictionary) annotations are not edited;
only indirect objects.  A document with no page translations and only
unmatched annotations still exits with the old "no non-empty translations"
message unless `--dry-run` is used.

## P3-ANN-2 — form widget value write-back (P2 — CLOSED)

**Scope (this slice).**  Text fields only (`/FT /Tx`, including inheritance
through `/Parent`): translate `/V` through the map (v1 source or v2 page +
`/Rect` bbox), rewrite `/V`, and regenerate `/AP /N` with the field's
`/DA` face when that face covers the target.  If the target has glyphs the
`/DA` face lacks, skip the field with a reason (CJK AP font policy is
P3-FONT-1).  Do not touch `/DV`, `/Ff`, choice/listbox or button widgets.

**Acceptance.**  `text_field.pdf`: `/V` changes to a Latin target, the
regenerated AP renders it, and non-widget pixels are identical; a no-widget
document stays byte-identical; report lists translated/skipped widgets;
tests for `/V` inheritance, `/DA` coverage, v1/v2 matching.

**Status — CLOSED (2026-11-28).**  Commit `dd118b9` + docs `4da0e41`,
fast-forwarded into `deps/parity-audit`.  Independent rerun: `torcular-write`
120 passed, CLI 39; `text_field.pdf` Text9 `/V` -> `test rotation angle`, AP
rebuilt, **0 px outside** the widget rect (1197 px changed inside); no-widget
fixture still byte-identical.

- `torcular-content` exposes `interp::generate_text_field_appearance`, a
  narrow wrapper over the renderer's `generated_annotation_appearance`, so the
  written AP shares the CPVT line layout, `/Q`, `/MK` and `/BS` rules
  instead of a second layout implementation.  It can carry a caller-resolved
  `/DA` face and reports characters that face cannot encode.
- `torcular-write` gains `annotation::page_widgets` (inherited `/FT`,
  `/Ff`, `/V`, `/DA`, `/Rect`), `preflight_text_widget` and widget
  handling in `update_annotation_texts`: a writable `/FT /Tx` widget gets
  `/V` on the dictionary that supplied it and a new `/AP /N`.  The face is
  the `/DA` resource resolved through widget/field `/DR`, AcroForm `/DR`,
  then page `/Resources`; a target it cannot encode is skipped without
  touching `/V`.
- `translate` matches widgets through the inherited `/V` (v1 source, v2 page
  + `/Rect` bbox + source) and reports
  `annotations.widgets.{translated,skipped,unmatched}`; skip reasons are
  `not_text_field`, `read_only`, `hidden`, `empty_value`,
  `value_not_string`, `no_rect`, `missing_font`, `font_coverage` and
  `layout`.  Documents without widgets keep the old report shape.
- `fx/form/text_field.pdf` (4 writable text widgets on page 1; 1 hidden and 1
  read-only skipped): `/V` 测试旋转角度 → `test rotation angle`, APs
  rebuilt.  pdfium 72 dpi A/B: 5808 changed px, **0 outside the four widget
  rects padded 1 px**.
- `fx/form/text_field_font_input_decimal_point.pdf` (widget `/DA (/Couri
  25.5 Tf)`, `/V` inherited through `/Parent`): `/V` `test` → `essai`,
  AP rebuilt.  pdfium 72 dpi A/B: 3905 changed px, **0 outside both widget
  rects**.
- No-widget `pdfium/annots/annotation_text.pdf` output is byte-identical to
  `6617a54`.
- Tests: `torcular-write` 120 passed, `torcular-cli` 39 passed (new: `/V`
  inheritance, widget `/DA` overriding AcroForm `/DA`, `font_coverage`
  skip leaving `/V`, read-only/hidden/non-text skips, v2 widget bbox
  matching, report shape).

**Limits.**  The AP uses the `/DA` size as written; `0 Tf` becomes 12 pt
instead of Acrobat's fit-to-box.  A simple font can only carry ASCII targets
(the show-text path writes a literal string), so an accented or CJK target on
a simple face is skipped as `font_coverage`; CJK AP fonts are P3-FONT-1.
Choice/listbox/button widgets are covered by P3-ANN-3 below; `/V` that is
not a string, read-only and hidden fields are skipped there too.  Inline
(direct-dictionary) widgets are not edited.  A document whose widgets all
skip still exits with the old "no non-empty translations" message unless
`--dry-run` is used.

## P3-ANN-3 — choice/listbox/button value write-back (P2 — CLOSED)

**Status — CLOSED (2026-11-30).**  Commit `6a128b4`, merged into
`deps/parity-audit`; independent rerun: write 160, content 432, CLI 53; raster
gate 829/808/21/0.  Extends the P3-ANN-2 annotation write-back to the two remaining
AcroForm widget kinds; text fields, FreeText and tables are untouched.

- `torcular-write::annotation` gains `choice_selections`, `WidgetValueEdit`
  (`Choice(Vec<String>)` / `ButtonState(String)`), `preflight_widget_value`,
  `update_widget_values` and `write_with_widget_values`.  Edits are applied in
  a dedicated pass before the overlay/annotation writer, exactly like the
  datasets pass; empty edits take the old path byte-for-byte.
- `/FT /Ch`: `/Opt` is parsed in both shapes (a string entry, or an
  `[export, display]` pair).  `/V` may be a string or an array and `/I` an
  index array; when `/I` is absent the selection is resolved from `/V`
  (export or display), like pdfium's `CPDF_FormField::GetSelectedItems`.
  The translated targets become the new `/V` (an array when multi-select),
  `/I` keeps the selected indexes, and `/AP /N` is regenerated by the same
  `generate_text_field_appearance` /Ch layout the renderer uses (combo value
  plus dropdown button, list-box rows with the dark-blue selection bar).  A
  missing `/DA` face is `missing_font`; a target it cannot encode is
  `font_coverage` (no appearance written).
- `/FT /Btn`: `/V` and `/AS` are set to the requested state.  The state must
  be `Off` or a name present in `/AP /N`; push buttons (`/Ff` bit 17) are
  `push_button`.  The stored symbol appearance is never rebuilt.  Button
  captions are not translated (separate follow-up).
- Report: choice/button outcomes join `annotations.widgets.{translated,
  skipped,unmatched}` with `kind` = `choice` / `button`; documents without
  widgets keep the old report shape.
- Fixtures (pdfium-dump 72 dpi A/B, changed pixels inside the widget rects,
  0 outside): `combo_box.pdf` Combo Box1 `/V` Tooltip -> `ToolTip hint`,
  `/I [0]`, AP regenerated (788 changed px); `list_box.pdf` List Box1
  (`[export, display]` pair) display `Foxit` -> `Fox IT`, `/V (Fox IT)`,
  `/I [1]`, row 2 highlighted (1645 px); `check_box_no_color.pdf` check box
  and radio `/V` + `/AS` -> `/Yes` with the stored `/Yes` stream (3845 px).
- Tests: `torcular-write` 160, `torcular-content` 434, `torcular-cli` 53;
  strict 13-page XFA baseline exit 0, 35-page mean 0.00536136; raster gate
  829 checked / 808 pass / 21 golden-only / 0 fail.

**Limits.**  A list box paints `/Opt` display text; the display rewrite is
P3-ANN-3a below.  Choice targets are not embedded through `--font`, so a CJK target
on a simple `/DA` face skips as `font_coverage`; P3-FONT-1 applies.  A radio
group is edited one widget at a time (the addressed widget turns on; siblings
are not forced Off).  Inline widgets are handled by P3-ANN-4 below.

### P3-ANN-3a — choice `/Opt` display rewrite (CLOSED 2026-11-30)

Commit `79034ec`, merged into `deps/parity-audit`.  When the selected option
is translated, the writer rebuilds `/Opt`: a string entry becomes
`[source, translation]`, a `[export, display]` pair keeps its export and
changes only display, and unselected/unmatched entries stay byte-identical.
The rebuilt array feeds the AP generator, so combo/listbox rows paint the
translation.  A shared `/Opt` is shadowed with a per-field array rather than
mutating the shared object (`list_box.pdf`'s `Different1` keeps the original
`35 0 R`).  Evidence: combo `/Opt [ (Tooltip) ] -> [ [ (Tooltip) (TIP) ] ]`,
`/V (TIP)`, AP `(TIP) Tj`; pair option `test -> TEST` keeps export `test`;
listbox third row becomes `TEST THREE` with the highlight preserved.  Tests:
write 166, content 432, CLI 53; default write byte-identical; strict 13/35 and
raster gate 829/808/21/0.  Limits: only the selected option is translated;
`/V` remains the translation rather than the export, so export-based readers
need `/I`; `/DV` and `/TU` are untouched.

### P3-ANN-3b — option-level /Opt translation (CLOSED 2026-11-30)

Commit `4ea8731` + docs `970ae7b`, merged into `deps/parity-audit`.
Independent rerun: write 172, content 432, CLI 53; gate 829/808/21/0.

A choice write now translates any matched `/Opt` row, not
only the selected one.  `WidgetValueTarget::Choice` carries `values` (the /V
per selection, as before) plus `options: Vec<ChoiceOption>` (an index and its
new display text); the translate pass reads every entry through
`choice_options`, matches the display first and then the export value, and
keeps unmatched entries as they were.  Selected rows still drive `/V` and
`/I`, and a translated selected row makes `/V` the translation.  The rebuilt
array feeds the AP generator, so a list box paints the translated rows and a
combo shows the translated label; a shared `/Opt` is still shadowed per field.

Evidence (`pdfium` fixtures, translate with a flat map, byte checks on the
objects): `list_box.pdf` List Box26 `/Opt [(test 1)(test 2)(test 3)(test 4)]`
with a map for three rows becomes
`[[(test 1)(ONE-1)][(test 2)(TWO-2)][(test 3)(THREE-3)](test 4)]`: the
unmatched row stays a byte-identical string, every export survives, `/V`
stays `(test 4)` and `/I [3]`; its AP paints `(THREE-3) Tj` on the normal row
and `(test 4) Tj` white on the blue selected row.  With all four rows mapped
the AP paints `THREE-3`/`FOUR-4` and `/V (FOUR-4)`; the shared `35 0 R`
(used by `Different` and `Different1`) is unchanged and each field gets its
own array.  `combo_box.pdf` Combo Box25
`/Opt [(123)(test)(测试)]` with `test -> TEST-2`, `测试 -> Test-CN` becomes
`[(123)[(test)(TEST-2)][(测试)(Test-CN)]]`, `/V (Test-CN)`, so the unselected
row is translated while the selected value is the translation; its AP paints
`(Test-CN) Tj`.  Tests: write 172, content 434, CLI 53; default `write` bytes
match the base binary; strict 13/35 (mean 0.00536136) and raster gate
829/808/21/0.

**Limits.**  Option-level edits reuse the selected-value gate, so a field with
no `/V` / `/I` is still `empty_value` and gets no `/Opt` rewrite.  `/V`
remains the translation rather than the export; `/DV` and `/TU` are untouched
and scripts are not run.  Only visible list-box rows appear in the AP; a combo
popup is drawn by the viewer from the rewritten `/Opt` table.

### P3-ANN-4 — inline `/Annots` editing (CLOSED 2026-11-30)

Commit `0afb52b`.  `AnnotationTarget` is now either an indirect `ObjectId`
or `Inline { page, index }`; `page_annotations`/`page_widgets` return direct
`/Annots` dictionaries as well.  Text edits replace `page /Annots[index]` in
place (the array may be direct or an indirect object), leaving every other
entry and page key untouched.  Inline FreeText rebuilds its AP; Text/markup
updates `/Contents` and `/RC`; inline widgets go through the same
`/V` + `/AS` + choice `/I`/`/Opt` + AP path as indirect ones, using the
page's `/Resources` when the field has no `/DR`.  Reports identify inline
entries as `annots[i]` (widgets add `/T` when present).  Mixed direct and
indirect arrays work; a no-edit call is a no-op.  Tests: write 181, content
435, CLI 53; an inline fixture keeps `/Annots` length 4 and updates FreeText,
Text and Widget entries; default bytes on an indirect-only PDF are identical
to `c798fba`; strict 13/35 and raster gate 829/808/21/0.  Limits: only direct
dictionaries in a page `/Annots` array; inline annotations inside other
containers are out of scope.

## P3-XFA-1 — XFA datasets/template write-back (P2 — datasets slice CLOSED)

XFA pages currently translate by overlay; the template/datasets still hold the
source language.  Rewriting datasets and forcing re-render is a separate
contract (and a script-safety boundary).

**Status — CLOSED (2026-11-29).**  Committed on branch `p3-xfa-data`.

**Scope (this slice).**  Static `datasets` only:
- `translate --xfa-datasets` (default off) matches each non-empty datasets
  leaf through the map (v1 by value text, exact then whitespace-normalised;
  v2 by the new optional `field_path` first, then an unused segment with the
  same source) and rewrites the packet.  Matched values are no longer overlaid
  on an XFA-painted page; unmatched values keep the existing overlay/page path.
- `torcular_xfa::rewrite_dataset_values` changes only leaf character data and
  copies the rest of the packet byte-for-byte (namespace declarations,
  attributes, comments, CDATA wrappers, indentation).  Document order is kept;
  an empty element is expanded to `<name>value</name>`.
- `torcular_xfa::write_dataset_edits` locates the `datasets` packet in an
  `/XFA` name/stream array or a single XDP stream and re-encodes that stream
  with its original encoding (plain stays plain, FlateDecode stays
  FlateDecode).  Template, xfdf, page streams, annotations and AcroForm fields
  are not modified; no script is executed.
- The XFA layout can bind field values to datasets
  (`layout_page_with_datasets`, `paint_xfa_page_with_datasets`).  Reading
  commands (`text`, `render`, `search`, `layout dump`) bind by default so an
  XFA reader and our painter agree; `translate` binds only with the flag,
  which keeps flag-off output byte-identical.
- Report: `xfa_datasets.{translated,unmatched,skipped}` with per-field lists;
  the section is absent when the document has no datasets packet.

**Verification.**  A synthetic static-XFA fallback page (`form1.city` =
`Oslo`, `form1.zip` = `0150`, template value `template-default`):
v2 `field_path` segment and v1 value map both write `form1.city`; `xfa`
extraction and `text` report the target, `form1.zip` keeps `0150`, the
template packet is byte-identical, and the dataset stream still carries
`/Filter /FlateDecode`.  Flag-off output for the same map is byte-identical to
the `29a526e` binary (md5 `c2c0567e`).  An XFA document with no datasets
packet produces no `xfa_datasets` section and byte-identical output with the
flag on.  `torcular-xfa` 32, `torcular-content` 395, CLI 46 tests pass.

**Limits.**  Template text, XFDF, scripts, signatures and structural XFA
(tables/repeats) are out of scope.  Only streams with no filter or a single
FlateDecode filter are re-encoded; a `DecodeParms` dictionary, an external
stream or a filter chain leaves the packet untouched and reports every matched
path as skipped.  The `/AcroForm` dictionary must be an indirect object.
Repeated datasets paths are all rewritten from one edit; a field name that
matches several sibling paths uses the shortest suffix, so repeated subforms
keep the first instance.  Our renderer paints a static XFA page from its page
stream, so datasets edits there are visible to XFA readers and extraction, not
to the pixels; only fallback (dynamic-XFA placeholder) pages are re-painted.
A v2 segment must carry both `bbox` and `field_path`; the bbox is ignored for
the datasets match but is still required by the current parser.

**Status — CLOSED for the static datasets slice (2026-11-29).**  Commit
`9c8caa9`, merged as `17c9baf`.  Independent rerun: `torcular-xfa` 32,
`torcular-write` 131, `torcular-content` 395, CLI 46; the synthetic fixture
`form1.city Oslo -> 柏林` yields `City 柏林` and reports
translated=1/unmatched=1 while `form1.zip` stays `0150`.  A v2 segment still
needs a `bbox` next to `field_path` (the parser requires the field even
though datasets are document-level).

## P3-TYPE-1 — shaping measurement (CLOSED)

**Decision.**  Add `rustybuzz` (0.20.1, already cached) for **measurement
only**: shaped advances and kerning feed `wrap_text` and scale-fit.  PDF
output stays Unicode text; shaped GIDs/TJ adjustments remain a later contract.

**Status — CLOSED (2026-11-29).**  Branch `p3-shaping`, merged as
`359e388`.  Independent rerun: `torcular-write` 131 passed, CLI 46; the
default report says `shaped_measure: false` and outside 0; with
`--shaped-measure` it says `true`, outside 0, strict pass; the default
output hash is identical to the pre-flag build.  `rustybuzz` 0.20.1 is a `torcular-write` dependency (pure
Rust; `cargo check -p torcular-web --target wasm32-unknown-unknown` passes).
New module `torcular-write/src/shaping.rs`: `measure_shaped_text_width`
shapes with `UnicodeBuffer::guess_segment_properties` + `rustybuzz::shape`
and sums `x_advance / units_per_em * size`, so GPOS kerning, ligatures and
Arabic joining are included.  `measure_text_width` is unchanged and remains
the per-character skrifa measurement; `measure_text_width_shaped` shapes
first and falls back to it.  A face that cannot parse, or lacks a glyph for
the run, declines — the shaped path never measures `.notdef` boxes.

`translate --shaped-measure` selects the shaped path (default OFF).  A
`Measure` mode is threaded through `wrap_text`, `reflow_draw_box`,
`plan_reflow`, `legacy_reflow_box` and the inline collision scale; with the
flag off all four sites call `measure_text_width` exactly as before, so
placements, bboxes and output bytes are those of the 29a526e binary and the
report records `shaped_measure: false`.  With the flag on the report records
`true`.  v1/v2 maps, QA, annotations and the PDF output were untouched by
that slice; the output side is T-TYPE-1b2 (below).

**Why opt-in.**  The writer paints Type0/Identity-H show operators, which
advance by `hmtx` with no kerning or TJ adjustments.  A shaped measurement is
therefore *narrower* than the ink on kerned runs: the flag previews the
measurement half of T-TYPE-1b2 but must not become the default layout until
the output side can emit matching advances.

Evidence.  Liberation Sans at 100 pt: `AV` shaped 125.98 vs `A`+`V` 133.40
(`To` 105.62 vs `T`+`o` 116.70); Noto Sans Arabic (test subset, GSUB kept)
`السلام` 243.1 vs 355.9 for isolated-form advances (−31.7%).
`3bigpreview` full map (`--reflow --surgical --qa --qa-strict`, 72 dpi):
default off reproduces 29a526e byte-for-byte (same placements/bboxes, outside
1 / 484704 px); with `--shaped-measure` outside 0 / 484704 px, mean coverage
1.0000, 17 translated lines, 3 shrunken (same lines/scale as baseline) and,
with Noto Serif CJK, 13 of the 14 placed draw boxes move (27 fields including
`legacy_draw_bbox`; none with Liberation Sans, whose map targets are Latin
codes without kern pairs).

**Known limit before T-TYPE-1b2.**  Synthetic 30×"To AV" target on the same
block with `--shaped-measure`: 12 wrapped lines becomes 10 and outside grows
to 313 px (ratio 6.5e-4), so `--qa-strict` fails there; with the flag off it
stays at 12 lines / 0 px.  Short single-token targets (the gate fixture) stay
inside the 1 pt mask.  This is the measurement half; T-TYPE-1b2 closed the
write side (below).

## T-TYPE-1b2 — shaped TJ output (CLOSED)

**Scope (this slice).**  `OverlayText` gains `shaped` (default false) and
`translate --shaped-measure` sets it on every overlay line, so the Type0/
Identity-H run paints the same advances the layout measured.  When the line is
a plain one-to-one mapping, `shaped_show` (`torcular-write/src/lib.rs`)
shapes it with `shaping::shape_one_to_one` and writes

    [<gid0> adj0 <gid1> adj1 ...] TJ

with `adj = round(W - shaped_advance * 1000 / units_per_em)`, where `W` is
the same `hmtx` advance rounded to thousandths that `create_subset_font`
puts in `/W` (a positive number shortens the advance, so it tightens).  The
rounding remainder carries into the next glyph, so the painted sum equals the
shaped sum to within half a thousandth of an em, and zero adjustments are
omitted.  GID order, the subset, `/W`, `ToUnicode` and the cover rectangles
are unchanged; no GID reordering is done.

Runs that are not a plain one-to-one mapping keep `Tj`: a ligature has fewer
glyphs than characters (`shape_one_to_one` checks the cluster of every glyph
and that the glyph is the character's cmap entry), and a joined script runs in
visual order.  A run whose every adjustment rounds to zero also keeps `Tj`,
so unkerned text and every flag-off run stay byte-identical to `1c4af3f`.

**Status — CLOSED (2026-11-29).**  Branch `p3-tj`, merged as `2c6c857`.
Independent rerun: `torcular-write` 137, `torcular-cli` 50, gate
829/808/21/0; a 30×`To AV` target with `--shaped-measure` gives outside 0 and
`--qa-strict` pass, while flag-off output keeps the old hash.

- 30×"To AV" (Liberation Sans, 12 pt, `--reflow --surgical --qa --qa-strict`
  on `3bigpreview`): `--shaped-measure` wraps **10 lines**, `--qa-strict`
  **pass**, **outside 0 / 484704 px**.  The same run on `1c4af3f` fails at
  10 lines / 179 px (ratio 3.69e-4).  With the flag off the output is 12 lines
  and its md5 equals the `1c4af3f` binary's.
- Full map on `3bigpreview` (`--shaped-measure`): 17 lines, `--qa-strict`
  pass, outside 0; the flag-off PDF hash is unchanged from `1c4af3f`.
- 10 of the 26 To-AV overlay streams carry a TJ array, e.g.
  `[<000D> 111<000F><0001> 55<000B> 74<000E>...] TJ`; the other 16 lines
  (`B02`-style codes) have no kern and keep `Tj`.
- Unit: `To AV` painted width equals `measure_shaped_text_width` within
  0.01 pt at 12 pt (hmtx sum − adjustments); "lll" is byte-identical shaped or
  not; a liga font ("fi") and joined Arabic fall back to `Tj`.

**Limits.**  Complex scripts still paint unshaped advances; Latin ligatures are
handled by T-TYPE-1b2a below.  Only horizontal runs are adjusted; vertical
writing and `--in-place` text replacement are untouched.  Adjustments are
integer thousandths of an em.

### T-TYPE-1b2a — shaped GID for Latin ligatures (CLOSED 2026-11-30)

Commit `2a39531`.  With `--shaped-measure` on, the overlay path can subset and
paint a shaped glyph run: `shape_run` keeps glyph ids, advances, offsets and
clusters; `shape_ligature_run` accepts only strictly increasing clusters, one
glyph per cluster, zero offsets, valid UTF-8 boundaries, and at least one
glyph that differs from the cmap.  `create_subset_font_with_glyphs` accepts
the resulting `BTreeMap<u16, String>`; the old `create_subset_font` is a thin
char wrapper and keeps existing callers byte-identical.  ToUnicode writes all
UTF-16 units of a cluster, so the `fi` ligature gid maps to `0066 0069` and
text extraction returns `fi`; a glyph that would need two different texts in
different runs makes that run fall back to `Tj`.  `To AV` one-to-one output
and the flag-off bytes are unchanged; joined Arabic still declines.  Evidence:
`fi` fixture emits one glyph code and extracts `fi`; painted width equals
`measure_shaped_text_width` within 0.01 pt; CLI `fi fi ffi f` uses 6 gids for
11 characters with `--qa-strict` outside 0.  Tests: write 194, content 438,
CLI 54; strict 13/35 and raster gate 829/808/21/0.  Limits: RTL/bidi/Indic and
multi-glyph clusters remain slice B/C; a run with ambiguous gid text falls
back; TJ cannot express non-zero offsets or mark positioning.

## P3-FONT-1 — CJK font policy (P3)

**Decision (2026-11-28, confirmed no-bundle 2026-12-02).**  Keep the default
bundle Latin-only and the `cjk-bundled-fonts` library feature opt-in; do not
add ~47 MB silently.  The CLI no longer enables that feature, so the shipped
binary ships no CJK face; CJK users supply a face (`translate --font`) or
native system fonts.  CJK annotation/text-field AP already works with a
caller-supplied face (P3-FONT-1a1/a2).

### P3-FONT-1a — CJK AP with a supplied face (P3)

Use the `--font` face for annotation AP when Helvetica or the field `/DA`
face lacks the target glyphs: subset-embed Type0/Identity-H + ToUnicode into
the AP form resources and draw GIDs.  Without a covering face, keep the
`font_coverage` skip.  No change to the default bundle size.

#### P3-FONT-1a1 — FreeText (CLOSED)

Commit `9a42d1f` (merged in `b2cb830`).  When the target is outside
Helvetica, `preflight_free_text` checks the supplied face, and the AP gets a
`/FAnn` Type0 subset; the content writes Identity-H GIDs (no literal Unicode
in the show operator).  Evidence: `annotation_freetext.pdf` with target
`你好世界` and DroidSansFallbackFull renders the AP, **0 px outside** the
/`Rect` (866 px inside); without `--font` the old `font_coverage` skip and
unchanged `/Contents` remain.  `torcular-write` 126 passed, CLI 42.

#### P3-FONT-1a2 — text field AP (CLOSED)

Commit `04886d1`.  When `generate_text_field_appearance` reports missing
glyphs, `plan_text_widget` rebuilds the AP with the supplied `--font` face
through the same embedded-subset path as FreeText (`/FAnn` Type0/Identity-H +
ToUnicode, GID show operator); `preflight_text_widget` and the CLI thread
`font_data` through.  Without a covering face the old `font_coverage` skip
and unchanged `/V` remain.

Evidence: `text_field_font_input_decimal_point.pdf` (`/DA (/Couri 25.5 Tf)`)
with `/V test -> 日本` and `--font DroidSansFallbackFull.ttf`: AP uses
`/FAnn 25.50 Tf` and `<00010002> Tj`, `/V` is UTF-16BE, **0 px outside**
the widget rect (538 px inside).  A document with only annotation/widget
edits now writes output (annotation edits count as translations).
`torcular-write` 127 passed, CLI 42.

## P3-XFA-2 — XFA structural features (P3)

### XFA-2a — static table/row layout (CLOSED 2026-11-29)

Commit `6fb3bdb`.  `walk_container` dispatches on `layout`: default/tb keeps
the old path, `table` uses `layout_table`, `row` uses `layout_row`.  Table
columns come from `columnWidths` (including `-1` remainder columns), cells
are laid left-to-right, row height is the max cell height (explicit h/minH/
content), and y advances by the real table height.  A table that does not fit
the remaining area is skipped whole with a warning (no pagination, no script
special-casing).  `draw` + `<ui><textEdit>` no longer gets the widget
background; only `field` is a widget.

Evidence: geometry unit tests (cell x 0/100/250, row y 0/30/54, first-row
height 30, table bottom 94, vAlign-middle baseline) and the CLI fixture
`crates/torcular-content/tests/fixtures/xfa/table_static.pdf` (text extracts
R1C1 R1C2 / R2C1 R2C2 / A1 A2 A3 / B1 B2 B3 / C1 C2 C3).  `bug_434` p1
0.07247 -> 0.07006498; strict 13 pages do not regress; 35-page mean
0.00544513 -> 0.00537627; raster gate 829/808/21/0.

Limits: static template rows only; no `occur` repeat (XFA-2b handles the
tb case), no flow/auto-height, no cross-page split, no colSpan/rowSpan, no
table border; `bug_434`'s scripted Result column stays unresolved.

### XFA-2b — fixed-height repeated subforms (CLOSED 2026-11-29)

Commit `0dd1e7d`, merged as `b72e763`.  Independent rerun: `torcular-xfa` 40,
content 396, CLI 50; fixture `text` is `A/B/C`; strict 13 mean 0.00178900,
35-page 0.00537627, `bug_434` 0.07006498, raster gate 829/808/21/0.

A subform whose `<occur>` allows more than one instance
(`max != 1` or `initial > 1`) is laid out once per datasets element.
`XfaForm::dataset_tree` parses the packet into an order-preserving tree with
repeated siblings kept (the flat `XfaFieldValue` list is unchanged, so
write-back semantics do not move); `walk_repeated` binds instance *n* to the
*n*-th same-named element and stacks instances at pitch = subform `h`, else
the height the first instance consumed, else 0 with a warning.  The parent
cursor advances by the total height and there is no gap between instances.
Field lookup is scoped to the container's data element, so each instance
reads its own values; inside an instance a missing child is unbound instead
of matching the first same-named leaf anywhere in the packet.  `max` clamps
data instances only and `min` pads blank ones.

Evidence: `crates/torcular-content/tests/fixtures/xfa/repeat_subforms.pdf`
(`text` extracts `A`/`B`/`C` on three lines) and layout tests for the 20pt
pitch (borders at 18/38/58, w=100 h=20, values A/B/C), the content-height
pitch fallback (18pt), `initial="3"` without data, and `max="2"` truncating
three data instances to two.  No corpus page repeats (7 templates carry
`<occur>`, all `max="-1"` with the default `initial=1` and no datasets), so
strict 13 mean stays 0.00178900, 35-page mean 0.00537627, `bug_434`
0.07006498; raster gate 829/808/21/0.

Limits: fixed height only — no flow/auto-height, no pagination or cross-page
split (instances past the remaining area warn and are still painted); a table
row subform with `occur` keeps the table's static rows; repetition from data
needs datasets binding (`translate --xfa-datasets`, `text`, `search`); a
repeated path still rewrites every same-path leaf on write-back, so per-
instance write-back is not possible yet.

### XFA-2c — single-line flow / auto-height (CLOSED 2026-11-29)

Commit `84df147`, merged as `33e0f09`.  Independent rerun: `torcular-xfa` 42,
content 397, CLI 50; gate 829/808/21/0; the fixture extracts A/B/C and the
recorded strict/35-page numbers hold.

A leaf (draw/field) without an explicit h is now as tall as
its single line: font.size * 1.2 plus the top/bottom margin insets (minH is a
lower bound, a check button is its ui square).  Its positioned box uses that
height, so a border/background without h no longer collapses to zero.  A tb
child without h advances the parent cursor by the height it actually consumes
instead of 0; a container without h returns the accumulated child height
(plus its own margin insets) instead of the remaining area.  Explicit h keeps
the declared height, and a node with an explicit y sits at its coordinate
without advancing the cursor, so absolute-positioned corpus pages are
unchanged.  Multi-line text is still clamped to one line, table/row/repeat
branches are untouched, and content past the area only warns (no clipping or
pagination).

Evidence: layout tests flowed_leaves_without_h_stack_by_content_height (three
no-h draws at 20pt each: tops 22/42/62, wrapper consumes 60pt, the next draw
starts at 78) and explicit_height_and_absolute_position_keep_their_geometry
(declared h="30pt" at 38, next at 68; y="200pt" draw at 218 without moving the
cursor, following draw at 88).  CLI fixture
crates/torcular-content/tests/fixtures/xfa/flow_auto_height.pdf extracts
A/B/C with baselines 20pt apart (auto_height_fixture_stacks_three_lines).
Tests: torcular-xfa 42, torcular-content 404, CLI 51.  Corpus: strict 13 mean
0.00178900 -> 0.00178823, 35-page mean 0.00537627 -> 0.00537576, bug_434
0.07006498 -> 0.07006386; raster gate 829/808/21/0.

Limits: one line per leaf — no automatic wrapping (a long run is still
clamped to its box width), no line-height from para leading, no caption height
above/below the value, no shrink/grow or pagination; a flow that overflows the
content area warns and paints past it.

### XFA-2c2 — multi-line wrapping / para leading (CLOSED 2026-11-29)

Commit `ed2bd3f`, merged into `deps/parity-audit` from `776acb1`.  Independent
rerun: `torcular-xfa` 45, content 398, CLI 50; gate 829/808/21/0; fixture
text wraps three lines plus `After`, and the corpus numbers below hold.

An auto-height leaf now
wraps its text at the box width instead of clamping it to one line.

- Break rule: explicit \n is a hard break; Han/Kana/Hangul and full-width
  characters may break between any two characters; other scripts break on
  spaces; a word wider than the line falls back to per-character breaks.
- Line step: para `lineHeight` when >= 1pt, otherwise font size * 1.2
  (cxfa_node.cpp:2422-2432).  A line may exceed the box by 0.2 em before it
  breaks — `CFGAS_Break::IsGreaterThanLineWidth` adds the tolerance, set to
  `font size * 0.2` at cxfa_textlayout.cpp:233/314 (static text) and
  cxfa_node.cpp:3498 (field text out).
- Leaf height without h = lines * step + top/bottom insets (minH is a lower
  bound).  Each line becomes its own text item with the same origin x and a
  baseline stepped by `step`; the parent cursor advances by the wrapped
  height, so the next sibling follows the last line.  With an explicit h the
  box keeps that height and the old one-line clamp: only a
  `<textEdit multiLine="1">` wraps inside a fixed box, matching pdfium's
  `line_wrap_` rule (cxfa_node.cpp:3503-3505).  Captions stay single line.
- Vertical alignment uses pdfium's text height (lines - 1) * step + font size
  (cxfa_node.cpp:3900-3902), which is the old font-size block for one line.

Evidence: layout tests `wrapped_text_flows_three_lines_and_grows_the_leaf`
(100pt draw, 10pt text, six 8-letter words: tops 12pt apart, leaf is
3 * 12 + 4 + 4 = 44pt, the following draw starts 44pt lower),
`paragraph_line_height_sets_the_wrapped_line_step` (lineHeight 14pt: tops 14pt
apart, leaf 3 * 14 + 8 = 50pt) and `cjk_and_overlong_words_break_by_character`
(25 Han characters -> 20 + 5; a 26-letter word -> 20 + 6).  CLI fixture
`crates/torcular-content/tests/fixtures/xfa/wrap_multi_line.pdf` extracts
"absolute bootstrap" / "creation dwelling" / "elephant familiar" / "After" with
baselines 12/12/44pt apart.

Byte identity: `flow_auto_height.pdf`, `table_static.pdf` and
`repeat_subforms.pdf` render to the same PNG, `text --json` and `layout dump`
bytes as 776acb1.  Corpus on this machine: strict 13 mean 0.00178899 both
before and after (below the recorded 0.00189137 baseline), 35-page mean
0.00537627 unchanged, bug_434 0.07006498 unchanged; raster gate 829/808/21/0.
Tests: torcular-xfa 45, torcular-content 405, CLI 50.

Limits: static text in a leaf with an explicit h is still one line.  Wrapping
it would not change the box height, and our substitute face measures ~4% wider
than the golden's XFA font map, so four corpus pages (Date_FormCale,
Test_DateField en_US/en_GB, data_binding) would regress by 0.00007-0.00031 with
no geometry gain; metric parity or clipping has to come first.  No
justification/kinsoku rules, no shrink/grow, no spaceAbove/spaceBelow, no
caption height, no pagination or multi-column: content past the box still
warns and paints.

### XFA-2d — QR/PDF417/DataMatrix/1D barcode rendering (QR CLOSED 2026-11-29; PDF417 CLOSED 2026-11-30; DataMatrix CLOSED 2026-11-30; Code 128 B/C CLOSED 2026-12-01/02; Code 39, EAN-13, EAN-8, UPC-A and Codabar CLOSED 2026-12-02)

Commit `40caab9`, merged into `deps/parity-audit`.  Independent rerun:
`torcular-xfa` 49, content 401, CLI 50; `barcode_test` MAE
0.01397518; 35-page mean 0.00537592; raster gate 829/808/21/0.

Layout carries an `XfaBarcode` (type, bound value, `errorCorrectionLevel`,
module sizes) on the `Barcode` item instead of only warning.  The painter
encodes `QRCode` with qrcodegen 1.8.0 and emits one rectangle per dark
module, following pdfium's `CBC_TwoDimWriter`: an integer 1..=8 pt module
from `moduleWidth`/`moduleHeight` (default 1), a one-module quiet zone, and
integer centring.  The value comes from the normal field-value path, so
`--xfa-datasets` binds a translated/generated value.  PDF417 is implemented
below; the older marker warning is gone.

Evidence: `barcode_test.pdf`'s QR area is a 21x21 grid (218 dark pixels) in
the 25.4 mm field; page MAE 0.01398755 -> 0.01397518 against the pdfium
golden.  The 13-page strict baseline is unchanged or better (0 regressions);
the 35-page XFA mean is 0.00537627 -> 0.00537592; raster gate 829 checked /
808 pass / 21 golden-only / 0 fail.  Tests: torcular-xfa 49, torcular-content
401, CLI 50.

Limits: qrcodegen may choose a different mask than pdfium's ZXing port (same
data and EC level, both valid); the golden places the symbol one pixel lower
(pixel rounding, not a layout rule); a box smaller than the module grid
paints nothing, matching pdfium's fixed-size writer.

PDF417 commit `c92681f`, merged into `deps/parity-audit` (independent rerun:
vendor 21 lib + 2 doc tests, xfa 54, content 409, CLI 50).  It uses the
vendored no-std encoder
(`vendor/pdf417`, upstream 8a59902, MIT; patches in `VENDORED.md`) through
`torcular_content::xfa_pdf417`.  The adapter validates the value (512-byte
cap), the error-correction level (0..8, default 2/M), 1..=30 columns,
3..=90 rows and the field box before calling the encoder, so an empty,
oversized or too-small field only warns.  It picks the widest legal column
count in 4..=8 that fits the width (pdfium derives columns from the writer
width) and the minimum rows the data needs; the painter reuses the QR module
/ quiet-zone / centring rules, with the ISO 15438 3X row height.

Evidence: `barcode_test.pdf` (value 1234567890, level 5) paints a 7-column x 11-row
symbol (188 modules wide, 33 high) in its 66.7 x 25.4 mm field;
page MAE 0.01397518 -> 0.01346559 against the pdfium golden.  The 13-page
strict baseline is unchanged or better (0 regressions); the 35-page XFA mean
is 0.00537592 -> 0.00536136; raster gate 829 checked / 808 pass / 21
golden-only / 0 fail.  Tests: torcular-xfa 54, torcular-content 409, CLI 50.

Limits: the Acrobat golden draws the same 188-module width in 18 rows
(54 pt tall), while a minimal 11-row symbol centred in the field covers the
middle 33 pt; other symbologies remain unimplemented.

DataMatrix commit `f380001` uses the vendored `datamatrix 0.3.3`
(`vendor/datamatrix`, upstream af18953, Apache-2.0 OR MIT) through
`xfa_datamatrix`: Latin-1 scalar encoding, 1555-byte cap, the smallest square
symbol that fits the field, and the same integer module/quiet-zone/centring
rules as QR.  `12345 -> 10x10`, `helloworld -> 14x14`,
`abcdefghijklmnopqrst -> 18x18`; `hello world` encodes (pdfium's encoder
returns an empty matrix) and every success round-trips through the vendored
decoder.  The TCPDF `example_050.pdf` 18x18 symbol decodes to
`http://www.tcpdf.org`, re-encodes to the same 18x18 bit matrix and decodes
back.  Tests: content 431, xfa 60, CLI 53; 35-page mean unchanged; raster gate
829/808/21/0.  Limit: Data Matrix ECC 200 fixes the EC level by symbol size,
so XFA errorCorrectionLevel is ignored; no external scanner is available.

Code 128 commit `3f8b827` + docs `b44c403`, merged into `deps/parity-audit`;
independent rerun: xfa 102, content 449, write 195, CLI 54; gate 829/808/21/0.
It adds `xfa_code128`, a Code Set B encoder: Start B
(104), the data values `ch - 32`, the mod-103 check symbol and the 13-module
stop, from the same ISO/IEC 15417 pattern table pdfium uses
(`kCodePatternTable`, BC_OnedCode128Writer.cpp:38-107).  Layout resolves the
XFA type names `code128`/`code128B` through a new `XfaBarcodeKind`
(pdfium lowercases the name before its table lookup, cxfa_ffbarcode.cpp:129-137,
and `kCode128` is built as a Code Set B writer, cfx_barcode.cpp:35-39); the
painter keeps whole modules and integer centring, adds the ten-module quiet
zone on both sides and runs the bars the full field height.  `123456` ->
`[104, 17, 18, 19, 20, 21, 22, 16, 106]`, 101 modules, 54 dark modules,
check 16.  Values are capped at 80 characters, matching pdfium's `Encode`;
an empty, non-ASCII (`é`), too-long, too-narrow or too-short field only warns.
Tests: xfa 102, content 451, write 195 (1 ignored), CLI 54; strict 13 mean
0.00161651, 35-page mean 0.00524692, raster gate 829/808/21/0.

Limits: the other 1D symbologies still warn as unimplemented.
Two pdfium behaviours are deliberately not copied: its 1D writer stretches the
module string across the widget with a fractional module and no quiet zone
(BC_OneDimWriter.cpp:255-289), so the quiet zone follows ISO/IEC 15417 instead,
and its alphabet check rejects `'"'` (34) even though Code Set B includes it.
No corpus page uses Code 128, so there is no golden evidence for the geometry.

Code 128 Code Set C (2026-12-02) adds `xfa_code128::encode_c`: each pair of
decimal digits is one symbol value 0..99, between Start C (105) and the same
mod-103 check and 13-module stop.  pdfium's `CBC_Code128::Encode` pads an odd
digit count with 0 before encoding (cbc_code128.cpp:40-43), and that padding is
reproduced; non-digits are rejected instead of copied as raw character codes
the way `Encode128C` does (BC_OnedCode128Writer.cpp:170-195), which cannot
produce a valid Set C symbol.  `123456` -> [105, 12, 34, 56, 44, 106],
68 modules, and the XFA type name is `code128C` (cfx_barcode.cpp:36-37).
Tests: xfa 123, content 486, write 212 (1 ignored), CLI 54; strict 13 exit 0
and 35-page mean 0.00524692, raster gate 829/808/20/1/0.  No corpus page uses
Code 128.

Code 39 (2026-12-02) adds `xfa_code39` with pdfium's alphabet and
`kOnedCode39CharacterEncoding` table
(BC_OnedCode39Writer.cpp:37-58).  `Encode` writes the characters in reverse
and then reverses the whole module array, so each character's element widths
end up mirrored; `BC_OnedCode39Writer_unittest.cpp:39-51,61-90` pins that
output, and the port keeps both steps so `PDFIUM` and `123` render the exact
unittest module strings at ratio 2 and 3.  The XFA type is `"code3Of9"`
(cxfa_ffbarcode.cpp:94), `wideNarrowRatio` accepts 2 or 3 and otherwise keeps
3, and the 80-character limit matches `CalcCheckSum`.  The XFA path never
enables `calc_checksum_`, so no check character is appended.  The painter
reuses the Code 128 geometry through a small `OnedSymbol` trait: whole
modules, integer centring, ten-module quiet zone, full-height bars.  Tests:
xfa 121, content 460, write 209 (1 ignored), CLI 54; strict 13 exit 0 and
35-page mean 0.00524692, raster gate 829/808/20/1/0.  No corpus page uses
Code 39, so the only oracle is pdfium's unittest vectors.

EAN/UPC (2026-12-02) adds `xfa_ean`: EAN-13 is 95 modules from a 3-module
start guard, six left digits whose L/G parity comes from the first digit, a
5-module middle guard, six R digits and a 3-module end guard; EAN-8 is the
same layout with four digits per side (67 modules) and UPC-A is EAN-13 with
an implicit leading zero (all L).  The tables come from pdfium
(BC_OnedEAN13Writer.cpp:37-57,99-133, BC_OnedEAN8Writer.cpp:102-125,
BC_OnedUPCAWriter.cpp) and `1234567890128`, `7776665554440`, `12345670`,
`99441104`, `123456789012` and `777666555440` match the three unittests byte
for byte.  `Encode` runs the CBC_EANCode::Preprocess completion described
below, so short values are padded and gain a check digit; `check_digit` exposes pdfium's
`EANCalcChecksum` for 7/11/12-digit data.  The painter extends the shared 1D geometry with per-side
quiet zones and uses ISO/IEC 15420's 11-module left and 7-module right zones
instead of pdfium's 7/7 padding.  Tests: xfa 121, content 472, write 210
(1 ignored), CLI 54; strict 13 exit 0 and 35-page mean 0.00524692, raster
gate 829/808/20/1/0.  No corpus page uses an EAN/UPC symbol.

EAN/UPC padding and check digit (2026-12-02) ports CBC_EANCode::Preprocess
(cbc_eancode.cpp:47-72): a non-empty all-digit value of at most 12/7/11
digits is left-padded with zeros and the EANCalcChecksum character is
appended; a longer value is cut to its first 13/8/12 digits and its supplied
check digit is not verified.  CheckContentValidity still rejects an empty or
non-digit value before filtering, so 12a paints nothing.  The label uses the
same processed digits (layout repeats the small checksum), so 123 shows
0000000001236 and 123456789012 shows 1234567890128.  Tests: xfa 129,
content 492, write 215 (1 ignored), CLI 54; strict 13 exit 0 and 35-page mean
0.00524692, raster gate 829/808/20/1/0.

Codabar (2026-12-02) adds `xfa_codabar`: seven elements per character with
a wide element where the character bit is set, start/end delimiters A/B by
default and `startChar`/`endChar` overrides (T/N/*/E alias A/B/C/D),
`wideNarrowRatio` 2 or 3, and pdfium's width expansion loop
(BC_OnedCodaBarWriter.cpp:36-44,153-200).  `123`, `-$./:+` and the N/* alias
case match `BC_OnedCodaBarWriter_unittest.cpp` byte for byte.  An empty value
is rejected like `CBC_Codabar::Encode` (cbc_codabar.cpp:34-39), even though
the raw writer would encode a bare A/B pair.  Tests: xfa 122, content 481,
write 211 (1 ignored), CLI 54; strict 13 exit 0 and 35-page mean 0.00524692,
raster gate 829/808/20/1/0.  No corpus page uses Codabar.

### XFA-2d — 1D barcode human-readable text (2026-12-02)

pdfium draws a one-dimensional barcode value as text by default:
CXFA_FFBarcode::UpdateWidget applies textLocation (the XFA default is below,
cxfa_barcode.cpp:22-23) and forces printCheckDigit on for Code 39, EAN-8,
EAN-13 and UPC-A (cxfa_ffbarcode.cpp:238-253); CBC_OneDimWriter then runs
ShowChars from RenderDeviceResult (BC_OneDimWriter.cpp:174-289).  The layout
now emits an XfaTextRun on the barcode item (role "barcode") for the six 1D
symbologies and none for QR/PDF417/Data Matrix, whose CBC_TwoDimWriter never
shows text.

Geometry follows ShowChars/ShowDeviceChars/CalcTextInfo: the font size is
truncated to a whole point, the strip is font_size+1 high, the text is
centred horizontally and the baseline is 1 pt above the widget bottom for
below/belowEmbedded or font_size below the widget top for above/aboveEmbedded.
The embedded variants narrow the white strip to the measured text width; the
others span the widget.  textLocation is case-insensitive and unknown values
keep below.  The strip is painted by barcode_ops only when the symbol was
produced, so a failed encode or an undersized field leaves no orphan text.
The painter and the writer both take the run baseline verbatim for
role="barcode" (the ordinary text paths still derive it from the run box),
and the writer feeds the label through the same subset/emit_text pipeline as
field values.

Label text mirrors the encoders: Code 128C pads an odd digit count with 0
(CBC_Code128::Encode), Code 39 drops a leading/trailing * but keeps the input
case (BC_OnedCode39Writer::RenderTextContents), and no text is drawn when the
value contains a space or the encoder would reject it (the RenderDeviceResult
space check).  Tests: xfa 127, content 486, write 213 (1 ignored), CLI 54;
strict 13 exit 0 and 35-page mean 0.00524692, raster gate 829/808/20/1/0.  No
corpus page uses a 1D barcode, so the geometry is pinned by unit and raster
tests rather than a golden.

Code 39 checksum (2026-12-02) follows CXFA_FFBarcode::UpdateWidget: XFA
checksum="auto" calls SetCalChecksum (cxfa_ffbarcode.cpp:196) and Code 39
always forces print_checksum_ on (cxfa_ffbarcode.cpp:252), so the mod-43
character goes into both the symbol and the label.  `xfa_code39::check_character`
ports CalcCheckSum (BC_OnedCode39Writer.cpp:63-84): the value is upper-cased,
one leading and one trailing `*` are dropped like FilterContents, an interior
`*` adds nothing, and the table is the 43 characters without `*`.
`encode_with_options` appends the character after the payload (16 modules at
ratio 3).  The layout label appends the same character through a small
mirrored table (layout cannot depend on torcular-content), and the painter
passes XfaBarcode.checksum into the encoder.  An explicit
printCheckDigit="false" does not hide the character for Code 39, matching the
forced SetPrintChecksum(true).  Tests: xfa 128, content 490, write 214
(1 ignored), CLI 54; strict 13 exit 0 and 35-page mean 0.00524692, raster
gate 829/808/20/1/0.

Limits: a label wider than the widget is not clipped; the XFA template spec
explicitly lets software barcode data overflow the assigned field region, and
pdfium's ShowChars does the same.  Checksum values other than `auto` (the
1mod10 family) only apply to formats with optional checksums (2 of 5, MSI,
Code 11); none of the implemented symbologies support them, so the value is
ignored as the XFA spec requires.  Codabar
enforces pdfium's 8192-character `HasValidContentSize` cap, while Code
128/Code 39 keep their writer-specific 80-character limits and EAN/UPC their
fixed lengths.  Font inheritance is resolved by layout now (below).  Codabar now accepts up to 8192 characters: a 100-character
value still emits its label, where the old 80-character copy of the Code
128/39 limit dropped it.

Tests after the cap: xfa 133, content 505, write 218 (1 ignored), CLI 54;
strict 13 exit 0 and 35-page mean 0.00524692, raster gate 829/808/20/1/0.

### Interleaved 2 of 5 (2026-12-02)

XFA `code2Of5Interleaved` now encodes through `xfa_itf`: digit pairs
interleave five bars/five spaces with exactly two wide elements per digit,
start is four narrow elements and stop is wide-narrow-narrow.  Odd digit
counts gain a leading zero; the ratio is 2:1 or 3:1; quiet zones are 10X.
Label text is the padded digit string.  Tests cover the 45-module "1234"
symbol, the odd-count padding, invalid input and overlong values, plus a
layout/label check.  xfa 135, content 515 (feature) / 497 (default), write
215 (1 ignored), CLI 54; strict 13 exit 0 (35-page mean 0.00524692), raster
gate 829/808/20/1/0 unchanged.

### Standard / Industrial / Matrix 2 of 5 (2026-12-28)

`code2Of5Standard`, `code2Of5Industrial` and `code2Of5Matrix` now encode
through `xfa_code2of5` with `Code2Of5Variant`, default 3:1 wide/narrow ratio
(2:1 accepted), 10X quiet zone, digits-only validation, 8192-character cap and
no automatic check digit (XFA `checksum` ignored like ITF).  Standard uses
five bars/narrow spaces with 8-module guards; Industrial uses the Zint/BWIPP
`3-1-3-1-1-1` start and `3-1-1-1-3` stop; Matrix uses five alternating
elements plus gap with `3-1-1-1-1-1` / `3-1-1-1-1` guards (documented
convention; pdfium maps all three to `kUnknown`, so no reference engine
defines a single guard width).  Layout maps the Acrobat XFA names, painter
renders via `xfa_marks`, writer shares the symbol operations, and tests pin
module patterns, validation, width/label and writer parity.  content 933,
xfa 196; perf-lint 0.

### Code 49 (2026-12-02)

XFA `code49` now encodes through `xfa_code49`: ASCII is mapped through
Table 7, numeric runs of five or more digits use the numeric compaction,
codewords are packed seven per row, and each row carries a row check plus
the X/Y/Z symbol checks in the last row.  Rows render as 70 modules (`10`
start, four 16-module characters, `1111` stop) stacked to fill the field
height, with a 10X quiet zone; Code 49 has no human-readable label.  The
tables and algorithm follow libzint's `zint_code49` (BSD-3-Clause, full
notice in `xfa_code49_tables.rs`).  Tests pin "A" (2 rows, grid [10,48...],
row check 4), numeric "12345" (shift compaction [5,17,9], mode 2), invalid
and overlong input, layout mapping and painter emission.  xfa 140, content
531 (feature) / 513 (default), write 215 (1 ignored), CLI 54; strict 13 exit
0 (35-page mean 0.00524692), raster gate 829/808/20/1/0.

### Extended Code 39 (2026-12-02)

XFA `code3Of9extended` now maps ASCII 0..127 into Code 39 shift pairs
(`$`/`%`/`/`/`+` + a letter, with NUL `%U`, @ `%V`, ` ` `%W`) following
ZXing's Code39Writer, then runs the normal serializer (and mod-43 check when
`checksum="auto"`).  The 80-character limit applies to the converted string.
The human-readable label keeps the original value.  Tests pin `abc` ->
`+A+B+C`, NUL/@/~ mappings, checksummed equivalence, non-ASCII rejection,
layout and painter emission.  xfa 139, content 527 (feature) / 509 (default),
write 215 (1 ignored), CLI 54; strict 13 exit 0 (35-page mean 0.00524692),
raster gate 829/808/20/1/0.

### Code 11 (2026-12-02)

XFA `code11` now encodes through `xfa_code11`: five elements per character
(wide=2, narrow=1), `*` start/stop, a narrow separator between characters,
and mod-11 checks.  C (weights 1..10) always follows the data; K (weights
1..9) is added when the data exceeds ten characters.  A check value of 10 is
encoded as `-`.  Label text is the original value.  Tests pin "123" ->
payload "123-" and width 46, a 12-digit value -> "123456789012-8", invalid
letters and overlong values, layout and painter emission.  xfa 138, content
525 (feature) / 507 (default), write 215 (1 ignored), CLI 54; strict 13 exit
0 (35-page mean 0.00524692), raster gate 829/808/20/1/0.

### Code 128 Set A (2026-12-02)

XFA `code128A` now selects a Code Set A encoder: ASCII 0..=31 map to
values 64..=95 and 32..=95 to 0..=63, with the usual 103 start, mod-103
check and stop.  Control characters suppress the human-readable label
because the text path cannot paint them; the symbol itself is complete.
Tests pin "AB" (values 103,33,34,101,106) and "\tA" (73,33,36).  xfa 137,
content 521 (feature) / 503 (default), write 215 (1 ignored), CLI 54;
strict 13 exit 0 (35-page mean 0.00524692), raster gate 829/808/20/1/0.

### Code 93 (2026-12-02)

XFA `code93` now encodes through `xfa_code93`: nine-module characters from
the AIM BC5-1995 table, start/stop `*` plus the termination bar, and the two
mod-47 check characters (C weight 20, K weight 15).  ASCII outside the base
alphabet uses the standard $/%///+ shift characters.  The table, checksum
weights and extended-ASCII mapping follow ZXing's Code93Reader/Writer
(Apache-2.0).  Label text is the original value.  Tests pin the "A"
checksum characters (A/U), the 46-module width, extended `a` -> `dA`, invalid
non-ASCII and overlong values, plus layout/painter emission.  xfa 136,
content 519 (feature) / 501 (default), write 215 (1 ignored), CLI 54; strict
13 exit 0 (35-page mean 0.00524692), raster gate 829/808/20/1/0 unchanged.

### XFA font inheritance (2026-12-02)

Font is an inheritable XFA property.  Layout now resolves it top-down before
laying anything out: each subform/field/draw/exclGroup merges its own <font>
over the inherited font, overriding only the attributes it carries (typeface,
size, weight, posture, fill colour).  Leaves and barcode labels read the
resolved font, and a caption's <font> merges over the field font instead of
replacing it with defaults.  Test: a subform Courier 14 with a size-only child
font gives Courier 9, and an explicit Times 11 overrides both.  xfa 134,
content 506, write 218 (1 ignored), CLI 54; strict 13 exit 0 (35-page mean
0.00524692), raster gate 829/808/20/1/0 unchanged.

### XFA-2e — pageArea selection / multi-page layout (slice 1, 2026-11-30)

Commit `e84eeaa`, merged as `cf4432c`.  Independent rerun: `torcular-xfa`
53, content 401, CLI 50; PagePosition pages 1..5 extract
`First/Any/Any/Any/Last`; 35-page mean 0.00537592; raster gate 829/808/21/0.

Slice 1 selects the pageArea for a logical XFA page and
lays out that pageArea's own draw/field children; it does not emit multiple
PDF pages yet.

- `torcular_xfa::layout::page_count` derives the logical page count from the
  template: one page plus one per `<breakBefore targetType="pageArea">` flow
  sibling (the body itself starts page 1).  The PDF page tree still has one
  placeholder page, so this count is not `Document::get_pages()`.
- `select_page_area` follows pdfium's
  `CXFA_ViewLayoutProcessor::FindPageAreaFromPageSet_SimplexDuplex`, not a
  pagePosition rank table: page 1 takes `first`, middle pages take the first
  `any`/`rest` in template order (an earlier `any` beats a later `rest`),
  and the last page takes `last` (or `only` when the set has one page
  area).  No match falls back to `any`/the first area with a warning.
- `torcular layout dump`/`text --page N` on an XFA document map N onto the
  placeholder page (a cloned PageInfo with index = N), so the layout and text
  commands see the XFA page while the PDF still has one page.
- The selected pageArea's own draw/field children are laid out from the page
  origin (0, 0) with the contentArea as the flow box.  They are included in
  layout/text but **not** in `render` yet: the page-1 corpus pixels stay
  unchanged until the multi-page renderer slice.

Evidence: `PagePosition_any_rest.pdf` (5 pages) extracts `First`, `Any`,
`Any`, `Any`, `Last` for pages 1..5, the same text as
`PagePosition_any_rest_expected.pdf.{0..4}.png` (OCR).  All six PagePosition
goldens put `First` on page 1; the golden page 1 of `any_rest` also carries
the body.  Layout tests cover the 5-page break count, the
First/Any/Any/Any/Last selection, `only` on a one-page set, and `rest` when
no `any` precedes it.  `torcular-xfa` 53, `torcular-content` 403, CLI 50.
Strict 13 all unchanged or better (exit 0); 35-page mean 0.00537592
(unchanged); raster gate 829 checked / 808 pass / 21 golden-only / 0 fail.

Limits: no multi-page PDF output or page-tree insertion; body flow is laid
out on page 1 only and later pages warn "body content is not paginated"; the
pageArea furniture is not painted by render yet (the Acrobat goldens use a
real Myriad Pro face, so adding the 72/128pt furniture text to page 1 raises
the 35-page MAE against the golden); pageSet `occur`/`oddOrEven`, nested page
sets, content-overflow pagination and `rest` on a last page remain backlog.

### XFA-2e — virtual page render (slice 2, 2026-11-30)

Commit `b0a75e3` + docs `f1e1827`, merged into `deps/parity-audit`.
Independent rerun: pages 1..5 render 612x792 with ink
3041/2244/2244/2244/6732; 35-page mean 0.00536136; gate 829/808/21/0.

`torcular render
<xfa.pdf> N --out` now renders logical page N (1..=`page_count`) by borrowing
the single placeholder PDF page: `xfa_page_count`/`xfa_virtual_page` clone
its `PageInfo` with `index = N`, so the painter's XFA page number and the
page box come from the placeholder while the PDF page tree and the output
file stay unchanged.

- Page 1 keeps slice 1's output: `XfaRenderOptions::for_page(false)` paints
  the body flow with `include_page_area_furniture = false` and runs the
  placeholder's annotations, so the page-1 PNG is byte-identical to
  `deps/parity-audit`.
- Page N>1 paints only the selected pageArea's own draw/field children
  (`include_page_area_furniture = true`) and skips annotation appearances,
  which belong to the placeholder.  The body still lays out on page 1 only
  and the layout warns "body content is not paginated".
- N = 0 or N > `page_count` still fails, now reporting the XFA bound
  (`1..=5`) instead of the PDF page count.

Evidence (72 dpi, `PagePosition_any_rest.pdf`): pages 1..5 render 612x792;
ink pixels 3041/2244/2244/2244/6732; text extraction and OCR read
`First/Any/Any/Any/Last`; page MAE against the Acrobat goldens
0.00406/0.00403/0.00403/0.00403/0.01464 (page 5's `Last` furniture sits at a
different offset than the golden).  Page 1 is byte-identical to a
`deps/parity-audit` build.  `torcular-xfa` 55, `torcular-content` 411, CLI 53;
strict 13-page baseline exit 0; 35-page mean 0.00536136 (was 0.00537592);
raster gate 829 checked / 808 pass / 21 golden-only / 0 fail.

Limits: `render` still writes one PNG per invocation and does not insert
pages into the PDF, so a multi-page output/writer slice is still needed;
content pagination (body flow continuing on pages 2..N) is still open, so a
later page shows only its pageArea furniture.

### XFA-2e — multi-page PDF writer (slice 3, 2026-11-30)

Commit `7e9197b` + docs `ceed378`, merged into `deps/parity-audit`.
Independent rerun:
`write --xfa-pages` on `PagePosition_any_rest.pdf` yields 5 pages; text
pages 1..5 read `First` (+ body/furniture)/`Any`/`Any`/`Any`/`Last` and no
"Please wait"; 72 dpi MAE against the Acrobat goldens
0.005562/0.003956/0.003956/0.003956/0.013986.  The default `write` output is
byte-identical on the same input.  `torcular-write` 144, `torcular-content`
409 + 4, CLI 53 + 1; strict 13-page baseline exit 0; 35-page mean 0.00536136
(unchanged); raster gate 829 checked / 808 pass / 21 golden-only / 0 fail.

`torcular write <in> <out> --xfa-pages [--keep-xfa] [--font-dir DIR]` replays
the layout IR as real PDF pages: page 1 keeps its Page object and `/Annots`
with the placeholder `/Contents` replaced, pages 2..N are fresh Page dicts
(MediaBox/CropBox/Rotate/UserUnit copied, same `/Parent`) inserted after the
previous page with `/Count` bumped.  Vector text is written per XFA
typeface/style as one Type0/Identity-H subset (`XF0`, ...) with a ToUnicode
map; the baseline uses the painter's formula (`rect.top - ascent * size`,
draws normalise the ascent to the ascent..descent span, fields keep the raw
ascent).  Borders reuse the painter's fill/stroke/band string builders from
the new `torcular_content::xfa_marks` module, so both emit one copy.

`torcular_content::layout_xfa_page_items` and `xfa_substitute_face` expose
the item IR and the painter's substitute resolution;
`torcular_write::xfa_pages::write_xfa_pages` returns bytes plus a report of
pages, warnings and whether the XFA packet was flattened.  Default flatten
removes `/NeedsRendering` and `/AcroForm /XFA` while keeping `/Fields`,
`/DR`, `/DA` and the page annotations; `--keep-xfa` keeps the packet and
warns that an XFA viewer may re-layout the tree.  Guards refuse a
multi-placeholder-page document, a missing `/Parent`/`/Kids`, a page-area
medium that differs from the MediaBox, `/Rotate != 0` and `/UserUnit != 1`
(NotImplemented/Edit).  Slice 3 skipped barcode/image/special UI; slice 5
now writes barcodes and the special UI marks, while image still warns and is
skipped.  Slice 4 paginates the body across pages, so pages 2..N are no
longer furniture-only.

Limit: the bundled generic faces (Chrome Sans/Serif) are bare Type 1
programs and the standard-14 Foxit faces are bare CFF, so `subsetter` cannot
embed them.  For those runs the writer substitutes the bundled Liberation
sfnt face of the same style for the Type0 subset while keeping the painter
face's ascent/descent for the baseline; the run is skipped with a warning
when even that face lacks a glyph.  The PNG MAE above is measured with this
fallback.  Non-zero-face (`.ttc`) subsetting is wired through the new
`create_subset_font` `face_index` argument but no slice-1 path uses it yet.
### XFA-2e — body pagination across page areas (slice 4, 2026-11-30)

Commit `b62dd3e` + docs `72a1fa8`, merged into `deps/parity-audit`.
Independent rerun: 10 x 20pt draws in a 100pt contentArea
layout as 2 pages (5 + 5); `write --xfa-pages` output extracts lines 1..5 on
page 1 and 6..10 on page 2.  `PagePosition_any_rest.pdf` still writes 5 pages
with text `First` (+body)/`Any`/`Any`/`Any`/`Last`.  Strict 13-page
baseline exit 0 (mean 0.00178899); 35-page mean 0.00536136 (unchanged); raster
gate 829 checked / 808 pass / 21 golden-only / 0 fail; default `write` output
byte-identical.  `torcular-xfa` 59, `torcular-content` 412 (+4), `torcular-write`
145, CLI 53 (+1).

`torcular_xfa::layout::layout_pages` / `layout_pages_with_options` return
`Vec<XfaLayoutPage>` and `torcular_content::layout_xfa_pages` exposes them
through the painter's font measure.  The body flow starts on page 1 and is
partitioned at top-level body children: when the next child's laid-out bottom
would exceed the page's contentArea, the child is rolled back and re-laid at
the top of the next page.  Individual items are never split; a child taller
than a whole page is placed alone with a warning.  The template page set still
sets the minimum page count and the pageArea each page selects (first /
any / rest / last); body overflow past the template count reuses a `rest`
area (then `any`, then `last`) and warns.  Each page carries its selected
pageArea's furniture followed by the body continuation for that page, so the
writer's page 1 is no longer the only page with body content.
`layout_xfa_page_items` and the single-page layout are unchanged for callers
that only need one page.

Limits: only a `tb` body paginates; a table/row body still lays out on page 1
and warns.  A page break happens only at a direct body child boundary, so a
single table row, repeated instance or subform is atomic and cannot span
pages.  Template
`breakBefore` siblings still do not move body content between page areas (they
only add pages); multi-column body flow is added in XFA-2f slice 2.

### XFA-2e — writer barcode / special UI marks (slice 5, 2026-11-30)

Commit `3437fa5`.  `xfa_marks` now owns the painter's QR/PDF417 glyph and
special-UI geometry; the writer appends the same ops after the text/borders.
The writer fixture emits 218 QR modules + 1,079 PDF417 dark modules (1,297
re-fill ops) and its text/rect DisplayList bbox multiset and 72 dpi raster are
identical to the renderer's page.  All six checkMark styles plus comboButton,
round check and choiceRow are covered; empty values and a box smaller than a
1 pt module warn without painting.  Image remains skipped (needs an Image
XObject/compression path).  Tests: content 416, write 150, CLI 53; default
`write` byte-identical; strict 13/35 and raster gate unchanged.

### XFA-2f — paragraph justification (slice 1, 2026-11-30)

Commit `e8ba0cb`.  `XfaTextRun` gains `word_spacing` (0 unless justified).
For a wrapped paragraph with `hAlign="justify"`, every non-last line gets
`(available - line_width) / ascii_spaces`; the last line stays left-aligned,
CJK/no-space and single-line/fixed-h runs stay at 0.  The painter slices the
encoded run at space codes and advances by `slice_width + word_spacing`; the
writer emits `[<hex> adj <hex> ...] TJ` with `adj = -word_spacing*1000/size`.
A 200 pt two-line fixture gives a first-line glyph span of 200.0 (<0.5 pt)
from both painter and writer, last line <199.5.  Tests: xfa 65, content 432,
write 151, CLI 53; strict 13/35 and raster gate unchanged.  Limits: only
ASCII spaces stretch (no NBSP/tab), no multi-column, fixed-h single-line text
still not wrapped.

### XFA-2f — multi-column body flow (slice 2, 2026-11-30)

Commit `54412b3` + docs `b846a5c`, merged into `deps/parity-audit`.
Independent rerun: xfa 68, content 432, write 151, CLI 53; gate 829/808/21/0.

A body subform with `layout="tb"` and
`columnCount > 1` fills column 1 top to bottom, then continues at the top of
the next column; only when every column is full does the body flow move to
the next page area (the existing page pagination).  Column rectangles start
at the contentArea's x, take `columnWidths` per column (whitespace-separated
measurements; `-1` shares the space left after fixed widths and gaps; a
missing or mismatched list splits the content width equally), and leave
`columnGaps` between boundaries (one value repeated, or one per boundary;
default 0).  A flow item's x is offset by its column and its default width
and wrapped-line width are the column width, so text wraps at the column
edge.  A single column (`columnCount <= 1`, or no column attributes) takes
the original code path unchanged.

Fixtures: 200x100 pt area, two 100 pt columns, ten 20 pt items lay out as
five items per column on one page (x = 0 and 100, y = 0..80); three 60 pt
columns with 10 pt gaps put fifteen items on page 1 and three on page 2, and
pageArea furniture repeats on both pages.  Default `write` output on
`PagePosition_any_rest.pdf` is byte-identical (sha256
`42780026...f9c444`) and `write --xfa-pages` still emits 5 pages reading
`First/Any/Any/Any/Last`.  Tests: xfa 68, content 434, write 151, CLI 53.
Strict 13-page baseline exit 0 (no page worse); 35-page mean unchanged at
0.00536136; raster gate 829 checked / 808 pass / 21 golden-only / 0 fail.

Limits (slice 2): columns apply to top-level tb flow items only (a
table/repeat/item was atomic and not split inside a column; slice 9 below
removes that limit); fixed-h wrapping is opt-in via `--xfa-wrap-fixed`; no
column balancing (columns fill in order rather than to equal height across
all columns); no scripts.

### XFA-2f — multi-column item splitting (slice 9, 2026-12-30)

The body multi-column flow now uses the same split rules as single-column
pagination: a table splits at row boundaries and a repeated instance splits
at its direct-child boundaries (including fixed-height children) when the
column runs out.  Pending repeats and fragments store the left edge of their
starting column, so a continuation in the next column keeps the instance's
offset relative to that column instead of repeating the first column's x;
columns fill before the flow moves to the next page.  Tests:
`table_splits_between_columns_at_row_boundaries` (ten 20pt rows split 5+5
across two columns), `repeated_instance_splits_between_columns_at_child_boundaries`
(one five-child instance splits 3+2), `repeated_instances_continue_in_the_next_column`
(three 40pt instances fill column 1 with two, the third starts column 2);
xfa 200 passed.  Single-column behaviour is unchanged by the shared rule.
Limits: splitting only at direct body/table/instance boundaries; inner
`walk_tb_columns` containers still place a non-fitting child atomically.

### XFA-2e — nested repeats and overflow leader rows (slice 10, 2026-12-30)

Nested repeated subforms bind through the parent instance's data scope and
lay out each child repeat against the parent instance node; a repeated
instance still splits only at its direct flow children (instance split test
`repeated_instance_splits_at_direct_child_boundaries`).  A table's
`<overflow leader="Name"/>` names a row subform: the leader row stays in the
first-page rows and is cloned and placed at the top of every continuation
fragment/column, reducing the remaining content height by its row height
(`table_repeats_its_overflow_leader_row_on_each_page`: header 20pt plus four
20pt rows on page 1, header plus the remaining four rows on page 2).
Tests: `nested_repeats_bind_each_parent_instance` (two outer instances with
two nested instances each bind a1/a2/b1/b2 at y 0/20/60/80);
`table_repeats_its_overflow_leader_row_on_each_page`; xfa 202 passed.
Limits: nested repeats stay atomic inside the parent instance; only a row
leader named among the table's own row subforms is resolved.

### XFA-2e — absolute repeated instance pagination (slice 11, 2026-12-31)

A repeated subform with an explicit `y` now paginates through the same
instance-by-instance path as flow repeats: `PendingRepeat`/`PendingFragment`
carry the instance's `y_offset`, so continuation pages/columns restart at
`area.y + y_offset` instead of the area top.  Individual instances whose
children carry an explicit `y` stay atomic as before.
Test `absolute_repeated_instances_paginate_and_keep_their_offset`: five 20pt
instances at y=10pt in a 100pt area place four on page 1 (y 10/30/50/70) and
the fifth at y=10 on page 2; xfa 202+ passed.

### XFA-2e — static table row pagination (slice 6, 2026-11-30)

Commit `9494131`.  A static table that does not fit the remaining body height
now splits at row boundaries: the current page keeps the rows that fit and the
rest continue at the top of the next page before any later body child.  Each
fragment recomputes row heights and cell borders, while the column widths from
the first fragment are kept for every fragment.  A row taller than a whole
page is placed alone with a warning and is never split.  Single-page layout
keeps the old all-or-nothing path, and multi-column flow still skips an
oversized table.  Fixtures: 10 x 20 pt rows in a 100 pt area -> 5 + 5 rows on
two pages; lead + 8 rows + tail -> 3 pages in body order.  Tests: xfa 71,
content 432, write 151, CLI 53; strict 13 unchanged, 35-page mean 0.00536136;
raster gate 829/808/21/0.

Limits: only a table that is a direct body child in single-column flow; no
header repeat, no nested-table split, no repeat-table split, and a table with
explicit y that does not fit moves whole to the next page.

### XFA-2f — fixed-height text wrapping (opt-in, 2026-11-30)

Commit `b8c38bd`.  A new `wrap_fixed` layout option (CLI `--xfa-wrap-fixed`)
lets draw and non-widget field text with an explicit `h` wrap like the
auto-height path: line step is `para lineHeight` or `font.size*1.2`, lines
that cross the box bottom are dropped, and the next sibling still advances by
the declared `h`.  The default is off and reproduces `5b33dab` byte-for-byte
(35 render PNGs, 35 text/layout dumps and four `write --xfa-pages` outputs).
With the flag on, Date_FormCale becomes 0.00188083 -> 0.00219350 (+0.00031,
its caption grows to four runs and shifts), while Test_DateField en_GB/en_US
and data_binding improve by 1.2e-5..2.1e-5.  Because of the Date_FormCale
regression the flag stays opt-in until substitute-font metric parity lands.
Tests: xfa 74, content 432, write 151, CLI 53; default gate 829/808/21/0.

Limits: only static draw/non-widget field text; `textEdit multiLine` keeps
its old path; lines above the box top (vAlign middle/bottom) are not clipped;
tables/repeat/columns/barcodes/justification are unchanged.

### XFA-2f — Myriad Pro / Minion Pro metric map, wrapping default on (2026-11-30)

Commits `a17643c` + `ef8e51c` + docs `02b5110`, merged into
`deps/parity-audit`.  Independent rerun: content 435, xfa 94, write 174,
CLI 53; 35-page mean 0.00524692; raster gate 829/808/21/0.  XFA names Myriad Pro /
Minion Pro but embeds nothing, and Chrome Sans measured
~10 % wider than the goldens.  pdfium's POSIX XFA font map
(`xfa/fgas/font/fgas_fontutils.cpp`) sends MyriadPro to Ubuntu Condensed, Droid
Sans Japanese and finally FreeSerif; the condensed slot is not reachable
through the installed variable Ubuntu face (only its default width is
exposed), so FreeSerif is the slot that exists here.  `xfa_typeface_alias` maps
Myriad Pro / Minion Pro (with or without the space or a `-Regular` suffix, any
case) to Liberation Serif, whose Times advances match: the Date_FormCale
caption "Date Field" at 10 pt is 41 px wide in the golden, 41 px with
Liberation Serif and 45 px with the previous Chrome Sans.  Every XFA corpus
page improves or stays equal.

| page | before | after |
|---|---|---|
| strict-13 mean | 0.00178900 | 0.00161651 |
| 35-page mean | 0.00536136 | 0.00524692 |
| Date_FormCale | 0.00188083 | 0.00184782 |
| Test_DateField en_US | 0.00215594 | 0.00185305 |
| Test_DateField en_GB | 0.00212076 | 0.00185533 |
| data_binding | 0.00153880 | 0.00143744 |

With the face no longer wide, the Date_FormCale regression that kept
`wrap_fixed` opt-in is gone, so fixed-h wrapping is now the default (CLI
opt-out `--xfa-no-wrap-fixed`, `XfaWriteOptions::wrap_fixed` default true).
Default rendering on all 35 pages is byte-identical with and without the
opt-out because every fixed-h line happens to fit.  A 16 pt label in a 12 pt
box exposed a drop-rule bug: the first line was discarded whenever the em box
exceeded the content rect, which erased Test_RadioButton's "Your gender:"
(+3.9e-4); only wrapped lines after the first are dropped now.  Default
`write --xfa-pages` bytes change on XFA documents (the embedded substitute
face and subset change); the four probed pages all differ.  Tests: xfa 94,
content 437, write 174, CLI 53; raster gate 829 checked / 808 pass / 21
golden-only / 0 fail.

Limits: only Myriad Pro / Minion Pro are mapped; other XFA typefaces keep the
old substitution.

### XFA-2f — fixed-h horizontal clipping (2026-11-30)

Commits `2a44a0c` + `ef3372f`, merged into `deps/parity-audit`
(independent rerun: xfa 100, content 435, write 182, CLI 53; gate
829/808/21/0).  `XfaTextRun.clip` is set only for a static fixed-height leaf
whose line overflows its box beyond the 0.2 em break tolerance; auto-height,
widget/caption values, choice lists, barcodes, tables, repeats, multicolumn,
justification and tab alignment are untouched.  `xfa_marks::text_clip_ops`
emits `re W n`; the painter wraps `draw_xfa_text` in `q … Q` and the writer
prefixes the same clip ops inside its text `q … Q`.  A 100 pt box with a
400 pt unbreakable token paints only inside `x = 38..138` in both paths;
all 35 XFA corpus `write --xfa-pages` outputs and page-1 renders stay
byte-identical to `9f010a6`.  Limits: the clip is the run's line box (font
size, not the full widget box), overflow is measured with `line_advance`
rather than glyph outlines, and a zero/negative width box clips to nothing;
with `wrap_fixed=true` (default) long tokens wrap and the clip path rarely
triggers.

### XFA-2e — repeated subform instance pagination (slice 7, 2026-11-30)

Commit `a8ef1ec`.  A top-level repeated subform in the body is no longer one
atomic item: instances are placed one by one, and when the next instance does
not fit the remaining content height it restarts at the top of the next page
(or column).  Instance geometry, x/width, pitch and datasets binding survive
the break; `occur` min padding instances paginate too.  A single instance
taller than the content area is placed alone with a warning and is never
split.  Nested repeat, explicitly positioned repeats and repeat inside a
table keep the old atomic path; the single-page layout is untouched.
Fixtures: three 40 pt instances in a 100 pt area -> 2 pages (2 + 1); lead +
three instances -> Lead/I1 on page 1; a 120 pt instance alone.  All 35 XFA
corpus `--xfa-pages` outputs stay byte-identical (61 pages), and the default
`write` is byte-identical on 836 corpus files (711 success, 125 same failure).
Tests: xfa 78, content 432, write 160, CLI 53; gate 829/808/21/0.

Limits: only top-level body repeats without an explicit y; nested repeats,
repeat-table rows and splitting inside a single instance are still atomic.

### XFA-2f — tab stops (slice 3, 2026-11-30)

Commit `e2ba14a`.  A `\t` in static text jumps to the next tab stop instead of
being a space: the default interval is 36 pt (0.5 in), a XFA `para`
`tabStops` list (alternating alignment word and measurement, with the compact
`36 72`/`36l` forms) takes precedence, then `tabDefault`.  The stop is the
first position strictly greater than the current pen.  Layout splits the line
into `(dx, segment)` entries on `XfaTextRun.tabs`; width/wrap/line height use
the tabbed advance, each wrapped line restarts at its own origin, and tab lines
stay left-aligned with no justification.  The painter draws each segment at
`origin_x + dx`; the writer emits one `Tm` per segment inside a single
BT/ET.  Geometries match: `A\tB` puts B at 36 pt, `A\t\tB` at 72 pt, a 70 pt
A jumps to 72, and painter/writer agree within 0.5 pt.  No-tab text keeps the
old single-segment path byte-for-byte.  Tests: xfa 85, content 433, write 173,
CLI 53; strict 13/35 and raster gate unchanged.

Limits: only `\t`; tabs do not participate in justification; a line
containing only tabs paints nothing.

### XFA-2f — tab stops: alignment (slice 4, 2026-11-30)

Commit `30c9dae` + docs `e99eb8b`, merged into `deps/parity-audit`.
Independent rerun: xfa 93, content 434, write 174, CLI 53; gate 829/808/21/0.

Each explicit `tabStops` entry keeps its alignment
(`left`/`right`/`center`/`decimal`, plus the `l`/`r`/`c`/`d` and trailing
`36ptl` spellings) and anchors the segment after the tab: left starts on the
stop, right ends on it, center straddles it, and decimal puts the first `.` on
it, falling back to right when the segment has no dot.  The decimal prefix is
measured without the dot, as in pdfium `cxfa_textlayout.cpp` DoTabstops.  A
segment wider than the gap is clamped to the current pen
(`left_ = min(fLeft, tab_width_)`), and the shifted pen is where the next tab
measures from.  Implicit stops from `tabDefault` stay left-aligned; line
breaking still uses the tabbed advance (pdfium `cfgas_rtfbreak.cpp`
AppendChar_Tab advances to the stop before DoTabstops shifts the piece), so
wrapping is unchanged.  Painter and writer only read `XfaTextRun.tabs` dx, so
they inherit the alignment; tests pin the written/painted right edge to the
stop within 0.5 pt.  No-tab text and default 36 pt tabs keep their previous
geometry and bytes (35 XFA corpus documents are byte-identical under
`--xfa-pages`).  Tests: xfa 93, content 434, write 174, CLI 53; strict 13/35
and raster gate unchanged.

Limits: decimal recognises only an ASCII `.`; a right/center piece wider than
the gap overlaps towards the pen rather than pushing the stop; implicit stops
cannot carry alignment; tabs still do not participate in justification.

### XFA-2e — repeated instance internal pagination (slice 8, 2026-11-30)

Commit `40561c0`.  A repeated instance that does not fit the remaining page is
now split at its direct child boundaries: the current page keeps the children
that fit and the remainder restarts at the top of the next page with the
instance's x/width and data scope preserved.  The split is triggered only
when the whole instance does not fit; an instance that fits keeps the old
path byte-for-byte.  Children that are tables/repeats/subforms stay atomic,
and an instance whose direct children carry explicit y is treated as
absolutely positioned and is never split.  Fixtures: two instances of five
30 pt fields in a 100 pt area -> 4 pages (3+3+3+1, second instance continues
across pages); a 50+50+10 instance -> 2 pages; a 30 pt lead + 80 pt table
keeps the table whole on page 2.  All 35 XFA corpus `write` and
`--xfa-pages` outputs are byte-identical to `c798fba`; tests xfa 97, content
435, write 174, CLI 53; strict 13 and 35-page mean 0.00524692 unchanged;
gate 829/808/21/0.

Limits: single-column body only; explicit-y children keep the instance
atomic; table/repeat/subform children are still not split recursively; the
probe-height limit for an unheighted instance whose only tall child is a
table is unchanged.

### XFA image — PNG normalisation (2026-12-02)

Painter and writer now decode with `png::Transformations::normalize_to_color8`
(EXPAND | STRIP_16) and match the decoder's output colour type: palettes
expand to RGB with tRNS as alpha, 1/2/4-bit samples expand to 8 bits, and
16-bit samples keep their high byte.  `torcular_xfa::image::png_dpi` reads
pHYs (pixels per metre, unit 1) so `aspect="actual"` honours a declared
density instead of the 96 dpi default.  Tests: xfa 120, content 453/455,
write 208/214, CLI 54; strict 13/35 and raster gate unchanged.

### XFA image — /XFAImages named images (2026-12-02)

XfaForm::from_document now walks the PDF `/Names /XFAImages` name tree
(Names arrays and Kids nodes, depth 8) into name -> container bytes,
applying stream filters and capping at 64 entries / 32 MiB per stream /
64 MiB total.  A template or form <image href> or usehref is looked up there
unless it starts with http:// or ftp://, mirroring XFA_LoadImageData
(cxfa_node.cpp:492-509) and CXFA_FFDoc::GetPDFNamedImage
(cxfa_ffdoc.cpp:291-330).  A hit becomes XfaImageSource::Inline with the
format sniffed from the bytes, so painter and writer need no provider; a miss
keeps Href for ImageProvider.  The walk only runs when the catalog has the
tree.  Tests: xfa 132, content 492, write 215 (1 ignored), CLI 54; strict 13
exit 0 and 35-page mean 0.00524692, raster gate 829/808/20/1/0.  The later
BMP/GIF/TIFF slice teaches the same sniffer those containers, so
named images of all five formats now reach the painter and writer.

### XFA image — BMP/GIF/TIFF (2026-12-02)

Painter and writer share `torcular_content::xfa_image_decode`, built on the
vendored image-rs codecs behind `image-bmp` / `image-gif` / `image-tiff`
(CLI: `image-formats`, all off by default).  BMP uses `image` 0.25.10's
`BmpDecoder` (the codec pdfium's `rust_bmp_ffi.rs` calls), GIF uses `gif`
0.14.2 (first frame, RGBA, transparency as alpha), TIFF uses `tiff` 0.11.3
with `deflate`, `fax`, `jpeg` and `lzw`.  Every container normalises to 8-bit
RGB or Gray: alpha becomes an 8-bit DeviceGray /SMask, 16-bit samples keep
their high byte, gray 1/2/4-bit expands to 8 bits, CMYK/CMYKA convert with
libtiff's floor arithmetic (the alpha sample is ignored, since libtiff only
installs CMYK put routines), YCbCr uses libtiff's fixed-point tables
(`TIFFYCbCrToRGBInit`); chroma-subsampled YCbCr strips and tiles are
expanded as MCU blocks with libtiff's chroma replication, including LZW,
PackBits and Deflate chunks (weezl/flate2); CIELab 8/16
converts with `TIFFCIELabToRGBInit` and
the WhitePoint tag, ICCLab uses the same tables with the ICC PCS
128/32768 offset (Adobe TIFF Technote 4; pdfium's libtiff RGBA path leaves
photometric 9 unsupported, so this deliberately goes past the oracle),
ITULAB 8/12-bit maps its unsigned samples through the Decode tag (RFC 2301
section 6.2.3, T.42 base defaults when absent) before the same Lab tables;
12-bit rows are unpacked MSB-first and honour FillOrder 1/2, bilevel
TransparencyMask (photometric 4, one 1-bit sample) decodes as black with
alpha = 255 where the mask bit is 0 (opaque) and 0 where it is 1 (transparent),
and palette TIFF expands through /ColorMap for 1/2/4/8-bit and 16-bit indices
(TIFF 6.0 permits 16; libtiff's RGBA path stops at 8).  `aspect="actual"` reads BMP pixels-per-metre and TIFF
XResolution/ResolutionUnit; GIF stays at 96 dpi.  The writer embeds a
FlateDecode image XObject and reuses the painter's decoded samples instead of
decoding twice.  Any decode error warns and skips the image.

The fork keeps `moxcms` (colour management) optional and off; see
`vendor/README.md` and `vendor/*/CHANGELOG.torcular.md`.  TIFF 0.11 dropped
RGB palette support even though `ColorType::Palette` remains public, so the
fork restores the `colortype()`/readout arms and maps a single-sample 1-bit
TransparencyMask to `ColorType::Gray(1)`; sub-byte samples arrive
bit-packed and the caller drops row padding.  Tests: content 511 with
features (decode + painter), write 218 with features (inline BMP, GIF+SMask,
palette TIFF), CLI 54; strict 13 exit 0 and 35-page mean 0.00524692, raster
gate 829/808/20/1/0 unchanged.  Limits: TIFF planar/predicted
chroma-subsampled YCbCr and rasters above 1 GiB (256 MiB on wasm) warn and
skip; multi-sample TransparencyMask is still rejected; multi-page TIFF and
animated GIF render the first frame, matching pdfium's frame-0 decode.

### Remaining XFA-2 backlog

- XFA-2f metric parity for the remaining XFA typefaces (Myriad/Minion mapped)
- XFA image coverage now spans painter and writer for JPEG/PNG/BMP/GIF/TIFF
  (see `xfa-image-writer-design.md`); PNG has no CMYK encoding and inline
  JPEG has no PDF colour space, so CMYK/YCCK JPEG and ICCBased conversion
  stay on the PDF image path (cpu.rs), not the XFA decoder.  Remaining TIFF:
  planar/predicted subsampled YCbCr and the 1 GiB native / 256 MiB wasm
  safety cap
- All XFA 1D barcode families listed in the XFA-2d backlog are now done,
  including non-interleaved Standard / Industrial / Matrix 2 of 5
  (`xfa_code2of5`, 2026-12-28; conventions and the Zint/BWIPP guard-width
  difference are documented in the module).

## P3-QA-1 — rotated pages in translate QA (P3, dispatched)

`--qa` skips `/Rotate != 0` pages (coordinate systems differ).  Map page-space
boxes/masks into device space with the viewport transform (including 90/180/270
rotation) instead of assuming a y-flip, and compare the two renders at the
same rotation.  Acceptance: a rotated fixture passes `--qa-strict` with the
same outside/IoU semantics; unrotated output is unchanged.

**Status — CLOSED (2026-11-28).**  Commits `04eb953` + `0c09999`, merged in
`b2cb830`.  Independent rerun on a corpus `/Rotate 90` page
(`tcpdf/example_060.pdf`): `--surgical --reflow --qa --qa-strict` exit 0,
**0 / 501832 px outside**, mean IoU 0.5974, coverage 1.0; unrotated numbers
unchanged.

`qa::pixel_span` now maps page-space boxes through `Viewport::transform()`
(made public) instead of assuming a y-flip, so the mask, allowed boxes,
outside count and IoU/coverage all live in device pixels at any `/Rotate`
0/90/180/270.  Only missing pages and render failures still go to
`qa.skipped`.

Evidence (72 dpi, debug, `--surgical --reflow --qa --qa-strict`):

- Fixture `rot{0,90,180,270}.pdf` (200 x 100 pt, two Helvetica lines,
  `page.set_rotation` in PyMuPDF): all exit 0, outside **0 / 20000 px**,
  mean IoU 0.8290, mean coverage 1.0, mask 5135 px, inside changed
  ~1700 px, `skipped=[]`.  `/Rotate` 90 and 270 render 100 x 200.
  Before this commit the same `rot90` run exited 1 with outside
  1758 / 20000 and coverage 0.0: `pixel_span` rejected rotation, but
  `Mask::add` discarded that `Err`, so the mask was silently empty.
- Unrotated `3bigpreview.pdf` p1 is unchanged against the parent
  (`bed430a`): half map mask 346341 px, 0 / 484704 outside, mean IoU
  0.868816, coverage 1.0; full map (`--font NotoSansCJK-Regular.otf`)
  mask 355877 px, 0 / 484704, 0.667545, 1.0.
- `cargo test -p torcular-cli`: 42 passed (12 in `qa`), including
  0/90/180/270 bbox spans, rotated mask placement and rotated outside
  counting.

Fixture recipe used for the numbers:

```python
import fitz
for rot in (0, 90, 180, 270):
    doc = fitz.open()
    page = doc.new_page(width=200, height=100)
    page.insert_text((20, 60), "Hello rotated page", fontname="helv", fontsize=12)
    page.insert_text((20, 80), "Second line of text", fontname="helv", fontsize=12)
    page.set_rotation(rot)
    doc.save(f"rot{rot}.pdf")
```

**Limits.**  QA still only compares pages that have at least one placement;
a rotated page with no translation is not re-measured.  The rotated
transform is the renderer's uniform-scale branch (fractional page edge
pixels are not re-derived), so mask edges at a fractional device boundary
follow what the renderer paints, not pdfium's bitmap rounding.

## P3-RENDER-1 — remaining render-reference polish (P3)

**Widget theme bevel (FORM-1) — CLOSED.**  Commit `32ecb39`, merged in
`9aa8a52`.  A widget without `/MK /BC` and with a Solid `/BS` now paints
pdfium's kBeveled frame (left/top 242, right/bottom 174, outer ring 174,
1 pt, straddling the widget edge).  `check_box_no_color` page MAE
0.000247 -> 0.000119 against live pdfium (golden 0.001348 -> 0.001280);
raster gate 829/808/21/0; content 395 passed.

Limitation: the local pdfium 8125 build falls back to a hairline grey frame
for this fixture (its widget has only `/Yes` and `/AS /Off`), while the
golden reflects the themed bevel; the implementation follows the pdfium
source and golden.  The outer ring uses 174 because it is outside the
242/174 instruction range.  The TRICKY-1 fixture is now a constructed
spec-built PDF (`crates/torcular-cli/tests/fixtures/tricky.pdf`), not a
waiting item.  See
`docs/notes/render-gaps.md`; these are known differences, not blockers.

## Exit rule

A P3 item is closed with a fixture, a command and a recorded number, like the
P0/P1/P2 registers.  Product claims must name the closed items and list the
open ones.
