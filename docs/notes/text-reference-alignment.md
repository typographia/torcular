# Text extraction — reference alignment

> Status 2026-11-16.  Torcular's text page is compared against the three pinned
> references.  This note records what is aligned, what intentionally differs,
> and which gaps remain.

## Sources

| reference | implementation | used for |
|---|---|---|
| pdfium | `core/fpdftext/cpdf_textpage.cpp`, `core/fpdfapi/page/cpdf_textobject.cpp`, `core/fpdfapi/font/*` | default `--order pdfium` line order, text-object rects, per-character bboxes, hyphen/space rules, standard-14 and CID font selection |
| pdf.js | `src/core/evaluator.js` `getTextContent`, `src/core/fonts.js` | text semantics gate, whitespace normalization, standard-font metrics |
| pdfcraft | `crates/render/src/text/{text,layout,order,device}.rs` | glyph + `line_of` + `space_before` page model, segment/block/column reading order, dynamic word-gap threshold, tagged text filters |

## Feature matrix

| behavior | pdfium | pdf.js | pdfcraft | Torcular |
|---|---|---|---|---|
| text-object unit | one show op (`CPDF_TextObject`) | one `textContentItem` per font/transform | glyph list + content-order segments | `TextRun` + `show_object` |
| line break | row flush at `max(first,last glyph width)/2`; `EndHorizontalLine` on non-overlapping text-object rects (height > 4.5pt); asymmetric `+2T`/`-3T` candidates; rect containment suppression | `compareWithLastPosition`: advance thresholds against line height, `VERTICAL_SHIFT_RATIO` | segments on one baseline, sub/superscript handling, block/column order | pdfium rule in `--order pdfium`; tagged `/K` blocks in `--order structure` |
| line order | content-order rows, objects x-sorted | content order, chunk EOL | segments → blocks → columns (left column first) | `--order pdfium`: pdfium rows; `--order pdfcraft`: Flow segments/blocks/columns; `--order structure`: `/K` order |
| word gap | `GenerateSpace` between objects; `CalculateSpaceThreshold` for TJ adjustments inside one object | factors `0.102 / 0.03 / -0.2 / 0.6` of font size | typical letter gap + `0.15 * line height` | `--order pdfium`: both pdfium rules; `--order pdfcraft`: Flow gap rule; `--order structure`: pdfium rules |
| hyphen at EOL | soft hyphen (`kHyphen`): drop hyphen, continue | kept as text; no soft-hyphen join | kept as glyph text | pdfium mode: join; structure mode: join per block |
| standard 14 | bundled Foxit faces | standard-font data | hayro faces | bundled Foxit faces, selected even when system fonts exist |
| CJK substitute | `CIDSystemInfo /Ordering` → SimSun / MS Mincho / MingLiU / Batang | standard font maps / system faces | hayro face | same ordering map as pdfium |
| per-char bbox | `CPDF_Font::GetCharBBox` | font metrics (`glyph.width`, vmetric) | drawn glyph quad | sfnt via skrifa; bare CFF via Type 2 charstrings; Type3 `d1` bbox or CharProc path; Type1/other via 1 em outline; cached |
| tagged structure | `/StructTreeRoot` APIs, separate from text page | `getStructTree()` separate from `getTextContent` | `TextFilter` tags and `PageText` | `--order structure` walks `/K` + MCID; tree is page-local |
| chunk API | not exposed | `getTextContent().items` with `str`/`hasEOL`/style | `PageText` glyphs + `line_of`/`space_before` | `torcular text --chunks` emits pdf.js-style items |
| artifacts | not in text page (no MCID) | included in text content | optional `TextFilter` | excluded in structure mode |
| page model | chars + font/geometry tables | text items + styles | glyphs + `line_of` + `space_before` | `TextPage` lines/runs; structure blocks |

## Aligned in this pass

- Standard-14 names resolve through the bundled Foxit faces, matching pdfium's
  own standard-font substitute set, not the host's Liberation/system faces.
- Composite CJK fonts pick a face from `/CIDSystemInfo /Ordering`, matching
  pdfium's charset substitution.
- Per-character bands come from the font program; CFF/Type1/outline fallbacks
  have per-code caches, and whole-show bands are cached.
- The pdfium line rule uses `EndHorizontalLine` (non-overlapping text-object
  rects), the asymmetric `+2T`/`-3T` candidates and both containment
  directions (`re.Contains` and `re2.Contains`); vertical writing uses
  `EndVerticalLine` against the accumulated line rect.
- Duplicate show objects are skipped with pdfium's `IsSameAsPreTextObject`
  test (previous five text objects, rect intersection, font size, char
  sequence and endpoint position).
- Word spaces use pdfium's `GenerateSpace` between show objects and
  `CalculateSpaceThreshold` for TJ adjustments inside one show object; the
  pdf.js fake-space chunk rule is not mixed into the pdfium text page.
