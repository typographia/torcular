# 07 — Specification

Status: **normative draft**.  Where this document conflicts with `docs/00`–`06`
(design notes), this document wins.  `MUST`/`MUST NOT`/`SHOULD` are used in the
RFC 2119 sense.

Version 0.1 targets ISO 32000-1:2008 (PDF 1.7) with the PDF 2.0 additions
listed in §11.

## 1. Identity

Torcular is a pure-Rust PDF reader, renderer and writer.  It is not a fork of
PDFium or pdf.js and does not link either into the product.  The two reference
implementations are behavioural oracles only.

## 2. Compatibility

2.1 The engine MUST reproduce the **observable geometry** of a PDF page: glyph
origins, advances, text matrices, path geometry, clipping and page boxes, in PDF
user space.

2.2 The engine MUST NOT claim byte-identical rendering.  Font rasterisation,
hinting and anti-aliasing differ by backend and platform.  Pixel conformance is
defined by `docs/02-acceptance.md`.

2.3 The engine MUST NOT claim byte-identical PDF output.  Writer conformance is
defined by semantic round-trip and incremental-prefix preservation.

2.4 Where pdfium and pdf.js disagree, the specification decides.  The
divergence is recorded in `known_differences.toml` with a reason.

## 3. Coordinate contract

3.1 All geometry below the viewport adapter MUST be in **PDF default user
space**: points, y up, origin at the lower-left corner of the MediaBox.

3.2 Coordinates MUST be represented as signed 64-bit **micro-points**
(1 unit = 1e-6 pt) in the layout and writer IRs.  Parsing MAY use `f64`, but a
value MUST be quantised once before it enters the IR.

3.3 A glyph MUST carry:

- `origin`: the glyph origin in user space;
- `advance`: the displacement to the next glyph;
- `trm`: the full text rendering matrix `[a b c d e f]`;
- `font`, `font_size`, `render_mode`, `dir`, `vertical`;
- `bbox_tight` and `bbox_loose`, both `[left, bottom, right, top]`;
- flags for synthetic space, synthetic hyphen and Unicode-map error.

3.4 A bounding box MUST be derived from the matrix and the font metrics.  It
MUST NOT be the only representation of a glyph's position.

3.5 CropBox, Rotate and UserUnit MUST NOT change user-space coordinates.
They belong to the viewport adapter.  The adapter flips y exactly once.

3.6 Text placement MUST follow ISO 32000-1 §9.4.4:

    Tsm = [Tfs*Th, 0, 0, Tfs, 0, Ts]
    Trm = Tsm × Tm × CTM
    w_text = w_glyph * font_matrix[0]
    advance_x = (w_text*Tfs + Tc + Tw - Tj/1000*Tfs) * Th
    Tm ← translate(advance_x, 0) × Tm

3.7 Font widths MUST come from the PDF font dictionary (`/Widths`, `/W`,
`/DW`, `/W2`, `/DW2`, Type3 `/FontMatrix`).  A rendered bitmap MUST NOT be the
source of an advance.

3.8 `ToUnicode` and `/ActualText` affect text identity, never glyph geometry.

## 4. Layers

4.1 `torcular-syntax` MUST parse objects, xref tables/streams, object streams,
streams, filters and encryption primitives.  It MUST NOT know about pages,
text or rendering.

4.2 `torcular-content` MUST build the page tree, resolve resources, load fonts and
execute content streams.  It MUST produce both a `LayoutPage` and a
`DisplayList`.

4.3 `torcular-layout` MUST be renderer-independent.  It MUST NOT depend on
`torcular-render`.

4.4 `torcular-render` MUST consume a `DisplayList` and a viewport; it MUST NOT parse
PDF syntax or write PDF objects.

4.5 `torcular-write` MUST edit the object graph and serialise it.  It MUST NOT
consume a `DisplayList` as its source of truth.

## 5. `LayoutPage`

