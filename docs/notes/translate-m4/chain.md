# Staged translation chain (M4)

The chain is deliberately split into inspectable stages.  Each stage is a
separate `torcular translate-dual` invocation that reads the original PDF and
the previous stage's JSON, and writes its own artifact.  Running the stages
again is deterministic; the original is never modified.

```
torcular translate-dual in.pdf out/pages.pdf   --stage pages   --report units.json
# external translator: units.json -> pairs.json
torcular translate-dual in.pdf out/pairs.pdf   --stage pairs   --pairs pairs.json --report pairs-report.json
torcular translate-dual in.pdf out/inspect.pdf --stage inspect --pairs pairs.json --font FONT.ttf --report fit.json
torcular translate-dual in.pdf out/final.pdf   --pairs pairs.json --font FONT.ttf --report report.json
torcular export out/final.pdf --out png --pages 2 --dpi 110
torcular export out/final.pdf --out svg --pages 2 --svg
```

`tools/translate-chain.sh` runs all five steps and leaves the artifacts in the
output directory.

## 1. pages — open the output pages

`--stage pages` interprets the source, clones every page with its text spliced
out (`clone_page_without_text`), and stops.  The output PDF has the source page
followed by its blank clone (dual layout); `strip_source_pages` / `--mono`
leaves only the clones.

The report's `units` section is the translation inventory:

```json
{"page": 1, "out_page": 2, "box_pt": [0, 0, 595.276, 841.89],
 "units": [{"id": 1, "class": "body", "region_pt": [...],
            "size_pt": 12.0, "status": "pending", "placeholders": 0,
            "source": "基座模型训练中的数据与模型架构", "target": ""}]}
```

Paragraph ids are the keys for the next stage.  `placeholders` counts the
formula/citation segments that are not sent to the translator.  The source
text has pdfium's seven-glyph overlap dedup applied (shadow/faux-bold copies
painted at the same origin do not repeat in the unit); the layout line and
per-glyph replay keep the painted copies for verbatim emission.

No output face is needed for this stage.

## 2. pairs — import the translation targets

The translator fills one target per paragraph id:

```json
{"schema": "torcular.translate.pairs.v1",
 "pairs": [{"id": 1, "source": "...", "target": "..."}]}
```

A plain `{"1": "target"}` object is accepted too.

`--stage pairs` applies the file and reports `pair_import`:

- `applied` — paragraphs that received their target;
- `missing` — translatable paragraphs with no target (or an empty one);
- `unknown_ids` — ids that matched no paragraph;
- `policy_skipped` — ids naming a header/footer/formula/code/abandon
  paragraph, which the policy does not translate;
- `placeholder_skipped` — paragraphs whose text carries formula/citation
  placeholders.  A flat target cannot be split around them without an
  alignment, so the source is re-emitted verbatim for now.

## 3. inspect — the target face, style and box

`--stage inspect` typesets every paragraph against its region with the output
face and stops before emission.  The `fits` section reports, per paragraph:

```json
{"page": 1, "out_page": 2, "id": 1, "class": "body",
 "region_pt": [...], "size_pt": 12.0, "scale": 1.0, "lines": 2,
 "overflow": false, "family": 0, "bold": false, "italic": false,
 "rotation_deg": 0, "texts": ["中文译文 1", "..."]}
```

`family` is 0 = main output face, 1 = sans, 2 = serif, 3 = monospace
companion.  `overflow` means the paragraph does not fit even at the scale
floor.  Explicit pairs carry no per-line alignment, so a paired run reflows
the paragraph as a unit (line anchoring is disabled).

## 4. write — emit and export

Omitting `--stage` writes the final dual PDF (source | translation).  The
report contains the association records, the per-page clone statistics and the
readback checks used by `--verify`.  `--mono` drops the source pages.

## Current limits

- Each stage re-interprets the source; the chain is inspectable, not
  incremental.  Paragraph ids are stable for a given source file.
- The translator is external: `TRANSLATE_CMD` in the demo script, or any tool
  that writes the pairs schema.
- Line-anchored content loses its per-line alignment under explicit pairs and
  reflows as a paragraph.
- `torcular export` (PNG/SVG) now draws bare Type1/CFF programs through
  FreeType when skrifa cannot open them, and keeps Identity CMaps on the
  CID=GID path.  Page 2 of the CJK acceptance run exports with no "no
  outline" warnings; its SVG raster is within 1.5/255 mean of the CPU PNG.
