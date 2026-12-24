# Text order — pdfium visual vs tagged structure

> Status: 2026-11-16.  `torcular text` and `torcular search` expose both
> orders; `layout dump` still uses the paragraph/block model.

## PDF does not define a universal reading order

A PDF content stream has a **paint order**, not a semantic reading order.  The
only reading order the format itself declares is the logical structure tree of
a **tagged PDF** (`/StructTreeRoot`, `/K`, `/ParentTree`, MCID).  Untagged PDFs
have no reading order at all; every extractor applies a heuristic.

pdfium's `CPDF_TextPage` is one such heuristic:

- it walks page objects in content-stream order;
- it keeps text objects on one line while their loose boxes overlap and the
  baseline jump stays below roughly half a character;
- it inserts objects on a line by x position;
- it does **not** read `/StructTreeRoot` (there is no `CPDF_StructTree`
  reference under `core/fpdftext/`).

So “pdfium order” is a visual extraction order, not the PDF's declared
reading order.

## The two contracts

| mode | flag | meaning |
|---|---|---|
| visual | `--order pdfium` (default), `--order visual` | `CPDF_TextPage`-style content + geometry order |
| logical | `--order structure`, `--reading-order`, `--structure` | tagged PDF `/K` order joined through MCIDs; visual fallback when untagged |
| flow | `--order pdfcraft`, `--order flow` | pdfcraft's segment → block → column reading order |

`torcular text <file> [page] --order structure` and
`torcular search <file> query --order structure` use the logical mode.

### Visual mode

`crates/torcular-layout/src/textpage.rs` builds runs without constructing
`Block`s and groups runs by show operator (`Tj`/`TJ`/`'`/`"`).  The result is
a stable `TextPage { lines: Vec<TextLine> }` with text, bbox, baseline,
orientation and optional MCID.

Line construction follows pdfium's **two-level** model rather than a single
baseline tolerance:

