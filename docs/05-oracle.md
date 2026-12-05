# 05 — The oracle: pdfium and pdf.js

The engine is verified against two reference implementations with different
strengths.  Neither is the specification.  The harness is the first
deliverable because it decides whether every later layer is correct.

## Division of labour

| Reference | Strength | What we compare |
|---|---|---|
| pdfium | character-level text geometry in PDF user space | `origin`, `advance`, `trm`, tight/loose bbox, font size |
| pdf.js | text run and text-layer semantics | run text, start transform, total advance, direction, EOL |
| pdfium / pdf.js / hayro | rasterisation | pixels, text mask, clipping |

pdfium is primary for **glyph geometry**; pdf.js is primary for **run
segmentation and text-layer behaviour**.  When they disagree, the spec decides
and the case goes into `known_differences.toml`.

## pdfium dumper

Build a small tool against `../refs/engines/pdfium` (or use
`../refs/rust/pdfium-render` for the FFI).  For each page:

```c
FPDF_TEXTPAGE tp = FPDFText_LoadPage(page);
int n = FPDFText_CountChars(tp);
for (int i = 0; i < n; ++i) {
  unsigned int u = FPDFText_GetUnicode(tp, i);
  double x, y, l, r, b, t, size;
  FS_RECTF loose;
  FS_MATRIX m;
  FPDFText_GetCharOrigin(tp, i, &x, &y);
  FPDFText_GetCharBox(tp, i, &l, &r, &b, &t);
  FPDFText_GetLooseCharBox(tp, i, &loose);
  FPDFText_GetMatrix(tp, i, &m);
  FPDFText_GetFontSize(tp, i, &size);
  int generated = FPDFText_IsGenerated(tp, i);
  int hyphen = FPDFText_IsHyphen(tp, i);
  int bad_map = FPDFText_HasUnicodeMapError(tp, i);
  /* emit JSON */
}
FPDFText_ClosePage(tp);
```

API notes from `../refs/engines/pdfium/public/fpdf_text.h`:

- `FPDFText_GetCharOrigin` and `FPDFText_GetCharBox` are in **PDF user space**.
- `FPDFText_GetCharBox` is the tight box; `FPDFText_GetLooseCharBox` covers the
  full glyph bounds.  Compare them separately.
- `FPDFText_GetMatrix` is the effective transform for the character.
- `FPDFText_GetFontSize` is the em size in points, not a bbox height.
- `FPDFText_IsGenerated` marks synthetic spaces; `FPDFText_IsHyphen` marks
  synthetic hyphens.  Both are text-layer behaviour, not PDF glyphs.
- `FPDFText_HasUnicodeMapError` marks a broken ToUnicode mapping.

`pdfium_test --txt` dumps text only; it does not give positions.  The custom
dumper is `tools/oracle/pdfium-dump.cc`; `tools/oracle/build-pdfium-dump.sh`
fetches a prebuilt native pdfium from `pdfium-binaries` and builds it.  On
`tracemonkey.pdf` page 1 it matches all 4281 non-space Rust glyphs with a
maximum origin delta of 0.00034 pt.

## Raster oracle

T3 (`tools/pixel-corpus.py`) also uses the native dumper as a pixel oracle:
`pdfium-dump --ppm out.png --dpi 72 file.pdf 1` renders page 1 and the gate
compares MAE and the share of pixels differing by more than 8 levels.
pdfium is the raster reference because its AGG device is the behaviour the
corpus goldens were produced with.

Where a difference comes from a *policy* in pdfium's source rather than an
engine defect, Torcular copies the policy instead of recording a known
difference.  Image resampling is the clearest case: pdfium's `CStretchEngine`
(`core/fxge/dib/cstretchengine.cpp`) stretches each image onto the outer
integer device rect and resamples each axis independently — an area-average
(box) filter with 16.16 fixed-point weights when minifying, nearest sampling
at the destination pixel centre when magnifying.  Torcular's `pdfium_stretch`
in `crates/torcular-render/src/cpu.rs` replicates this, which took the
large-photo fixtures (`example_009`, `example_051`) from fail to pass.  What
remains is TrueType hinting: pdfium rasterises hinted FreeType outlines,
Torcular draws the same outlines unhinted.

## pdf.js dumper

Use `pdfjs-dist` and `getTextContent`:

```js
const doc = await pdfjs.getDocument({ data }).promise;
const page = await doc.getPage(pageNumber);
const tc = await page.getTextContent({
  disableNormalization: true,   // compare raw text, normalise both sides yourself
  includeMarkedContent: true,   // keep MCIDs for structure-aware grouping
});
for (const item of tc.items) {
  if (!("str" in item)) continue; // marked-content markers
  // item: { str, dir, width, height, transform, fontName, hasEOL }
  // tc.styles[item.fontName]: { fontFamily, ascent, descent, vertical }
}
```

`item.transform` is in PDF user space; the text layer applies the viewport
transform later.  Do not compare against DOM `getBoundingClientRect()`.

## Canonical dump

Both dumpers emit the same schema, in PDF user space, `[left, bottom, right,
top]`, micro-points:

