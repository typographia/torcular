# 01 — Architecture

## Pipeline

    bytes
      │  L0  syntax: lexer, objects, xref tables/streams, filters
      ▼
    object graph  (indirect objects, trailers, page tree)
      │  L1  document: pages, resources, fonts, images, colour spaces
      ▼
    content stream
      │  L2  interpreter: graphics state, text state, paths, XObjects
      ├──────────────────────────────┐
      ▼                              ▼
    layout tree                    display list
    (glyphs, runs, lines, blocks)  (ordered draw ops, absolute)
      │                              │
      │  L3 translation              │  L3 render
      ▼                              ▼
    edit / overlay / reflow        pixels (RGBA)
      │
      ▼
    writer  (object graph → bytes; full or incremental)

Two IRs, and the difference is load-bearing:

- **`LayoutPage`** is for reading, translation and QA.  It keeps PDF user
  space, full text matrices, baselines, advances, font metrics, direction and
  writing mode.  It is *not* a display list: it does not contain paths, images
  or paint order.
- **`DisplayList`** is for rendering.  It is a flat, ordered list of resolved
  draw operations in device-independent page coordinates.  It is allowed to
  lose text identity (a glyph may become an outline), because the renderer
  only needs ink.

The writer is a third path.  It does **not** go through the display list and
does **not** re-render the page.  It edits the object graph and serialises it.
A display-list-to-PDF writer would lose incremental updates, original object
numbers, signatures and every object the renderer ignores (annotations,
metadata, structure tree, attachments).

## Layers

| Layer | Crate | Responsibility | Must not know about |
|---|---|---|---|
| L0 | `torcular-syntax` | lexer, objects, xref, streams, filters, encryption primitives | pages, text, rendering |
| L1 | `torcular-content` | page tree, resources, fonts, CMaps, content interpreter | rasterisation, writing |
| L2 | `torcular-layout` | glyph/run/line/block IR, geometry, reading order | paint, device pixels |
| L3 | `torcular-render` | display list, viewport transform, raster backend | PDF syntax, incremental updates |
| W | `torcular-write` | object serialisation, incremental update, editing | layout and rendering |
| CLI | `torcular-cli` | wiring, file I/O, reports | engine internals |
| Web | `torcular-web` | `wasm-bindgen`, Canvas2D upload, worker/tile adapter | PDF syntax, layout heuristics |

Start with these six.  Split a crate only when it earns it; do not create a
crate per PDF chapter.

L0 is currently a facade over the vendored MIT fork in `vendor/lopdf`.  That is
a starting point: the facade keeps `torcular-syntax`'s replacement surface small,
and the fork lets us change xref recovery, filters and the writer in-tree.  The
upstream reference remains `../refs/rust/lopdf`; see `vendor/README.md`.

## The coordinate contract

This is the part that decides whether geometry is correct.  It is normative;
see `docs/07-spec.md` §3.

- **One internal space**: PDF default user space, unit = point (1/72 inch),
  y up, origin at the lower-left corner of the MediaBox.
- **Fixed point, not float**: coordinates are `i64` micro-points (1 unit =
  1e-6 pt).  Parse PDF reals into micro-points once; convert to `f32` only at
  the raster boundary.  This makes layout deterministic and writer round-trips
  exact.
- **Full matrices, not boxes**: every glyph stores its origin, advance and
  full text rendering matrix `[a b c d e f]`.  Bounding boxes are derived and
  never the source of truth.
- **CropBox, Rotate, UserUnit are separate**: CropBox clips; Rotate and
  UserUnit belong to the viewport adapter.  They do not change user-space
  coordinates.
- **One flip**: y is flipped once, in the viewport adapter.  No layer below it
  sees screen coordinates.
- **No rounding in layout**: round only when rasterising.

The text placement formula (ISO 32000-1 §9.4.4) has one implementation:

    Tsm = [Tfs*Th, 0, 0, Tfs, 0, Ts]
    Trm = Tsm × Tm × CTM

    w_text = w_glyph * font_matrix[0]        // usually 0.001
    advance_x = (w_text*Tfs + Tc + Tw - Tj/1000*Tfs) * Th
    Tm ← translate(advance_x, 0) × Tm

`Tj` is the TJ number (0 for `Tj`); `Tw` applies only to single-byte code 32 in
horizontal mode; `Ts` is in `Trm`, never in the advance.  Vertical writing uses
`w1` from `/W2`/`/DW2`.  Font widths come from `/Widths`, `/W`, `/DW` and
Type3's `/FontMatrix`, not from a rendered bitmap.

## Why the writer is not the renderer

A renderer answers "what ink does this page produce?".  A writer answers "what
objects exist, what bytes encode them, and which bytes may I leave alone?".
Those are different questions with different IRs.

Consequences:

