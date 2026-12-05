# Layout regions for translation

`torcular layout regions <file> [page]` is the translation-facing view of a
page: the text lines that may be translated, and the graphic regions that a
re-layout must preserve.  It is resolution independent (PDF points, bottom-left
origin) and needs no raster.

    torcular layout regions doc.pdf 3 > page3.json

## Schema (`torcular.layout-regions.v1`)

    {
      "schema": "torcular.layout-regions.v1",
      "page": 3,
      "units": "pt",
      "origin": "bottom-left",
      "page_box": { ... },
      "text_lines": [
        {
          "text": "CalRGB Transparent",
          "bbox": [50.0, 460.0, 307.8, 480.0],
          "angle_deg": 0.0,
          "vertical": false,
          "rtl": false,
          "overlaps": [
            { "kind": "image", "ratio": 0.87, "page_ratio": 0.03, "background": false }
          ]
        }
      ],
      "regions": [
        { "kind": "image", "bbox": [50.0, 350.0, 150.0, 450.0], "ops": 1, "page_ratio": 0.03 }
      ]
    }

## How it is built

- **Text lines** come from the item layer: `text_item_lines()`, with each
  line's bbox being the union of its glyphs' tight boxes (`LayoutPage::bboxes`).
  Whitespace-only lines are dropped.  Item grouping already keeps columns and
  RTL runs apart, so a line is a usable translation unit.
- **Graphic regions** come from the display list, not from pixels.  Leaf ops
  contribute their page-space bbox:
  - `image` — image XObjects, including masks and soft-masked images;
  - `tiling` — tiling-pattern and stencil-masked fills (a cell repeated over an
    area; the region is the whole filled area);
  - `shading` — axial/radial gradients;
  - `vector` — path fills and strokes (rules, table borders, logos, charts).
  Text ops are skipped because the item layer already covers them, and a
  full-page unstroked fill is treated as paper.
- **Merging**: boxes of the same kind that touch (1 pt tolerance for vector,
  none for the others) are unioned.  A table's rules collapse into one region;
  separate logos stay separate.  Different kinds never merge.
- **Overlaps** intersect each line bbox with each region:
  - `ratio` — fraction of the line covered by the region;
  - `page_ratio` — region area / page area;
  - `background` — `page_ratio >= 0.5`.  A page-wide gradient under every line
    is a background, not an obstruction; a label on a small photo is not.

## Translation use

- `torcular translate` computes this view itself (`torcular_content::page_regions`)
  and reports it per page (`regions.pages`) and per placement (`region`).  The
  `--surgical` strip takes the translated source lines as its rectangles, so
  only those lines lose their text operators (T-REGION-1).
- Translate `text_lines`, not rectangles derived from the raster map.
- Preserve every entry in `regions`; `image`, `tiling` and `shading` are the
  ones a re-layout must never paint over.  `vector` includes both decoration
  (safe to keep) and table cell borders (must stay aligned).
- A line with `overlaps[].background == false` and a high `ratio` sits on a
  graphic (caption on an image, text inside a pattern).  Give those lines
  special handling: keep the source graphic, translate in place or reserve the
  box instead of reflowing the page.

## Limits

- Bboxes are axis-aligned; a rotated or vertical line gets its enclosing box,
  not its rotated corners.
- Annotation appearances are in the display list (widget boxes become vector
  regions) but widget text may not appear in the item layer; form text is the
  `forms` command's job.
- Paragraph/column grouping stops at item lines; block merging beyond that is
  intentionally left to the translation layer.

## Related

- `tools/raster-live-diff.py --types` uses the pixel `--type-map` for
  *difference attribution*; this command uses the display list for *layout
  regions*.  They share the same five kind names.
