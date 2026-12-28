# Torcular

**Torcular** is Latin for a press — the beam or screw that presses grapes,
olives or, later, type.  It is the name of this engine: a pure-Rust PDF
**reader, renderer and writer** that puts a page through the press and also
puts it back together.

The project is a clean-room implementation against ISO 32000 and the observed
behaviour of pdfium and pdf.js.  The layout layer is designed for translation:
it keeps glyph, run, line and block geometry in PDF user space, so a
translated page can be overlaid, edited in place, or rebuilt without guessing
where the text was.

Working on the code?  Read `AGENTS.md` first: it records which reference
(pdfium, pdf.js, the spec) is authoritative for each area, the measured oracle
caveats, and the gate commands.

Status: **M0, first M1, first M2 and first M3 slices.**  The workspace compiles, the pinned reference
collection is verified, the syntax layer is a vendored `lopdf` fork, `torcular
info` walks the page tree, and `torcular layout dump` emits simple-font and Type0/CID glyph geometry with
ToUnicode text, grouped into runs, lines and blocks.  Non-embedded fonts
resolve through `--font-dir`/`TORCULAR_FONT_DIRS`, installed system fonts, or
the bundled Liberation Sans/Serif/Mono package, so missing-font pages have both
deterministic advances and real glyph outlines.  Vertical `/W2` positioning,
column-aware reading order and bidi are the next M1 work; the acceptance
harness is in `docs/02-acceptance.md`.

Platform direction: the core stays `wasm32-unknown-unknown`-clean.  Native
support is Linux (`x86_64`) and Windows (`x86_64`); **macOS is explicitly not
supported** (no native macOS build, SDK requirement, or CI job).  A web adapter
rasterises CPU tiles in a worker/`OffscreenCanvas` for Canvas2D, then adds an
optional WebGL2 tile compositor and later WebGPU; Canvas2D `fillText` is not
used because browser font fallback breaks PDF fidelity.
Sandboxed PDF JavaScript (`js-qjs`, QuickJS) and read-only static XFA (`xfa`)
are optional, off-by-default layers outside the core.  See
`docs/01-architecture.md` and the optional tracks in `docs/04-roadmap.md`.

## Layout

This directory is the git repository.  The reference trees sit one level above
it and are **not** part of the repo; `refs.lock` is what a fresh checkout
reproduces from.

    ../refs/                     pinned reference trees (shallow clones)
      engines/pdfium/            the C++ reference implementation
      engines/pdf.js/            the JavaScript reference implementation
      rust/                      hayro, pdfcraft, pdf_oxide, lopdf, krilla, ...
      layout/                    kreuzberg, opendataloader, docling, mineru
      translate/                 BabelDOC, PDFMathTranslate-next
      verify/                    veraPDF
      misc/                      tree-sitter-language-pack, code-review-graph

    ../local/                    machine-specific working files
    ../data/                     datasets

    docs/                        goal, architecture, acceptance, licensing, roadmap
      notes/                     the existing investigation notes
    spec/                        Allium specifications
    crates/
      torcular-syntax/           L0: object model facade over vendor/lopdf
      torcular-content/          L1/L2: page tree, resources, fonts, content
      torcular-layout/           translation-ready layout IR
      torcular-render/           display list and raster backend
      torcular-write/            full and incremental PDF writer
      torcular-cli/              the `torcular` binary
      torcular-web/              wasm-bindgen/Canvas adapter (CPU raster first)
    vendor/
      lopdf/                     vendored MIT fork, maintained in-tree
    tools/                       refresh / verify / oracle scripts
    refs.lock                    the pin: commit + licence hash per reference

`../refs/` and `../local/` are not tracked.  `refs.lock` is tracked, so a fresh
checkout can restore every reference at the exact commit.

## Standalone crates