1. `ProcessTextObject` flushes a visual row when the baseline jump exceeds
   `max(last_char_width, first_char_width) / 2` (pdfium's `threshold * 2`).
2. `ProcessInsertObject` first ends the line when the two text-object rects no
   longer overlap vertically (`EndHorizontalLine`); rects shorter than 4.5
   points are ignored there, matching pdfium.
3. Otherwise it only considers a newline above `+2T` or below `-3T`, where
   `T = row_threshold / 2`.
4. The newline is suppressed when either text-object rect contains the other
   object's position: `re.Contains(this_pos)` or the symmetric
   `re2.Contains(prev_pos)`.
5. Vertical writing uses pdfium's `EndVerticalLine`: the new object must
   overlap the **accumulated line rect** horizontally, not just the previous
   object.

The text-object rect is built from the union of **per-character `GetCharBBox`
values**, not a font-size coefficient.  The first/last widths for the row
threshold come from the actual endpoint glyph advances.

Word spaces between show objects follow pdfium's `GenerateSpace`: its
threshold comes from `normalize_threshold(max(last_width, this_width))`
scaled through the endpoint font sizes and the previous text matrix, and the
final test uses `this_width + last_width`.  Runs are split at every show
operator in this mode, so the gap between two show objects follows that rule.
A show object is skipped when one of the previous five show objects is its
duplicate under pdfium's `IsSameAsPreTextObject` rect/font-size/code/position
test; this runs before line grouping, so overlapping shadow and accessibility
copies do not double the text.

Inside one `TJ`, `ProcessTextObjectItems` has its own rule: a negative TJ
adjustment (a forward gap) at least as wide as `CalculateSpaceThreshold` for
the next code becomes a generated space.  The glyph records
`synthetic_space_before`, and the text page inserts the space without
materialising a glyph.  pdf.js's `0.102`/`0.6` fake-space chunk rule is not
applied to the pdfium text page.

### Flow mode

`--order pdfcraft` ports pdfcraft's Flow reading order
(`crates/render/src/text/layout.rs` at the pinned reference).  Glyphs form
segments on one baseline; touching same-baseline segments merge; segments
stack into blocks; blocks are ordered by the column heuristic (a column reads
on past a paragraph gap, a full-width line ends the columns above it, and a
shared first line reads as a table row).  Within a segment the glyphs are
placed left to right and word gaps use the line's typical letter gap plus
`0.15 * line height`, with CJK and tight-complex-script clusters exempt.
Colliding runs are kept whole (pdfcraft's union-find sweep), quarter-turned
text is arranged in its own upright frame, straight text at an arbitrary
angle is arranged along its own baseline, curves use the glyph quad rather
than its AABB, and a vertical font advances along its own down direction.  A right-to-left line is reordered with pdfcraft's simplified
bidi pass, so numbers and punctuation keep their logical order.  Repeated or slightly
shifted glyphs and whole repeated runs are dropped as redraws before segments
are built.  A curved run is unrolled along its changing baseline (pdfcraft's
`unrolled` pen), so a string set on an arc stays one line.  This mode is
optional; `--order pdfium` remains the default.  pdfcraft is a behavioural
reference only -- it was built by an AI agent and its thresholds may be
fitted to its fixtures -- so Flow constants are compatibility values, not
rules used to justify the pdfium or pdf.js behaviour.

### Structure mode

`crates/torcular-content/src/textpage.rs` walks `/StructTreeRoot` lazily for
one page (`structure::page_structure`).  The single-page loader
(`LazyDocument::page_document_with_structure`) reads the page's
`/StructParents` array and only the owning structure elements, their `/P`
ancestors and `/A` attribute dictionaries; it does not materialise the whole
tree.  On PDF32000 page 2 this is 905 objects / 41 MB instead of 100,857
objects / 139 MB.

Rules:

- Block-level elements (`P`, headings, `TD`/`TH`, `LI`, `Figure`, `Formula`,
  grouping elements such as `NonStruct`, ...) become one text block.
- Inline elements (`Span`, `Link`, ...) contribute their MCIDs to the enclosing
  block, so a link in a paragraph does not split the paragraph.
- `/ActualText` on a block element replaces its content.  Inline `/ActualText`
  is left to the glyph stream, which already carries the visible replacement.
- A textless `Figure` with `/Alt` contributes that description to the text
  page; a figure with visible text keeps its glyph text.
- Artifacts (content without MCIDs) are excluded, so page headers/footers do
  not enter the logical reading order.
- If the page has no usable structure, the visual order is returned.

### pdf.js chunks

`torcular text --chunks` emits pdf.js-style `textContentItem`s.  Runs merge
across show operators while the font and transform stay the same, are split
at line ends, and each item carries `str`, `dir`, `width`, `height`,
`transform`, `fontName`, `fontSize` and `hasEOL`.  A gap wider than
`0.6 * fontSize` flushes the chunk and emits a standalone `" "` item, a line
break sets `hasEOL` on the chunk before it, and the final chunk keeps
`hasEOL: false`, as pdf.js does.  The chunk string is reordered with pdf.js's
legacy bidi algorithm and `dir` follows its 30% paragraph-direction rule.  This is an output mode only; it does not
change the default line text or `layout dump`.

## Validation

`tools/pdfium-text-order.py` reconstructs pdfium's line stream from
`pdfium-dump`'s generated `\r\n` characters and compares it with
`torcular text --pages 1`.

On the pdfium corpus (page 1, whitespace-insensitive):

- 100-document pdf.js text gate: 95 pass, 0 fail, 5 skip; the full corpus
  gives 274 pass, 0 fail, 126 skip;
- pdfium line-order gate: 95 checked, 95 exact, 0 order-only, 0 text-diff,
  0 spacing-diff, 5 skipped.
- pdfium vertical gate (`tools/pdfium-vertical-order.py`): 16 `ch_7`
  fixtures checked, 5 with text, 0 failures; these are the Identity-V
  fixtures outside the main corpus prefix.  Like the main gate it runs with
  `TORCULAR_SYSTEM_FONTS=0`, so the bands come from bundled faces.  The five
  text fixtures hold one glyph each, so this gate covers vertical glyph bands
  only; multi-object vertical line and word-gap behavior is covered by
  synthetic Identity-V tests in `crates/torcular-layout/src/textpage.rs`.
- Constructed writing-mode gate (`tools/pdfium-writing-cases.py`): 14
  generated PDFs -- horizontal rows, Identity-V columns, rotated and mirrored
  text matrices, a double-scaled matrix, and a mixed page -- compared against
  pdfium-dump.  The generator rewrites the `ch_7_10` content stream, adds a
  standard Helvetica font to the same page, and lets mutool rebuild the xref.
- Both text gates print a skip breakdown.  The pdf.js gate's 126 full-corpus
  skips are 93 pages with no glyphs, 28 `fx/form` / `fx/js` fixtures where
  pdf.js returns no text items (Torcular sees a single space glyph), 4
  `Adobe.PubSec` documents classified `encryption-key-required`, and 1
  damaged encryption fixture.  The pdfium gate skips the same 5
  encryption/damaged files and counts 121 empty pages (93 without glyphs
  plus the 28 whitespace-only form pages).  Public-key documents report
  `unsupported security handler: Adobe.PubSec` without a recipient key; the
  gates keep symmetric `encryption-unsupported` failures and corrupt/rejected
  keys as failures, and only treat PubSec as a key-required skip when the
  reference readers also cannot open the fixture without a key.
- Full corpus (every fixture, page 1): 274 non-empty pages checked, 233
  exact, 0 order-only, 0 spacing differences, 41 text differences.  38 of the
  41 are the `FRC_8.2.4_part1` encoding fixtures where pdfium falls back to
  the raw char codes ("Foxit 5HDGHU or Foxit\x033KDQWRP3"), while Torcular
  decodes the same font through its encoding and returns the real text; the
  other three are pdfium text-page quirks (a duplicated-character drop in
  `transformation.pdf`, a lost "S" in `4_39.pdf`, and a 153pt watermark
  joined to a 16pt page number in `1_10_watermark.pdf`).  None of them is an
  order or spacing difference.
- A line break at a hyphen is emitted as a soft hyphen: the hyphen is dropped
  and the next alphanumeric line joins the current one, as pdfium's
  `kHyphen` path does.
- The two-level order was also checked against generated two-object PDFs with
  an embedded TrueType font at 6, 12, 18, 20 and 24 pt, with uniform and mixed
  (wide/narrow) character widths: every generated row/line case matches
  pdfium exactly.  The same grid with the standard Helvetica name matches too,
  because standard-14 names now resolve to the bundled Foxit faces pdfium
  uses, not the host's system fonts.

## Known gaps

- The per-character bbox source is the font program: skrifa for sfnt and
  Type 2 charstring execution for bare-CFF substitutes, cached per character.
  Standard-14 names select the bundled Foxit faces (pdfium's own substitute
  set), and composite CJK fonts select SimSun / MS Mincho / MingLiU / Batang
  from `/CIDSystemInfo /Ordering` like pdfium's charset substitution.
  Per-code bands and whole-show bands are cached as well, because the same
  codes and strings repeat across a page.
  A glyph missing from the substitute face still falls back to `/FontBBox`;
  the vertical-rect line rule keeps such a show object from over-merging its
  neighbours even when that fallback is wider than the face's own band.
- Type1 and other fonts without a direct table bbox fall back to the outline
  bounds at 1 em, cached per character.  Type3 uses a valid `d1` bbox first,
  transformed by the font matrix like `CPDF_Type3Char::Transform`; without a
  `d1` bbox it uses the CharProc path bounds, `/Do` image/form boxes and text
  operators inside the CharProc, applying each `cm` when the path point is
  recorded.  A character missing from the selected substitute is looked up in
  the environment/bundled fallback faces by script; `/FontBBox` remains the
  last resort.
- Block-level `/ActualText` is emitted as one text line; line breaks inside the
  replacement string are preserved by the CLI, not by a structure element's
  original layout.
- Structure mode is page-local by design; content marked only as an artifact
  is intentionally excluded, so page headers/footers do not appear.
