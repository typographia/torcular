# pdf.js-compatible JS API (2026-12-22)

`crates/torcular-web/examples/pdfjs-compat.js` is a pdfjs-dist-shaped wrapper
over the Torcular wasm bindings.  The wasm surface stays Torcular-native;
this ESM layer supplies the pdf.js object model and viewport math.

## Covered API

- `getDocument({data | url, password?}) -> PDFDocumentLoadingTask`
  (`promise`, `onProgress`, `onPassword`, `destroy`), plus
  `GlobalWorkerOptions`, `AnnotationMode`, `VerbosityLevel`,
  `PasswordResponses`, `PasswordException`, `RenderingCancelledException`
  and `InvalidPDFException`.
- `PDFDocumentProxy`: `numPages`, `getPage`, `getMetadata`, `getOutline`,
  `getPageLabels`, `getAttachments`, `getDestination`, `getPageIndex`,
  `cleanup`, `destroy`, `loadingTask`.
- `PDFPageProxy`: `pageNumber`, `rotate`, `view`, `userUnit`, `ref`,
  `getViewport`, `render`, `getTextContent`, `getAnnotations`, `cleanup`.
- `PageViewport`: the pdf.js constructor/transform formula with `scale`,
  `rotation`, `offsetX`, `offsetY`, `dontFlip`, `clone`,
  `convertToViewportPoint`, `convertToPdfPoint` and `rawDims`.
- `RenderTask`: `promise` and `cancel()` (rejects with
  `RenderingCancelledException` before the synchronous wasm render runs).

The wrapper renders with Torcular's straight-alpha RGBA raster written through
`putImageData`; it never uses Canvas2D `fillText`.  Source bytes are copied
before entering wasm, so callers can keep using their `Uint8Array`.

## Supporting wasm additions

- `TorcularDocument.pageGeometry(page)` — CropBox `view`, normalized
  `rotate`, `userUnit` and indirect object `ref`.
- `TorcularDocument.renderPageRotated(page, dpi, rotation)` — rasterises a
  page with a viewport rotation override (multiples of 90), used when the
  requested viewport rotation differs from the page's intrinsic `/Rotate`.
- `TextItem.matrix` — full PDF user-space text matrix for transform parity.
- `Annotation.hasAppearance` — mirrors pdf.js's `/AP` state-aware test
  (`/N` stream, or `/N` state dict + matching `/AS` stream).
- `TorcularDocument.hasPageLabels()` — distinguishes an explicit
  `/PageLabels` tree from Torcular's default numeric labels, so
  `getPageLabels()` returns `null` like pdf.js when no tree exists.

## Automated verification

`tools/test-pdfjs-compat.sh [--skip-build]` builds/uses the web wasm bundle
and runs `tools/pdfjs-compat-check.mjs`.  The oracle is `pdfjs-dist 6.5.438`
from `tools/oracle` with `@napi-rs/canvas`; rendering comparisons use the
same gates as the visual regression suite (`MAE <= 0.01` and
`ratio(channel delta > 8 per pixel) <= 0.03`, identical raster dimensions).

Latest run (`docs/reports/pdfjs-compat-20261222/report.md`): **24 checks,
23 ok, 1 skip, 0 fail**.

- multi-page: `basicapi.pdf` 3 pages, metadata/outline/refs/text heading shape
  and pixel compare at scale 1 (`maxMae 0.00208`).
- zoom: page 1 at scales 0.5 / 1 / 1.5 / 2; viewport dimensions and
  transforms match, pixels within the gate (`mae 0.00175–0.00208`).
- thumbnail: all 3 pages at scale 0.2 (120×169); dimensions exact and pixels
  pass (`mae 0.00703–0.00904`, `ratio>8 0.0135–0.0294`).
- annotations: payload fields (`subtype`, `id`, `rect`, `quadPoints`,
  colours, dates, flags, link destination page refs, widget field data) on
  `basicapi.pdf`, `annotation_highlight.pdf`, `annotation_freetext.pdf` and
  the 76-widget `a11y_160f.pdf`; highlight canvas pixels at 96 dpi
  (`mae 0.00065`).
- rotation: `hello_world_rotated.pdf` (intrinsic `/Rotate 90`) rendered at
  scales 0.5/1/1.5 and viewport rotations 0/90/180/270, all matching
  `mae 0.00064–0.00085`.
- API: loading task/constants, invalid page rejection, pre-render
  cancellation.

The one skip is `annotation_freetext.pdf` canvas pixels: pdf.js in Node
emits `FreeTextAnnotation: OffscreenCanvas is not supported, annotation may
not render correctly`, so the canvas comparison is not meaningful there;
the annotation payload is compared.

Fixtures in `crates/torcular-web/tests/fixtures` come from the existing
oracles: `basicapi.pdf` and `hello_world_rotated.pdf` (pdf.js test/pdfs,
Apache-2.0), `annotation_highlight.pdf` and `annotation_freetext.pdf`
(pdfium testing corpus, BSD-3-Clause).

## Known limits

- `getTextContent()` returns pdf.js-shaped `{items, styles, lang}` with the
  full user-space text matrix, but item segmentation/whitespace/EOL follows
  Torcular's item layer rather than reproducing pdf.js's exact chunk flush
  decisions; the verification checks shape/heading item rather than full
  text equality.
- `getAnnotations()` supplies pdf.js's core and widget fields; annotation
  border data now exposes `/BS` `/Border` width/style/dash/radii and
  `pdfjs-compat.js` maps them to pdf.js `borderStyle`; destination arrays
  still carry the page ref plus a `Fit` destination rather than pdf.js's full
  `XYZ` target.
- `getDestination(id)`, optional-content config, outlines' full destination
  coordinates, and annotation-authoring/annotation-layer DOM APIs are not
  implemented by this compatibility layer.
- The API is synchronous inside `page.render()`'s Promise (main-thread wasm
  call); embedders that need cancellation inside one raster should keep
  using the worker protocol (`examples/worker.js`) with its tile deadlines.