The workspace is also published one crate at a time under
[Typographia](https://github.com/typographia), so a host that needs a single
layer can take it without the rest of the workspace.  Each repo keeps the
crate's history and replaces workspace inheritance with a standalone manifest
that pins its Torcular siblings by git revision:

| Crate | Repository |
|---|---|
| `torcular-layout` | [typographia/torcular-layout](https://github.com/typographia/torcular-layout) |
| `torcular-syntax` | [typographia/torcular-syntax](https://github.com/typographia/torcular-syntax) |
| `torcular-display` | [typographia/torcular-display](https://github.com/typographia/torcular-display) |
| `torcular-content` | [typographia/torcular-content](https://github.com/typographia/torcular-content) |
| `torcular-docmodel` | [typographia/torcular-docmodel](https://github.com/typographia/torcular-docmodel) |
| `torcular-typeset` | [typographia/torcular-typeset](https://github.com/typographia/torcular-typeset) |
| `torcular-render` | [typographia/torcular-render](https://github.com/typographia/torcular-render) |
| `torcular-write` | [typographia/torcular-write](https://github.com/typographia/torcular-write) |
| `torcular-display-svg` | [typographia/torcular-display-svg](https://github.com/typographia/torcular-display-svg) |
| `torcular-xfa` | [typographia/torcular-xfa](https://github.com/typographia/torcular-xfa) |
| `torcular-js` | [typographia/torcular-js](https://github.com/typographia/torcular-js) |
| `torcular-freetype` | [typographia/torcular-freetype](https://github.com/typographia/torcular-freetype) |
| `torcular-harfbuzz` | [typographia/torcular-harfbuzz](https://github.com/typographia/torcular-harfbuzz) |
| `torcular-gpu` | [typographia/torcular-gpu](https://github.com/typographia/torcular-gpu) |

For development across the split crates, clone the umbrella workspace
[typographia/torcular](https://github.com/typographia/torcular): it checks them
out as submodules and patches their git pins to the local paths.

The three application shells — `torcular-cli`, `torcular-gui` and
`torcular-web` — stay workspace-only: they are entry points, not libraries a
host would reuse.  The vendored and forked code is mirrored the same way: every
repo is an upstream fork with Torcular's copy on a `torcular` branch —
`lopdf`, `hayro`, `tiny-skia`, `gif`, `tiff`, `image`, `fax`, `pdf417` and
`datamatrix`.

## Why lopdf is vendored

The syntax layer is the first thing every other layer touches.  `lopdf` is a
mature MIT object/stream library, but we need to change xref recovery, stream
filters and the writer without waiting for an upstream release.  It is copied
to `vendor/lopdf` and exposed through `torcular-syntax`; `../refs/rust/lopdf`
remains the upstream tree for diffing.  See `vendor/README.md` and
`docs/08-open-decisions.md` (P1).

## Reading order

1. `docs/00-goal.md` — scope, non-goals, what "done" means.
2. `docs/01-architecture.md` — the pipeline, the two IRs, the writer boundary.
3. `docs/02-acceptance.md` — geometry, pixels, writer round-trips, translation.
4. `docs/03-licensing.md` — clean-room rules per reference.
5. `docs/04-roadmap.md` — milestones and exit criteria.
6. `docs/05-oracle.md` — the pdfium/pdf.js differential harness.
7. `docs/06-writer.md` — full and incremental writing, signatures, editing.
8. `docs/07-spec.md` — **normative**: coordinate contract, IRs, interfaces.
9. `docs/08-open-decisions.md` — unresolved choices and proposals.
10. `docs/09-naming.md` — why the project is called Torcular.

`docs/MIGRATION.md` maps the old flat directory names to this tree.

## Rules

- `../refs/` is **read-only**.  Nothing there is modified; it is cloned shallow
  and pinned by `refs.lock`.
- Copyleft references (veraPDF, BabelDOC, PDFMathTranslate-next) are
  **behavioural** references.  Read the specification and the output, not the
  source, when writing engine code.
- Permissive references (pdfium, pdf.js, hayro, pdfcraft, pdf_oxide, lopdf,
  krilla, harumi, liteparse, pdf-inspector, anydoc, retain-pdf,
  pdfium-render) may be adapted with attribution.  `NOTICE` lists every
  adapted fragment; reading for behaviour does not require an entry.
- `vendor/lopdf` is the one copied tree.  Keep its `LICENSE`, record local
  changes in `vendor/lopdf/CHANGELOG.torcular.md`, and merge upstream
  deliberately.
- Fonts are data.  Bundled fonts keep their own licences.
- The engine core is `unsafe`-free and wasm-clean.  A dependency that needs a
  C toolchain or threads is replaced, not feature-gated away.

## Commands

```sh
# the engine (memory-bounded; 1.5 GiB, no swap by default)
tools/with-memory-limit.sh cargo test
tools/with-memory-limit.sh cargo clippy --all-targets
# performance lint (submodule tools/rust-perf-lint; strict tier, ratcheted)
tools/perf-lint.sh
cargo run --release -p torcular-syntax --example range-check -- \
  ../refs/engines/pdfium/testing/resources 400
cargo run --release -p torcular-syntax --example range-probe -- sample.pdf 1
cargo run -p torcular-cli -- info sample.pdf
cargo run -p torcular-cli -- info encrypted.pdf --password secret
cargo run -p torcular-cli -- text encrypted.pdf --password secret
cargo run -p torcular-cli -- layout dump sample.pdf 1
cargo run -p torcular-cli -- display sample.pdf 1 --stats   # display IR summary
cargo run -p torcular-cli -- export sample.pdf --out out --svg  # SVG from the IR
cargo run -p torcular-cli --features gpu -- export sample.pdf --out out --backend gpu  # wgpu
cargo run -p torcular-cli -- display sample.pdf 1 --json    # torcular.display.v1
cargo run -p torcular-cli -- layout dump sample.pdf 1 --font-dir /path/to/fonts
cargo run -p torcular-cli -- text sample.pdf
cargo run -p torcular-cli -- text sample.pdf --order structure   # tagged /K order
cargo run -p torcular-cli -- text sample.pdf --map > map.json
cargo run -p torcular-cli -- search sample.pdf "invoice"
cargo run -p torcular-cli -- outline sample.pdf --json
cargo run -p torcular-cli -- links sample.pdf --json
cargo run -p torcular-cli -- forms sample.pdf --json
cargo run -p torcular-cli -- attachments sample.pdf --json
cargo run -p torcular-cli -- attachments sample.pdf --save out/
cargo run -p torcular-cli -- translate sample.pdf out.pdf --map map.json --in-place \
  --font /path/to/CJK.ttf
cargo run -p torcular-cli -- translate signed.pdf out.pdf --map map.json --in-place \
  --incremental

# wasm / browser adapter (wasm-size: release LTO/strip + opt-level z for the
# shipped bundle; debug wasm can exceed wasm-bindgen limits). Use --release for
# speed benchmarks.
cargo build -p torcular-web --target wasm32-unknown-unknown --profile wasm-size
wasm-bindgen --target web --out-dir pkg \
  target/wasm32-unknown-unknown/wasm-size/torcular_web.wasm
# Optional browser-runtime feature: --features js-browser executes AcroForm/XFA
# JavaScript through the host realm's indirect eval instead of QuickJS/host callback.

# Browser streaming ingest (examples/loader.js): JS reads the File or HTTP
# ranges, the wasm PdfLoader assembles them, parsing happens in finish().
#   const loader = new PdfStreamLoader();
#   await loader.readFile(file, { onProgress });
#   const document = loader.finish();
#   // or: await loader.readUrl(url); loader.finish({ password, editing: true })
#
# True random access (worker only: sync FileReaderSync / XMLHttpRequest):
#   const { PdfFileRangeReader, PdfUrlRangeReader } = await import('./loader.js');
#   const reader = new PdfFileRangeReader(file);          // or
#   const reader = await PdfUrlRangeReader.create(url);   // HTTP Range
#   const document = TorcularDocument.openRanged(
#     reader.length, (offset, length) => reader.read(offset, length));
# Only the header, xref, page tree and resolved objects are fetched (~1-3% of
# a large file for the first pages); wasm keeps one parse window plus a 16 MB
# chunk cache instead of a file-sized buffer.  Range documents are read-only.
#
# Cache management for embedders: the wasm side holds display lists, decoded
# images, extracted text and the full-page raster, but JS decides when to
# evict:
#   document.clearCache('text');    // 'display'|'raster'|'images'|'text'|'all'
#   document.forgetPage(page);       // drops one page from every cache
#   document.pruneImageCache();      // drops decoded images with no live list
#   document.setCacheLimits({          // configure budgets from JS
#     displayPages: 4, displayBytes: 48<<20,
#     textPages: 8, textBytes: 8<<20, imageBytes: 64<<20,
#   });
#   document.debugStats();           // per-cache bytes/entries + limits
#
# The continuous-scroll reference viewer is examples/viewer.html: lazy page
# rendering, text layer, links, thumbnails, outline, search and streaming
# progress.  Its page working set is bounded (10 rendered pages; 64 thumbnails)
# regardless of document length; released pages rebuild on scroll.  The minimal
# tile demo remains examples/index.html.

# reference pins
tools/check-refs.sh
tools/refresh-refs.sh
tools/refresh-refs.sh --update       # move pins to upstream HEAD, rewrite lock
tools/check-refs.sh --write          # regenerate refs.lock from the trees on disk

# specifications
allium check spec/*.allium
allium plan  spec/*.allium
```

The oracle commands are sketched in `docs/05-oracle.md`:

```sh
tools/oracle/pdfium-dump sample.pdf 1 > /tmp/pdfium.json
tools/oracle/pdfium-dump --ppm /tmp/page.ppm --dpi 72 sample.pdf 1
node tools/oracle/pdfjs-dump.mjs sample.pdf 1 > /tmp/pdfjs.json
tools/layout-diff.py --rust /tmp/rust.json --oracle /tmp/pdfium.json --tol 0.05
tools/pixel-diff.py --rust page.png --oracle page-mutool.png --max-mae 0.02
tools/with-memory-limit.sh tools/corpus-check.py \
  --corpus ../refs/engines/pdfium/testing/resources --limit 50
```

Full-corpus runs must go through `tools/with-memory-limit.sh`.  It runs the
command in a transient systemd user service with `MemoryMax=1500M`,
`MemorySwapMax=0`, an OOM preference of 1000, and a 1-hour runtime cap.
Override the limits with `TORCULAR_MEMORY_MAX` and `TORCULAR_RUNTIME_MAX`.

## Reference coverage

| Need | Where | Form |
|---|---|---|
| text page geometry | `../refs/engines/pdfium/public/fpdf_text.h` | C++ API: `FPDFText_*` |
| text run / text layer | `../refs/engines/pdf.js/src/core/evaluator.js`, `src/display/text_layer.js` | JavaScript |
| rendering regression model | `../refs/engines/pdfium/testing/`, `../refs/engines/pdf.js/test/` | PDF corpus + expected PNG/TXT |
| pure-Rust interpreter | `../refs/rust/hayro/` | Rust |
| writer / editing | `vendor/lopdf/`, `../refs/rust/pdfcraft/`, `../refs/rust/pdf_oxide/`, `../refs/rust/krilla/` | Rust |
| translation write-back | `../refs/rust/harumi/`, `../refs/translate/BabelDOC/`, `../refs/translate/PDFMathTranslate-next/` | Rust / Python |
| PDF/A and PDF/UA validation | `../refs/verify/veraPDF-*` | Java |
| layout and reading order | `../refs/layout/kreuzberg/`, `../refs/layout/opendataloader-pdf/` | Rust / Java |

## Migrating from the old flat layout

The old paths (`/home/nzinfo/src.pdfium/pdfium`, `.../pdf.js`, `.../hayro`,
`.../notes`) now live under `../refs/` and `docs/notes/`.  See
`docs/MIGRATION.md` for the full mapping.  The existing WASI build material is
under `../local/pdfium-wasi/`; the dataset is under `../data/`.
