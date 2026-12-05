# Shaped GID output — slice A (Latin ligatures)

Status: **implemented** on branch `gid-liga` (see the commit message for the
acceptance numbers).  Slice B (Arabic joining) and C (Indic reordering) are
still open.

Decision: implement true shaped GID output for the overlay path, starting with
Latin ligatures (fi/fl/ffi).  A is the first slice because it exercises the
same three missing pieces that Arabic/Indic need — arbitrary-GID subsetting,
cluster-to-Unicode ToUnicode, and shaped-advance TJ — without the RTL/bidi
gates that make B four to six times larger.  B (Arabic joining) and C (Indic
reordering) follow once A lands.

## Current gap

- shaping.rs measures shaped advances but discards glyph id, cluster,
  x_offset and y_offset.
- shape_one_to_one rejects any substitution or reordering, so shaped_show only
  handles Latin one-glyph-per-character runs.
- create_subset_font derives the subset from charmap chars; the subsetter
  GlyphRemapper itself already accepts arbitrary old gids.
- ToUnicode is built from BTreeMap<u16, char>; ISO 32000-1 9.10.3 allows a
  multi-code-unit destination, and both lopdf and torcular decode it.

## Slice A

Only the --font overlay path, and only when item.shaped is true
(--shaped-measure).  In-place and translate-dual/redraw stay untouched.

Guard (all must hold, otherwise fall back to the existing Tj):
- clusters strictly increasing over the glyph sequence (LTR, no reorder);
- exactly one glyph per cluster;
- x_offset == y_offset == 0 (TJ cannot express offsets);
- at least one glyph id differs from the cluster's cmap glyph (otherwise the
  existing 1:1 path is already correct);
- UTF-8 boundaries are valid.

APIs:
- shaping::shape_run(font_data, text) -> Option<ShapedRun> with glyph id,
  advance, offsets, cluster.
- shaping::cluster_texts(text, glyphs) -> Vec<String>.
- shaping::shape_ligature_run(font_data, text) -> Option<(ShapedRun, Vec<String>)>
  applying the guard.
- create_subset_font_with_glyphs(document, data, &BTreeMap<u16, String>, ...);
  the old create_subset_font becomes a thin wrapper building char -> string.
- to_unicode_cmap takes BTreeMap<u16, String> and writes all UTF-16 units.
- overlay_content_cjk emits shaped gids (Tj) or a TJ array from shaped
  advances; misses keep the old charmap bytes.

ToUnicode: one glyph maps to one cluster's text; a gid that would need two
different texts in different runs makes that run fall back to Tj (no ambiguous
CMap).  Flag-off and one-to-one runs must stay byte-identical.

## Acceptance

- fi with noto-serif-fi-liga-subset.otf + shaped=true: one glyph code and a
  ToUnicode entry mapping it to 0066 0069; text extraction returns fi.
- Painted width equals measure_shaped_text_width within 0.01 pt at 12 pt.
- shaped=false ligature output equals the old bytes; shaped=true one-to-one
  To AV output equals the T-TYPE-1b2 bytes.
- Arabic joining still declines (guard), no silent shaped output.
- CLI: translate a Latin ligature line with --shaped-measure; text extraction
  contains fi; --qa --qa-strict outside 0 on the synthetic line.
- 13/35 XFA baselines and raster gate 829/808/21/0 unchanged (flag default
  off); cargo test workspace.
