# Table cell grid (SLANet-plus) in the dual translation

Status: implemented on translate-m4 (opt-in via `--cell-grid`).

## Why

The line-anchored emission already reproduces single-line table cells
exactly: a row's runs split at ≥ 2 em gaps into per-cell segments, and each
segment re-emits at its own x with a width normalisation.  What it cannot
do is a MULTI-LINE cell: each visual line of the cell was translated on its
own, so a provider that changes length breaks the cell apart.

The cell grid adds exactly that missing unit: a table cell's runs across
all its visual lines become ONE translatable text, re-flowed inside the
cell box.  Everything else keeps the original per-line treatment.

## Pipeline (engine stays ONNX-free)

```
torcular tables FILE --json         # engine table signal (line-anchored paragraphs)
        │  boxes in PDF points
        ▼
tools/slanet-cells.py               # renders each box, runs SLANet-plus,
        │  torcular-cell-grid-v1    # emits per-cell boxes
        ▼
torcular translate-dual IN OUT --font F --cell-grid grid.json
```

The tool is deliberately outside the Rust build (python + onnxruntime):
the engine reads a deterministic JSON and never runs a model itself.

### `torcular tables` (new)

Interprets every page, builds the semantic paragraphs and prints the
line-anchored row-like ones (≥ 2 source lines) with their regions:

```
page 7: box [59.96,595.65,552.06,681.55] lines 9 rows 8 sample "# of TokensModel Creator …"
```

`--json` emits `{"format":"torcular-tables-v1","pages":[{"page":N,"tables":[…]}]}`.

### `tools/slanet-cells.py`