- `--order pdfcraft` ports Flow segment/block/column construction and its
  typical-gap + `0.15 * line height` word rule.  Ported pdfcraft tests cover
  interleaved two-column text, paragraph gaps within a column, full-width
  headings/footnotes, table rows, mixed-size form rows, distant footers /
  captions, subscripts, fake-bold / condensed OCR duplicates, tracking,
  ellipses, right-to-left logical order, whole-run redraw suppression and
  overprinted runs that must stay whole.
- `tools/pdfium-text-order.py` compares against pdfium's generated `\r\n`
  stream; `tools/text-corpus.py` compares normalized line text against pdf.js.

## Current results

```text
pdfium page-1 order gate: 95 checked / 95 exact / 0 order-only / 0 text-diff / 0 spacing-diff
pdfium full corpus:      274 checked / 233 exact / 0 order / 0 spacing / 41 text
pdfium vertical gate:    16 checked (5 with text) / 0 failures
pdf.js text gate:        100 docs / 95 pass / 0 fail / 5 skip
pdf.js full corpus:      274 pass / 0 fail / 126 skip
pdfcraft Flow tests:     21 synthetic cases match pdfcraft's expected text
workspace tests:         green
```

The embedded-font and standard-Helvetica two-object grids match pdfium
exactly at 6–24 pt.  A missing-glyph `/FontBBox` fallback can still widen a
text-object rect, but `EndHorizontalLine` now ends the line before the next
object even when the baseline jump is inside the `3T` window.

## Intentional differences / next work

- `--order pdfium` follows pdfium, not pdf.js and not pdfcraft's column
  heuristic.  `--order pdfcraft` ports pdfcraft's segment → block → column
  Flow order, including the run collision sweep, redraw fingerprints,
  simplified bidi pass, quarter-turn frames, quad-projected straight
  arbitrary-angle baselines and the `unrolled` curved-run pen.  The common
  horizontal, quarter-turn, straight angled and curved lines are aligned with
  pdfcraft's own two-column/full-width/table/overprint tests.  pdfcraft is a
  **behavioural** reference, not a normative one: it was produced by an AI
  agent and may contain fitted thresholds, so Flow constants are treated as
  compatibility values and never used to justify pdfium/pdf.js rules.
- pdf.js text **chunks** (`textContentItem` spans, `hasEOL`) are exposed by
  `torcular text --chunks`: runs are merged across show operators while the
  font/transform is unchanged, far gaps become standalone `" "` items, line
  breaks set `hasEOL` on the preceding chunk, strings are reordered by the
  pdf.js legacy bidi pass, `dir` follows its 30% rule, and each item carries
  `str`, `dir`, `width`, `height`, `transform`, `fontName`, `fontSize` and
  `hasEOL`.
  Vertical runs use the same pdf.js factors: the negative-space,
  tracking-space and space-in-flow windows are applied on the writing axis and
  `VERTICAL_SHIFT_RATIO` on the perpendicular axis, instead of an
  origin-to-advance tolerance.
  The default text output and pdf.js line-text gate are unchanged.
- pdf.js's fake-space rule inside a merged `textContentItem` is deliberately
  not used by `--order pdfium`; that mode splits runs at show operators and
  applies pdfium's `GenerateSpace`.  Layout text output still uses the
  pdf.js-style chunk join.
- A glyph missing from the selected substitute face is looked up in a
  per-script chain: SimSun then the bundled Noto Serif CJK for Han, Batang /
  Malgun Gothic then Noto Serif CJK for Hangul, and Arial/Liberation for
  Latin.  The bundled CJK face covers Hangul as well, so `/FontBBox` is only
  reached when bundled fonts are disabled and the host has no face.
- Type3 CharProc bboxes cover paths, `/Do` image/form boxes, nested text
  operators and nested Type3 resource fonts (depth-limited); the renderer
  still paints only path segments.
- Writing mode follows pdfium's two levels.  The page direction is
  `FindTextlineFlowOrientation` (integer point masks, the two-line-height
  short-axis rule and the 0.8 horizontal-fill rule); each show object then
  uses `GetTextObjectWritingMode` (a one-character object inherits the page
  direction, longer objects use the 0.0872 normalized-component threshold,
  and an undecidable object keeps the previous mode).
  `EndHorizontalLine` / `EndVerticalLine` run only in the matching mode, so
  a vertical font shown with a horizontal text matrix uses the horizontal
  line rule.
