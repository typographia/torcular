# XFA multi-page writer design (XFA-2e slice 3)

Decision: **A. vector replay**, not DisplayList-to-PDF (B) and not raster pages
(C).  B has no PDF content product (painter emits DisplayList/bitmaps), C
loses selectable text/search and needs a new image XObject/compression path.

## Slice 1 scope

Input: a dynamic-XFA placeholder PDF with one PDF page and N logical pages.
Output: N real PDF pages, each with vector text and rectangle/border marks.

- Page 1: body flow + its pageArea furniture, existing /Annots and fields.
- Pages 2..N: selected pageArea's own draw/field children; no annotations.
- Body is not paginated past page 1 (layout does not do it yet).
- Slice 1 skipped barcode/image/special UI marks (all but images are
  implemented now; see "Writer marks" below).
- Default flatten: remove /NeedsRendering and /AcroForm/XFA; keep /Annots,
  /Fields, /DR, /DA.  --keep-xfa keeps the packet with a warning that an XFA
  viewer may re-layout the page tree.

## APIs

- torcular_content::xfa_page::layout_xfa_page_items(...) -> Option<XfaLayoutPage>
  returns the layout IR (currently only XfaPageRender is public) with
  warnings, for page 1..N.
- torcular_content::xfa_page::xfa_substitute_face(search, spec) exposes the
  same substitute face the painter resolves.
- torcular_write::xfa_pages::write_xfa_pages(input, search, options) returns
  bytes + report.  It clones/inserts pages, subsets fonts per page and emits
  content streams.
- CLI: torcular write <in> <out> --xfa-pages [--keep-xfa]; default write
  output is byte-identical.

## Page tree / resources

- Guard: one PDF page, parent /Kids present, layout medium equals MediaBox,
  rotate 0, user unit 1; otherwise NotImplemented/Edit.
- Page 1: keep the page object, replace /Contents with an empty stream (the
  XFA placeholder content is not painted), keep annotations.
- Pages 2..N: new Page dicts with MediaBox/CropBox/Rotate/UserUnit copied,
  Parent the same /Pages, empty Resources/Contents; insert after the previous
  page and bump /Count.
- Per-page /Font resources XF0...; one subset per face/weight/style; no
  XObjects in slice 1.
- create_subset_font currently hard-codes face 0; add a face_index argument
  before using non-zero substitute faces.

## Text emission

- Use XfaTextRun origin_x, font.size, color, text; NOT baseline.  Recompute
  baseline with the painter formula: span = ascent - descent; draw runs use
  ascent/span, fields use ascent; baseline = rect.top - ascent * size.
- Per page: collect runs per face, subset once, add /Font resource, emit
  q / rg / BT / name size Tf / 1 0 0 1 x baseline Tm / <gid> Tj / ET / Q.
  A run with a missing glyph is skipped with a warning (no split fallback).
- Border: fill with the existing fill/stroke/band string builders (extract
  them to a shared pub(crate) module so painter and writer use one copy).
- Slice 1 skipped barcode/checkMark/combo/round UI with a warning.  Those
  marks and the QR/PDF417 grids are written now (see "Writer marks");
  images are still a warning + skip.

## Acceptance

- PagePosition_any_rest.pdf -> write --xfa-pages output has 5 pages; text
  page 1..5 = First(+body)/Any/Any/Any/Last, no "Please wait".
- Render each output page at 72 dpi: page 2-4 MAE ~0.00403, page 5 ~0.01464;
  page 1 with furniture ~0.00540 (documented, not the 0.00406 body-only
  number).
- Strict 13 unchanged/better; full raster gate 829/808/21/0.
- Default write byte-identical; new unit tests cover page count, text, font
  subset, flatten, and the no-parent/rotate guards.

## Body pagination (slice 4)

`torcular_xfa::layout::layout_pages(_with_options)` walks the body once and
partitions its top-level children at page boundaries: a child that does not
fit the page's contentArea is re-laid at the top of the next page.  Items are
never split.  Page selection is unchanged (first / any / rest / last); body
overflow past the template page count reuses rest, then any, then last, and
warns.  Each page holds its pageArea furniture plus the body children assigned
to it, and the writer writes one PDF page per layout page.
`layout_xfa_page_items` remains the single-page entry point.

Limits: tb bodies only; a table/row body and a single item taller than a page
are not split.  Template breakBefore siblings and multi-column flow are still
unchanged backlog.

## Writer marks (barcode + special UI)

The mark builders moved out of the painter into
`torcular_content::xfa_marks`, so the painter and `write_page` emit one
copy of each operator:

- `border_ops`: widget fill plus Solid/Lowered/Raised/Etched/Engraved edges.
- `special_ui_ops`: `checkMark:<shape>` (check/cross/circle/diamond/square/
  star, bare `checkMark` = cross), `comboButton`, `checkButton:round`,
  `choiceRow` (fill only).  The sign box deflation, 1 pt cross, combo 9 pt
  button and arrow polygon follow the cited CXFA/CFWL rules.
- `barcode_ops`: QR (qrcodegen) and PDF417 (`xfa_pdf417`) use an integer
  point module, one-module quiet zone and integer centring, matching
  BC_TwoDimWriter/BC_PDF417Writer.  An empty value stays silent (the layout
  already warns); an encoder rejection or a field too small for a one-point
  module returns a warning instead of panicking.

`write_page` appends them in item order, so the written page's DisplayList
equals the painter's.  Images still warn and are skipped: they need an Image
XObject/compression path.  Parity tests compare Path bboxes and a 72 dpi
raster (writer raster == painter raster) for a QR+PDF417+check-box fixture,
and cover the empty/tiny-box warnings.

## Later

Multi-column flow, image XObjects, outlines/page labels, synthetic
bold/italic, face_index subsets.