- The writer must retain the original object graph, object numbers, xref
  layout, streams and trailer.  A display list has already discarded them.
- Incremental update is the default for signed documents: append, never
  rewrite the signed byte range.
- Content-stream editing for translation is an object-graph operation: replace
  `Tj`/`TJ` operators, update font resources and widths, append a new content
  stream, or add an overlay XObject.
- Full rewrite is a compaction operation, not the normal write path.  It is
  allowed to renumber objects and drop unused ones, and it must be tested by a
  read → write → read round trip.

## Error model

- Parse errors are **recoverable** where the PDF spec or common practice allows
  it: a missing xref entry, a bad stream length, a missing font.  Record a
  `Diagnostic` with page and object number.
- A page must render even if one resource is broken.  A broken glyph becomes a
  missing-glyph diagnostic, not a lost page.
- The strict mode (`--strict`) turns selected diagnostics into errors for
  conformance runs.  The library default is continue-and-report.
- No `panic!` on malformed input.  Fuzz targets are part of the test suite.

## Determinism

- Fixed-point coordinates, stable object iteration order, no timestamps in the
  engine's own output.
- The writer preserves original bytes unless an object is actually changed.
- The renderer is deterministic for a given backend and version.  Backend
  version changes are a re-baseline, not a silent pass.

## Wasm

The core crates build for `wasm32-unknown-unknown` with no C toolchain and no
threads.  The CLI and native file I/O are feature-gated.  Image codecs and
colour management must have pure-Rust paths; a C-backed accelerator is an
optional native feature, never the only path.

## Web rendering adapters

The core never depends on a DOM or a browser API.  `wasm32-unknown-unknown`
produces a `DisplayList` and a `Pixmap`; a separate web adapter owns
`wasm-bindgen`, workers, canvas and GPU contexts.

Three layers, in increasing cost:

1. **CPU tiles → Canvas2D.**  The existing `tiny-skia` backend rasterises into
   RGBA tiles in a worker/`OffscreenCanvas`; the page is composited with
   `putImageData` or `createImageBitmap`.  This is the fidelity baseline and
   the first wasm target.
2. **CPU tiles → WebGL2 compositor.**  Upload finished RGBA tiles as textures,
   then pan, zoom, blend and cache them on the GPU.  This is cheap and keeps
   the canonical CPU rasteriser as the source of truth.
3. **Vector WebGL2/WebGPU backend.**  Glyph atlases from our outlines, path
   tessellation, shader shadings, framebuffers for transparency groups and soft
   masks.  This is a medium-term backend, not the first one.

Canvas2D `fillText` is deliberately not used: browser font selection and
hinting would break PDFium/pdf.js agreement and make output non-deterministic.
Text is rasterised from the same glyph outlines as the native backend.

Tile size, damage rectangles, a page cache and a worker pool are part of the
adapter contract.  SharedArrayBuffer/threads are optional; without COOP/COEP
the same code runs single-threaded.  The adapter must never make the core
depend on `web-sys`.

## Optional semantics

PDF JavaScript and XFA are optional feature layers, not core reader behaviour.
Both are off by default, both live outside the six core crates, and neither may
be required by the wasm core build.

- `torcular-js` exposes a small `JsEngine` trait.  The first implementation is
  QuickJS through `rquickjs` (`js-qjs`, native and a wasm-compiled QuickJS).
  The wasm adapter can instead delegate to the host realm via `set_js_provider`
  or the opt-in `js-browser` feature (indirect `eval` through `js_sys`).
  A pure-Rust engine such as Boa can fill the same trait for builds that cannot
  link C.  The sandbox has no filesystem, network, DOM or host object access;
  only an explicit `app`/`this` allowlist, memory limits and a time budget.
- `torcular-xfa` starts with read-only static XFA packets and falls back to the
  AcroForm appearance when a form is dynamic.  It may use the same JS sandbox
  for XFA scripts, but XFA layout and editing do not block the base reader.
- Form values and JavaScript results are semantic state.  Rendering a page with
  JS enabled may legitimately differ from the base render; the difference is a
  conformance dimension, not a silent re-baseline.

## Canonical raster

`SSIM`/text-mask IoU remains the practical gate for every backend.  Byte-level
rendering is a separate, stricter goal:

- pin the glyph outlines, disable system fonts and hinting, and rasterise with
  one canonical software backend;
- avoid platform float divergence by making the canonical build
  `wasm32-unknown-unknown` (run under Wasmtime for tests), or by using a
  fixed-point coverage rasteriser;
- fix tile order, blend order, dithering and PNG encoder settings; omit time
  and tool metadata;
- publish a hash manifest for a small canonical corpus.

A WebGL/WebGPU backend is not expected to match those bytes; it is compared
with the canonical raster through the normal pixel gates.
