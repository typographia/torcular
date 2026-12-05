# Text loss and layout-preserving translation

> 2026-11-26.  Why glyphs disappear before the layout layer, which losses
> matter for a translation that keeps the page's relative layout, and what
> the pipeline must guarantee.

## Pipeline

```
file bytes -> lopdf streams -> ContentInterpreter (glyph emission gate)
           -> LayoutPage glyph table + display list
           -> runs / lines / text_items (torcular-layout)
           -> DocIr SourceWord/SourceGlyph slots (doc_ir.rs)
           -> writer: verbatim glyph replay or reflow into the slots
```

Translation never sees the page again: it sees item/word slots.  A glyph that
the interpreter drops is invisible to MT *and* removes its advance from the
slot width, so the target text is fitted into a narrower box than the source
ink actually occupied.

## Where text disappears (all measured on C1/C2)

| # | gate | mechanism | example | translation impact |
|---|---|---|---|---|
| 1 | stream parse | declared `/Length` too long, space instead of EOL, missing separator, second stray fence | `bug_601362`, `form_object_with_text` (fixed `cd4bf76`) | page-level: nothing to translate, layout stays |
| 2 | stream parse | `/Contents` is a direct stream object; `direct_value` has no stream rule | `pixel/direct_content_stream` | page-level loss |
| 3 | decode | known base encoding has no entry -> no Unicode | `example_055` draws 0x00-0x1F | 23 glyphs vanish although the cells are inked |
| 4 | emission | `visible = effective_size >= 0.02 && !is_ignorable && type3_depth == 0` | `font_size_zero` (matches pdfium), Type3 CharProcs | zero-size: advance 0, no budget loss; Type3: not page text |
| 5 | grouping | whitespace glyph with a degenerate `[0 0 0 1 0 0]` matrix never reaches the table | `FRC_33/34/37` `>> endobj` | word boundary lost -> MT sees one token |

Evidence for #3: `example_055.pdf` page 1 has **378 glyphs and 0 empty-text
glyphs** after the "undefined code has no character" change; the ink is still
painted by the 23 cells.  The characters are gone, but so are the advances.

`is_ignorable()` conflates three different things: format marks (zero-width,
safe to drop), genuinely empty text (nothing to translate, still inked), and
unmapped codes (opaque token).  For translation the last two must survive as
**advance-only glyphs**, or at least as counted layout budget.

## Why each loss costs layout fidelity

- **Width budget**: `TextItem.advance` and `SourceWord.width_pt` are the box a
  translated word must fit.  Dropping interior glyphs usually still leaves the
  next origin correct, but trailing unmapped glyphs shorten the item and the
  translator over-shrinks the target.
- **Word segmentation**: MT quality depends on spaces; a lost whitespace glues
  two tokens (`>>endobj` instead of `>> endobj`).
- **Opaque runs**: an unmapped glyph (bullets from a symbol font without
  ToUnicode, CJK in a broken subset) cannot be translated, but it must keep its
  advance so the translated words around it stay at their original x.
- **Page-level loss**: a page can still render (paths/images) while every text
  item is missing; the target page keeps the source language or goes blank.

## Invariants the item layer should hold

1. **Coverage**: every inked pixel is an image, a path, or a glyph in the table.
   A page with paint but zero items is a hard failure (T2 now catches the
   text-side version through `lost text`; T5 needs the raster version).
2. **Geometry is independent of text**: advances and boxes come from the font
   metrics, never from decoded string length.  Empty text must not change any
   position.
3. **Opaque carry**: unmapped glyphs stay in the table with their real advance
   and `GlyphFlags::unicode_map_error`; MT treats them as atomic tokens.
4. **Item budget**: `TextItem.advance` covers *all* its glyphs, including
   unmapped and trailing ones — not "last origin minus first origin".
5. **Content-independent grouping**: run/line/EOL/space decisions use positions
   only (no text content, no non-empty-string filters).
6. **Word boundaries survive**: the pdf.js `saveLastChar` page-global state is
   needed for spaces whose glyph itself is dropped (degenerate matrix).

## Assets already in place

- `GlyphFlags::FLAG_UNICODE_MAP_ERROR` exists and is serialized but is **never
  set** — it was designed for exactly this case.
- `TextItem` carries `glyph_start/glyph_len`, the full `[a b c d e f]` matrix
  and the advance; `DocIr` carries per-glyph `x_pt/y_pt/advance_pt` and
  per-word slot `x_pt/width_pt` — enough to place a reflowed translation.
- T2's lost-text rule fails a page whose glyph table is empty while the
  reference has text.

## Change plan (priority order)

- **P0 (done, 2026-11-26)** — decode returns `DecodedText::Unmapped` for a
  known-base-encoding miss; the emission gate keeps the glyph, sets
  `unicode_map_error` and contributes no character.  `example_055.pdf` page 1
  went from 378 to **410 glyphs (32 advance-only)**: every inked cell now has a
  slot.  The item layer sums `run.advance` over every glyph, so the opaque
  entries are inside the item budget; C2 items 9864 -> 9867 (pdf.js 9860),
  matched 9816 -> 9819, and T2 is unchanged (C2 495 pass / 0 fail / 341 skip).
- **P0 (done)** — the empty text id is shared per page
  (`LayoutPage::empty_text_id`), so no per-glyph allocation.
- **P1 (done, 2026-11-26)** — page-global `saveLastChar`: a whitespace glyph
  the size gate drops sets `pending_space` on the interpreter and the next
  emitted glyph carries `FLAG_SYNTHETIC_SPACE_BEFORE`; `build_runs` now honours
  the flag in both groupings.  `FRC_33/34/37_8.2.2` read `>> endobj`, and C2
  matched 9819 -> 9820, only 48/41 -> 47/40.
- **P1 (already satisfied)** — DocIr keeps advance-only glyphs: `SourceGlyph`
  text may be empty while carrying `advance_pt`, and `SourceWord.width_pt`
  comes from `run.advance_pt` (the glyph-advance sum), so an opaque glyph is
  inside the word slot.
- **P2 (partial, 2026-11-26)** — `tools/layout-items-corpus.py` now reports
  `lost_pages` (reference has items, Torcular has none) and exits 1 on any;
  this is the grouping-level completeness check.  A raster ink-vs-item-box
  coverage check still needs a defined tolerance (P2 open).
- **P2 (open)** — parser: direct stream objects as `/Contents` values.

## What NOT to change

- Zero-size text (`/F1 0 Tf`) stays dropped: pdfium extracts no glyphs, and a
  zero advance cannot shift anything.
- Invisible render mode 3 (OCR) must stay in the text layer: it has normal
  metrics and is the only text on scanned pages; do not let a "visible only"
  filter creep in.
- Type3 CharProc text is glyph outline construction, not page text.
