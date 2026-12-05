# Specifications

Torcular follows the same discipline as the reference project in `~/src.tex`:
a module is specified before it is written.  The Allium file states the rules,
`allium plan` derives test obligations, the tests answer them by id, and only
then is the Rust written to satisfy the tests.

A rule with no test is a gap.  The `coords` and `layout` specs are the first
two because every later layer depends on their arithmetic.

## Units

Every length is an integer number of **micro-points** (1 unit = 1e-6 pt).  This
is not an implementation detail to be changed later: it is what makes dumps
comparable across C++, JavaScript and Rust and what makes writer round-trips
exact.  A floating-point value is quantised once, at the parse boundary.

## Files

| File | Layer | Covers |
|---|---|---|
| `coords.allium` | L0/L2 | user space, text matrix, glyph advance, box derivation |
| `layout.allium` | L2 | glyph/run/line/block hierarchy, synthetic text, reading order |
| `text-flow.allium` | L1/L2 | text axes, rotated/vertical lines, Form invocations, ActualText, annotation boundary |
| `writer.allium` | W | incremental prefix, xref chain, full-rewrite semantics |
| `reference-parity.allium` | all | contract against pdfium/pdf.js/PdfCraft, CJK/hinting/math/JS/XFA |
| `fonts.allium` | L1 | encodings, CMaps, ToUnicode, widths, vertical metrics, Type3, substitution |
| `content.allium` | L1 | graphics state, forms, patterns, clips, marked content, malformed operators |
| `raster.allium` | L2 | image sampling/masks, strokes, blend/soft-mask groups, glyph snapping |
| `forms.allium` | L3 | field inheritance, appearances, flattening, field scripts, XFA |
| `document.allium` | L1 | page tree, boxes, destinations, outlines, OCG, structure, metadata |
| `parser-security.allium` | L0/W | recovery, xref generations, encryption, incremental writer invariants |
| `pandoc-model.allium` | reference | Pandoc/Weavon semantic AST, table/figure/caption, SpanTable, diagnostics |
| `doc-ir-model.allium` | doc IR | VisualDoc, SemanticDoc, TransDoc, placement, pipeline |
| `translation-doc-path.allium` | bridge | pdf -> text -> translated pdf; Pandoc embedding and superset invariants |

The three model/bridge files added 2026-12-05 are design models, not
acceptance rules: `pandoc-model` describes the reference AST and its
out-of-band spans/diagnostics; `doc-ir-model` describes Torcular as a superset
with geometry, source refs and translation units; `translation-doc-path` fixes
the total semantic projection and the pdf -> text -> translated pdf contract.

The extraction specs each end with a `<Name>Inputs` surface.  It declares the
external stimuli their rules listen to; the rules describe reference behaviour,
not a runnable process, so the surface is the only boundary declaration the
checker needs.  This keeps `allium check spec` free of `unreachableTrigger`
info diagnostics.

The six files added 2026-11-08 are the reference extraction described in
`docs/notes/spec-extraction.md`.  Each rule carries an
`[implemented|partial|missing|violated]` marker with evidence; the extraction
note is the gap register.  A rule without a test is still a gap.

## Commands

```sh
allium check spec/*.allium
allium plan  spec/*.allium
tools/spec-status.py --strict        # every extracted rule has a status
tools/spec-status.py                 # regenerate the status matrix
```