5.1 The schema is versioned.  A dump MUST be reproducible across processes and
platforms.

5.2 The hierarchy is `Glyph → TextRun → Line → Block`.

5.3 A `TextRun` MUST share one font, size, direction and writing mode.  A
`Line` MUST share one baseline (within tolerance).  A `Block` MUST have a
reading-order index.

5.4 Every node MUST retain its source geometry: `source_bbox`,
`source_baseline`, `source_advance`, `source_matrix` as applicable.

5.5 Synthetic text (spaces, hyphens) MUST be flagged and MUST NOT be counted as
a PDF glyph in geometry comparisons.

5.6 Reading order MUST be explicit, not implied by array order alone.

## 6. `DisplayList`

6.1 The display list is an ordered list of resolved operations: path fill/
stroke, glyph run, image, clip group, transparency group.

6.2 Order is meaning.  No pass may reorder operations.

6.3 A glyph run MUST carry resolved positions and font identity; a renderer MAY
convert it to outlines.

6.4 The display list MUST be backend-neutral.  Device pixels, DPI and y-down
coordinates are viewport concerns.

## 7. Writer

7.1 Incremental mode MUST preserve the original file as a byte prefix.

7.2 The new xref chain MUST reach every object exactly once.

7.3 Full mode MAY renumber objects but MUST preserve page tree semantics, text
geometry, annotation geometry and metadata.

7.4 The writer MUST refuse an operation that would invalidate a signature
unless the caller explicitly requests invalidation.

7.5 Translation writes MUST update font resources, widths and `/ToUnicode`
consistently.  A file that extracts differently from what it renders is a bug.

## 8. Error model

8.1 Malformed input MUST produce a diagnostic, not a panic.

8.2 A broken resource MUST degrade that resource, not the page.

8.3 `--strict` MAY promote selected diagnostics to errors for conformance runs.

8.4 Every diagnostic MUST carry a page number and, where available, an object
number and a source span.

## 9. Determinism

9.1 Two runs of the same engine version on the same input MUST produce the same
`LayoutPage` and the same display list.

9.2 The writer MUST produce the same bytes for the same input and edit set.

9.3 Iteration over dictionaries MUST use a stable order (insertion order or
sorted keys; the choice is fixed per version).

## 10. Conformance levels

| Level | Requirement |
|---|---|
| C0 | parses and reports page boxes |
| C1 | text geometry matches pdfium within tolerance |
| C2 | renders text, paths, images and clipping within pixel tolerance |
| C3 | writes full and incremental PDFs that re-read semantically |
| C4 | translation write-back passes the QA thresholds |

## 11. PDF 2.0 and deferred features

The following are in scope but may land after C3: xref streams, object streams,
`/UserUnit`, `/ActualText`, structure tree, optional content, AES-256
encryption, colour management.  A feature that is not implemented MUST produce
a warning, never a silent wrong result.

## 12. Dependencies

12.1 The core MUST build for `wasm32-unknown-unknown` with no C toolchain and
no threads.

12.2 Reuse crates for parsing tables and codecs where they do not decide
geometry: `skrifa`/`read-fonts`, `rustybuzz`/`harfrust`, `subsetter`, `png`,
`jpeg-decoder`, `flate2` (pure-Rust backend), `aes`, `rc4`.

12.3 Layout, text placement, display-list lowering and writing are ours.

## 13. Translation contract

13.1 Translation operates on `Block`/`Line`, not on individual glyphs.

13.2 Placement MUST anchor to the source baseline and to the left edge (LTR) or
right edge (RTL), not to the bbox centre.

13.3 A translated line MUST record its fit policy: `same-size`, `condense`,
`shrink`, `expand`, `reflow`, `overflow`.

13.4 A translated page MUST be re-dumped and compared with the intended layout
before it is accepted.

13.5 Text MUST NOT leave the CropBox or collide with a figure without a
reported warning.