```json
{
  "page": 0,
  "media_box": [0, 0, 612000000, 792000000],
  "crop_box":  [0, 0, 612000000, 792000000],
  "rotate": 0,
  "user_unit": 1.0,
  "glyphs": [
    {
      "text": "A",
      "gid": 36,
      "font": "F1",
      "font_size": 12000000,
      "origin": [100000000, 200000000],
      "advance": [7332000, 0],
      "trm": [12000000, 0, 0, 12000000, 100000000, 200000000],
      "bbox_tight": [100000000, 197500000, 107332000, 206200000],
      "bbox_loose": [100000000, 197400000, 107332000, 206300000],
      "render_mode": 0,
      "dir": "ltr",
      "vertical": false,
      "flags": ["visible"]
    }
  ]
}
```

Integer micro-points avoid float formatting differences between the C++,
JavaScript and Rust dumpers.  The reader may use `f64` internally, but the dump
quantises once.

## Diff rules

1. Normalise both sides to the same page box and user space.
2. Align by grapheme cluster and normalised text, never by raw index.
3. Compare pdfium glyph-by-glyph; compare pdf.js run-by-run.
4. Exclude synthetic spaces/hyphens from glyph geometry; report them in a
   separate bucket.
5. Compare `origin`, `advance`, `trm` first; bbox second.
6. Report the top-N worst glyphs with page, text, expected, actual and delta.
7. Classify every failure: `missing_glyph`, `width_mismatch`,
   `matrix_mismatch`, `segmentation_mismatch`, `synthetic_space`,
   `unicode_mapping`, `out_of_page`, `font_substitution`, `rounding`.
8. Known differences live in `known_differences.toml` with reason, owner and
   expiry.  An entry without those is a silent regression.

## Pixel comparison

Render with the same viewport:

- pdfium: `tools/oracle/pdfium-dump --ppm out.ppm --dpi N FILE PAGE`
  (`FPDF_RenderPageBitmap` plus `FPDF_FFLDraw` for form widgets).
- pdf.js: `page.render({ canvasContext, viewport })`.
- Rust: the `torcular-render` backend.

`tools/pixel-corpus.py` uses the native pdfium PPM when
`tools/oracle/pdfium-dump` exists and falls back to mutool otherwise.  Pass
`--oracle mutool` for the old cross-check.

Image codecs used by the renderer are pure Rust and `unsafe`-free:
`jpeg-decoder` for DCTDecode, `png` for PNG predictors,
`hayro-jbig2` for JBIG2 (including `/JBIG2Globals`) and `hayro-jpeg2000`
for JPXDecode.  DeviceCMYK colours go through the same 9⁴ Adobe sample grid and
interpolation as pdfium.  The standard-14 substitute faces are the Foxit CFF
programs pdfium embeds, so glyph outlines and advances match the raster oracle;
the licence is in `crates/torcular-content/data/fonts/LICENSE_FOXIT`.

Compare at 72/144/300 dpi.  Use SSIM, max channel delta, and text-mask IoU.  A
raw pixel diff is dominated by font rasterisation and is not the layout gate.

## Quick sanity check

`mutool draw -F stext` is a useful third text opinion; raster checks now use
native pdfium.  It reports character `x` and `y` in top-down page coordinates, so
the user-space value is `page_height - y`.  It is not an acceptance oracle, but
it catches a y-flip or a double-applied font scale in seconds.

```sh
mutool draw -F stext -o - sample.pdf 1 | head -20
```

The repository wraps that in a canonical dump and an origin-aligned diff:

```sh
torcular layout dump sample.pdf 1 > /tmp/rust.json
tools/oracle/mutool-dump.py sample.pdf 1 > /tmp/oracle.json
tools/layout-diff.py --rust /tmp/rust.json --oracle /tmp/oracle.json --tol 0.05
```

`layout-diff.py` aligns by origin, not array index, and reports text identity
separately from geometry.  On `tracemonkey.pdf` page 1 it matches 4281/4281
non-space glyphs with a maximum origin delta of 0.0005 pt.

`tools/oracle/pdfjs-dump.mjs` is the run-level companion; install its pinned
`pdfjs-dist` in `tools/oracle` and run:

```sh
node tools/oracle/pdfjs-dump.mjs sample.pdf 1 > /tmp/pdfjs.json
```

## Corpus wiring

| Corpus | Path |
|---|---|
| pdfium resources | `../refs/engines/pdfium/testing/resources/` |
| pdfium corpus | `../refs/engines/pdfium/testing/corpus/` |
| pdfium runners | `../refs/engines/pdfium/testing/tools/run_pixel_tests.py`, `text_diff.py` |
| pdf.js corpus | `../refs/engines/pdf.js/test/pdfs/` |
| pdf.js reftests | `../refs/engines/pdf.js/test/test_manifest.json` |
| Hayro regressions | `../refs/rust/hayro/hayro-tests/` |

Record the exact commit of every oracle in the report.  A toolchain bump is a
re-baseline, not a silent pass.

## First commands

```sh
tools/oracle/build-pdfium-dump.sh
tools/oracle/pdfium-dump sample.pdf 1 > sample.pdfium.json
node tools/oracle/pdfjs-dump.mjs sample.pdf 1 > sample.pdfjs.json
tools/layout-diff.py --rust sample.rust.json --oracle sample.pdfium.json --tol 0.05
```

The tools are placeholders until M1; the schema and rules are fixed now so the
engine and the harness can be developed against the same contract.
