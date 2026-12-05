# Text layer: item model

> 2026-11-25.  Glyphs carry the full text rendering matrix, but line/run
> grouping quantises orientation to 0/90/180/270.  The item model keeps the
> matrix per shaped slice and exposes it to translation/OCR layout tools.

## Shape

torcular_layout.TextItem:

- text, font, font_size
- origin, advance in PDF points
- matrix [a b c d e f] in points; e/f = origin
- angle_deg = atan2(b, a), continuous (slanted/sheared text keeps b/c)
- dir, bidi_level, vertical
- text_object, show_object, mcid
- glyph_start, glyph_len, eol

LayoutPage.text_items() builds items from runs, but with pdf.js text-chunk
semantics rather than pdfium's text-page grouping (see below).  TextItemLine
adds item indices, ordered `spans` `(item, start, end)` over `text`,
line text, origin/advance, angle, vertical, rtl and per-character levels
(one resolved UAX#9 level per character of `text`).  A mixed-direction item
is split at bidi boundaries; the same item index can occur in several spans.

## Item boundaries

pdf.js starts a new text item only on a style change, a marked-content
boundary, a line break, or a large position jump; consecutive `Tj`/`TJ`
operators in the same style stay one item, and bidi direction is a property of
the chunk rather than a boundary.  `text_items()` therefore rebuilds runs
with:

- **no split on the show object** (pdfium groups per `CPDF_TextObject`, which
  turned `Outline` into `O` + `utline`);
- **no split on the per-glyph bidi direction** (the space between two RTL
  words is neutral/LTR, so a dir split broke every Persian line into words);
- a split on font, size, writing mode, orientation and marked-content id;
- **a split at every marked-content boundary**: the interpreter bumps a
  monotonic epoch on each `BMC`/`BDC`/`EMC`, so two `/OC` BDC sections
  without an MCID are still separate chunks (`octest.pdf`: `Hello` +
  `OC Test`, not one merged item);
- the positional line-break rule below.

Item text is then emitted in logical order.  The item direction follows UAX#9
P3 (first strong character); pdf.js's legacy `bidi(text, -1)` instead switches
to RTL when at least 30% of the characters are RTL (or the string has at most
four characters), so `dir` can differ on short mixed strings.  The painted
glyph order is visual, so RTL chunks are reordered with the same UAX#9 path as
the line text (`logical_line_text`).

## Formal tool

torcular layout items FILE [PAGE] emits schema torcular.layout-items.v4
(`levels` is per character and `spans` splits a mixed-direction item at bidi
boundaries, carrying its own origin/advance for the selection layer):
page box, items (all fields above) and lines.  tools/layout-items-diff.py
matches it against pdf.js items by text + origin; tools/layout-items-corpus.py
runs C1/C2 in parallel.  pdfjs-dump.mjs also emits the page annotation
rectangles so annotation-appearance items can be excluded.

The wasm `page_text_items` attaches the line's ordered spans to each source
item.  `text-layer.js` flattens them, sorts each line by `spanStart`, and
renders one absolutely-positioned DOM span per bidi span; copy uses the
line's `lineText`, so mixed-direction lines keep the logical order.

## Gap windows

The jump between the next glyph origin and the previous glyph's pen position is
classified with pdf.js `compareWithLastPosition` / `addFakeSpaces` factors of
the text-state font size, in points:

| constant | value | effect |
|---|---|---|
| `NOT_A_SPACE_FACTOR` | 0.03 | a pending whitespace this close is dropped; stay in the chunk |
| `TRACKING_SPACE_FACTOR` | 0.102 | thin gap with a pending whitespace: flush so the space keeps its own span |
| `SPACE_IN_FLOW_MIN/MAX` | 0.102 / 0.6 | join the chunk and insert one space |
| `NEGATIVE_SPACE_FACTOR` | -0.2 | backwards move flushes the chunk |
| `VERTICAL_SHIFT_RATIO` | 0.25 | cross-baseline move flushes the chunk |

The comparison stays in f64 points.  `0.6 * 12 == 7.199999999999999` in
IEEE-754, so a 7.2 pt gap is already outside the window and starts a new
chunk, exactly as in pdf.js; integer micro-point rounding used to turn that
into `<=` and merged `example_045.pdf`'s dotted leader with its page
number.

Each comparison also uses the **current glyph's own transform** and the
previous glyph's transform (pdf.js `compareWithLastPosition` /
`applyInverseRotation`, evaluator.js:2755-2810): axis-aligned glyphs keep the
plain device delta (0/90/180/270 cases swap or negate), and any other matrix —
text on an arch, per-glyph shear — is projected back onto the glyph's writing
axes before the advance is measured.  The arithmetic stays in micro-points and
divides once at the end, so the 0.6 em boundary keeps 7.2 pt exact.

## EOL

One positional rule (`text_line_break`) decides both run splits and
`TextItem::eol`: a line ends when the writing mode changes, the writing axis
turns by more than 5 degrees, or the next origin sits more than half an em off
the previous baseline.  It looks at painted positions, so an identity `Tm`
followed by a `Td` back to the same baseline does not end a line — the old
operator-time flag did, and split `O` + `utline` on those pages.