- `GenerateSpace` runs in every writing mode.  It projects the new object's
  position on the text matrix's x axis and uses the per-glyph vertical-origin
  shift (pdfium's `Item::origin_`, stored on the glyph record) to recover the
  text-object position, so a vertical font with a horizontal matrix gets the
  same word space as pdfium.  `tools/pdfium-vertical-order.py` still sees
  only one glyph per fixture; the multi-object line and gap cases are covered
  by synthetic Identity-V tests in `crates/torcular-layout/src/textpage.rs`.
- The text-object rect used for the page-direction mask, duplicate
  suppression and both `End*Line` tests is the glyph ink box from
  `GetCharBBox` (`show_ink_box`: sfnt bounds, bare-CFF charstrings, Type3
  `d1`/CharProc boxes, outline and substitute fallbacks), stored as page-space
  offsets on the glyph style.  Constructed Identity-V pages cover horizontal,
  rotated and mirrored text matrices (`tools/pdfium-writing-cases.py`).
- Full-corpus page-1 comparison: 274 non-empty pages, 233 exact, 0 order and
  0 spacing differences.  The 41 text differences are pdfium-side fallbacks
  (38 FRC encoding pages) and three pdfium text-page quirks; Torcular matches
  pdf.js on them.

## Text rasterisation

Fill-only text (render mode 0, no pattern, no Type3) hands the glyph to
FreeType instead of filling its outline:

- FT_Set_Transform carries the em -> device matrix only.  pdfium passes a
  null delta, so the bitmap always lands on the integer pixel grid; the
  fractional origin is encoded as the x_subpixel phase at composite time.
- The matrix is the em -> device transform conjugated with diag(1, -1)
  (negate the y column and the y scale) so a rotated glyph keeps its rotation
  while the rows blit top-down.  The other sign variants were rejected by
  measurement: only this conjugation reproduces pdfium for 0-270 degree text.
- The LCD bitmap is averaged per pixel and passed through pdfium's
  kTextGammaAdjust, then CalcAlpha/AlphaMerge as
  CFX_RenderDevice::DrawNormalTextHelper does.  For phase 1 the first column
  averages (r + g) / 3 and the rest (g + b + next r) / 3; phase 2 uses
  r / 3 and (prev g + prev b + r) / 3.  Runs clipped on the left start at the
  first visible column and use the neighbouring triplet.
- The page is mapped onto the requested bitmap:
  CPDF_Page::GetDisplayMatrixForRect builds
  [size_x / width, 0, 0, -size_y / height, 0, size_y], so a
  595.276 x 841.89 page rendered into 596 x 842 scales by 1.0012/1.0013.
  Using the float page size instead shifts every fractional edge and flips
  glyph origins next to the .5 rounding boundary (example_007 went from
  MAE 0.0200 to 0.0013 once this was fixed).

Verified against a live pdfium render (72 dpi, tools/oracle/pdfium-dump)
with constructed pages covering integer and fractional origins, text rise,
Tz/Tc/Tw, bold/italic/regular base-14 faces, zero font size and 0/90/180/270
degree matrices: every case is pixel-identical except for at most a handful
of edge pixels.  The tcpdf examples (007/010/017/020/061/063/064) agree to
MAE 0.0008-0.0050; their text bounding boxes agree to 0.0008.

The remaining engine-level gap is font substitution: an unembedded
GBK CID font (ch_1's STKaiti/SimSun) resolves to different CJK faces in the
two engines, so the glyph shapes cannot match.

## Font selection for unembedded faces

When the PDF has no font program, pdf.js decides the substitute in
`src/core/font_substitutions.js` and `Font` in `src/core/fonts.js`:

- The serif class is the descriptor's `/Flags` Serif bit (2).  Only when a
  descriptor exists does pdf.js also consult `getSerifFonts()`, after
  normalizing the base name through `getStdFontMap()` / `getNonStdFontMap()`.
  A missing descriptor counts as "simulated flags" and skips that name check.
- The monospace class is the `/Flags` FixedPitch bit (1).
- The generic is `monospace` / `serif` / `sans-serif`; known base-14 and
  common office names go through `substitutionMap`, whose `local()` list is
  the family order Torcular's candidate lists mirror.

The serif table contains only western families, so an unembedded CJK font is
never serif by name.  `ch_1.pdf` (STKaiti and SimSun, `/Flags 32`) therefore
renders in the generic sans-serif, and Torcular now follows it: the page
matches the pdf.js oracle to MAE 0.0029 instead of 0.0972.  The bundled Noto
Serif CJK face stays as the fallback for builds without a sans CJK font
(`TORCULAR_SYSTEM_FONTS=0`), which is why the golden gate still lists the
page as a reference difference.

## Embedded fonts: pdf.js's render oracle is not a reference

`tools/oracle/pdfjs-render.mjs` (pdfjs-dist + @napi-rs/canvas) cannot map
many of the corpus's embedded fonts.  `page.getOperatorList()` reports
23-53% of the glyphs with `isInFont: false` on ch_9_android,
en_14_foxit_products, en_fqa2, quick_start_guide, the zh_* pages and the
other Foxit marketing documents.  `isInFont` is `toFontChar.has(charcode)`
(`fonts.js:3609`), i.e. the font's glyph names resolving through AGL, so
those codes draw as .notdef rectangles (ASCII inspection confirms hollow
boxes where Torcular draws letters).

Measured over all 27 `fx/text` fixtures at 72 dpi: Torcular matches pdfium to
MAE 0.0000-0.0029 on every page, while pdf.js differs by 0.011-0.055 on 19 of
them, exactly the pages with high `isInFont: false` rates.  For embedded
fonts the reference is therefore pdfium (and the checked-in goldens), not the
pdf.js render oracle; pdf.js remains the reference for text extraction and
ordering, where its ToUnicode/CMap handling is correct.