- Candidate source: `torcular tables` by default (`--detect pymupdf` switches
  to PyMuPDF's `find_tables()`, `--box PAGE:x0,y0,x1,y1` adds manual regions).
  PyMuPDF's detector produced charts/code listings as "tables" on the test
  corpus, so the engine's own signal is the default.
- Model: `slanet-plus.onnx` (7.6 MB, ModelScope `RapidAI/RapidTable`).
  Preprocess: resize longest side to 488 (bilinear), ImageNet mean/std,
  zero-pad to 488², CHW.
- Decode (PP-Structure `TableLabelDecode`): class list from the ONNX
  metadata `character` (newline separated), plus `sos`/`eos`; merge rule
  `"<td></td>"` appended, `"<td>"` removed.  Structure logits argmax until
  `eos`; every token in `{"<td>","<td","<td></td>"}` consumes one 8-value
  location = 4 normalized corners, rescaled by `488 / min(488/h,488/w)`.
- Output `torcular-cell-grid-v1`: per page (1-based `page`), tables with
  `box` (PDF points, y-up) and `cells` (AABBs of the quadrilateral corners).
- Tiling guard: fewer than 2 cells or total cell area > 1.35 × region area
  is rejected (overlapping hallucinated grids on charts).

Environment used: CPython 3.10 + onnxruntime 1.23.2 + numpy + Pillow +
PyMuPDF 1.28.2.  The model is archived at `../models/slanet-plus.onnx`
(`TORCULAR_MODELS` or `--model` override the default path).

## Engine side

`torcular_layout::apply_cell_grids` (called from
`build_paragraphs_full_with_grids`):

1. A paragraph is covered when ≥ 50 % of its region lies inside a grid
   region.
2. Each run is assigned to the NEAREST cell of its row (a model box can
   start a few 1/100 pt right of the run's x); a run farther than 60 % of a
   cell width from every cell counts as unassigned.
3. Only cells with runs on ≥ 2 baselines become cell paragraphs —
   `SemClass::Table`, `cell: true`, region = cell box (2 pt horizontal /
   0.5 pt vertical inset), text = rows joined with a space.
4. Every other run (single-line cells, unassigned rows) goes into ONE
   residual paragraph that keeps the builder's per-cell segments (rebuilt
   with the real run advances) and the original line-anchored treatment.
5. Cell paragraphs always re-flow (`typeset_cell`): capacity floor of one
   line (inter-rule space is often smaller than a line advance — requiring
   it shrank every cell to 0.3 scale and produced padding pages), scale
   search only when the wrapped text needs more lines than the cell holds.
6. Cell paragraphs skip the white cover (like line-anchored paragraphs:
   the surgery already removed the text and the cover would erase rules).

Every paragraph is rewritten all-or-nothing with a residual sink, so a
grid miss can never drop source text; the `--verify` gate additionally
proves every placed sample still extracts.

## Measured

- P19-1341 (`grid5.json`, 300 cells over the results table): 1037 checks,
  0 missing / 0 leaked, 0 overflow, 0 padding pairs.  The table is
  single-line cells → the grid is a no-op there by design (paragraph count
  and output unchanged from the baseline run).
- 2312.09601v1 (81-cell model table): 932 checks, 0/0, PASS.
- 2303.18223 (plot-derived grid): +3 checks only — the occupied ≥ 2 guard
  keeps chart label paragraphs on the original path.
- Synthetic merged-cell fixture (unit test
  `cell_grid_splits_a_table_into_cell_paragraphs`): left column merged
  across both rows → one unit "Model A Ours" → shifted "Npefm B Pvst"
  wrapped inside the cell; right cells stay anchored.

## Limits

- The model cannot invent cells the engine does not call a table: candidate
  detection is the engine's line-anchored paragraph signal.
- Rowspan/colspan are implicit in the cell boxes; the rewrite uses the
  boxes only.
- A table whose paragraphs the builder already split per cell gains nothing
  (and is left untouched).
- `--detect pymupdf` remains available but expects false positives on
  graphics-heavy pages.

## Deterministic tables first: the structure model is optional

A born-digital table already carries its structure: the page draws the
grid as vector paths, and the text carries the cell content.  The engine
therefore derives cell grids WITHOUT a neural network by default:

1. `torcular_content::interp::page_rules` walks the page display list and
   collects axis-aligned rules (paths thinner than 1.5 pt across at least
   3 pt of length; groups/clips/soft masks/patterns recursed).
2. `grid_from_rules` clusters the rules crossing a paragraph's region and
   builds the cell rectangles between consecutive lines (ruled tables).
3. `grid_from_rules_and_text` covers horizontal-rule-only tables
   (booktabs): column boundaries are the ≥3 pt run gaps that agree across
   ≥60 % of the rows inside the ruled band.
4. The result feeds the same `apply_cell_grids` machinery the SLANet path
   uses (multi-line cells become translation units, single-line cells keep
   their anchors, a residual paragraph prevents text loss).

An explicit `--cell-grid` (SLANet-plus, `tools/slanet-cells.py`) still
wins when supplied and remains useful only for content a PDF reader
cannot recover geometrically: flattened/scanned tables whose "text" is an
image, or nested structures drawn as a single filled path.  Born-digital
tables need no model, no 7.6 MB weights, no ONNX runtime and no download —
which is the right default for a PDF reader.

Measured: Lancet FAST-Forward p5 126-cell table detected from its rules
and rendered in place; TUD 1084 checks (+10 cell paragraphs), 2311.09278
1223 (+39), Elsevier 244 (+9), all PASS with zero missing/leaked.

## Strict cell line slots

`cell_slot_output` replaces the cell re-wrap: the translated cell text is
split across the cell's SOURCE line slots (proportional to each slot's
character count — exact under the length-preserving saturation mock) and
each slot is emitted at its source x/baseline/size with the usual width
normalisation.  The cell's internal line grid therefore reproduces the
source; a length-changing translation only changes a slot's horizontal
scale, never the line count, baselines or the cell box, and never spills
into padding pages.

Measured on TUD p27's boxed code listing (auto-grid, 30 cells): clone rows
sit at the exact source baselines (749.93, 738.97, 728.01, 717.06, 706.10,
695.14, 684.18, 673.22, 662.26, 651.30) and x = 66.7; widths differ by
≤2 % from the source ink width.  Also: when a source line box is
degenerate, the width-normalisation target now falls back to the span
covered by the line's own runs before the region edge.