`text_item_lines()` splits on `eol`; the column gap is disabled by default
(`TORCULAR_ITEM_LINE_GAP` unset = infinity).

## Corpus check (page 1, tol 0.05)

| set | checked | ok | items tor/pdf.js | matched | only tor/pdf.js | EOL diff | max distance |
|---|---|---|---|---|---|---|---|
| C1, encrypted skipped | 400 | 375 | 3276 / 3276 | 3273 | 3 / 3 | 424 | 7.82e-5 pt |
| C2, encrypted skipped | 836 | 809 | 9864 / 9860 | 9816 | 48 / 44 | 1058 | 7.82e-5 pt |

Before the item-chunking, bidi and gap-window work C2 had 10638 / 9860
items, 9461 matched and 1177 / 399 unmatched; most of that was item
segmentation, not geometry.  Matched item origins agree to 7.8e-5 pt.  The remaining unmatched
items are concentrated in three files: `example_055.pdf` (the page draws raw
WinAnsi control codes; pdf.js maps them differently), `example_045.pdf` (page
number digits plus duplicate dot runs) and `example_018.pdf` (mixed RTL
residual).  EOL differences are overwhelmingly torcular-only with the next
item on a different baseline; they mean pdf.js did not set `hasEOL` at those
line ends, not that our EOL rule fired inside a line.

## Threshold experiment

On test-corpus/10228056.pdf page 1:

| path | lines |
|---|---|
| current text (pdfium order) | 102 |
| current layout dump lines | 110 |
| item lines, EOL only (default) | 110 |
| text --order item | 110 |
| pdf.js hasEOL items | 109 |

Three earlier gap values (1.5/3.4) are not used: the 3.4 value was a fitted
coefficient.  EOL-only is the rule-based result and is already within one line
of pdf.js on this page.

## Parser bug exposed by the comparison (fixed)

FRC_4.5.3_DeviceGray_g.pdf has a valid content stream with CRLF line endings
and no /Length entry (6 0 obj << >> stream ... endstream).  torcular extracted
0 glyphs, mutool clean -d extracts 22 and pdf.js reports one item.  The cause
was the lopdf stream parser: with no /Length it returned an empty stream
instead of recovering the payload.

Fix: when /Length is missing, recover through the same single EOL-framed
`endstream` + `endobj` fence used for a wrong /Length (ISO 32000-1 7.3.8.2
makes /Length required, so this is bounded recovery, not an arbitrary scan).
When no unambiguous fence exists the empty-stream fallback is kept.  Regression
test: `stream_without_length_recovers_from_endstream_fence` (lopdf fork
`0e69145`, synced to vendor/lopdf).

After the fix the C1/C2 item counts move as follows (encrypted skipped):

| set | items tor/pdf.js | matched | only tor/pdf.js |
|---|---|---|---|
| C1 before | 3420 / 3276 | 3155 | 265 / 121 |
| C1 after | 3441 / 3276 | 3176 | 265 / 100 |
| C2 before | 10609 / 9860 | 9436 | 1173 / 424 |
| C2 after | 10638 / 9860 | 9461 | 1177 / 399 |

25 previously missing pdf.js items now match; matched origins stay within
7.82e-5 pt and the EOL classification is unchanged.  The gold raster gate is
unchanged at 829 checked / 808 pass / 21 golden-only / 0 fail, and T2 stays at
0 fail (836 checked, 493 pass, 342 skip, 1 known).

## Undefined simple-font codes

When a simple font's base encoding is known (WinAnsi/Standard/MacRoman) and
does not name a code, the code has no character (ISO 32000-1 9.6.6.2 and
Annex D), so `decode_text` returns empty text instead of the raw code point.
pdfium's text page drops these glyphs (`example_055.pdf` page 1 has no text
between y=652 and y=745, where the page paints bytes 0x00-0x1F) and pdf.js
invents fallback characters; the spec has neither.  Without a known base
encoding the code point remains the only information and is kept.

The glyph itself is **not** dropped: it stays in the table as an
advance-only entry (empty text, `GlyphFlags::unicode_map_error`), so a
translation's slot width still covers the painted cell.  `example_055.pdf`
page 1 keeps 32 such glyphs (`LayoutPage::empty_text_id` shares one empty
string entry).

## Remaining work

1. Whitespace glyphs painted at a far-away position (a degenerate
   `[0 0 0 1 0 0]` text matrix puts a space glyph at `x = 0` between `>>` and
   `endobj`, `FRC_33/34/37_8.2.2`).  pdf.js keeps a page-global
   "last two characters" state (`saveLastChar`), so the skipped whitespace
   still produces a space (`>> endobj`); Torcular's per-run `ws_before`
   cannot see a glyph the interpreter dropped.  A faithful fix means porting
   the global `saveLastChar`/reset state, not a local threshold.

The viewer/selection layer has consumed `page_text_items` / item lines since
2026-11-27 (`text-layer.js` groups by line/column).  The default CLI `text`
path stays run-based to hold the T2 baseline; that is a deliberate interface
choice, not remaining work.

Annotation-appearance items no longer show up in the unmatched set: the
remaining pdf.js-only items are ordinary text differences (CJK, TJ scaling,
bookmarks), so no annotation filter is needed.
