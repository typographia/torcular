# Oracle tools

| Tool | Purpose |
|---|---|
| `mutool-dump.py` | quick third opinion: per-character origins from `mutool draw -F stext` |
| `pdfjs-dump.mjs` | pdf.js `getTextContent()` runs, pinned by `package.json` |
| `pdfium-dump.cc` | native pdfium `FPDFText_*` dump and PPM raster output; requires a native `libpdfium` to build |
| `../layout-diff.py` | align Rust glyphs to the mutool dump by origin and report deltas |
| `pymupdf-raster.py` | rasterise a page with PyMuPDF (MuPDF) as a third opinion |
| `../pixel-diff.py` | compare two PNG renders with AA-tolerant metrics |
| `../three-way-sweep.py` | render a corpus with Torcular, pdfium and PyMuPDF and report the pairwise MAE |

## Quick check

```sh
torcular layout dump sample.pdf 1 > /tmp/rust.json
tools/oracle/mutool-dump.py sample.pdf 1 > /tmp/oracle.json
tools/layout-diff.py --rust /tmp/rust.json --oracle /tmp/oracle.json --tol 0.05
```

`layout-diff.py` aligns by origin, not array index, so a ligature or a reordered
run does not shift every later comparison.  It reports geometry separately from
text identity; text mismatches are usually a font-encoding/ToUnicode issue, not
a placement issue.

## pdf.js

```sh
cd tools/oracle
npm install
node pdfjs-dump.mjs sample.pdf 1 > /tmp/pdfjs.json
```

`pdfjs-dump.mjs` is run-level (`str`, `width`, `transform`) because that is what
`getTextContent()` exposes.  It is not a per-character oracle; use pdfium for
that when the native dumper lands.


## pdfium

`pdfium-dump.cc` is the character-level acceptance oracle.  It is a separate
native process and is never linked into the engine:

```sh
tools/oracle/build-pdfium-dump.sh
tools/oracle/pdfium-dump sample.pdf 1 > /tmp/pdfium.json
tools/layout-diff.py --rust /tmp/rust.json --oracle /tmp/pdfium.json
```

The dumper can also rasterise a page with form widgets:

```sh
tools/oracle/pdfium-dump --ppm page.ppm --dpi 72 sample.pdf 1
```

`tools/pixel-corpus.py` selects this native oracle automatically when the
binary exists; `--oracle mutool` keeps the old fallback.


## PyMuPDF

pdfium is the corpus oracle, but it has gaps the goldens inherit (a Type3
glyph painted with a pattern draws nothing, a `/PatternType 2` stroke is
dropped when the same path also fills, tiling cells step by a rounded-up
width).  pdf.js covers most of those; PyMuPDF is the second vote:

```sh
tools/oracle/pymupdf-raster.py page.ppm --dpi 72 sample.pdf 1
```

Output follows the extension (`.ppm` is binary P6, the same layout as
`pdfium-dump --ppm`; `.png` is written by PyMuPDF).  Annotations are
rendered by default, like the CLI's `run_annotations`; `--no-annots`
compares content streams alone.  PyMuPDF takes the resolution as an integer,
so a fractional `--dpi` is rounded.

Treat it as **one** opinion, not two: PyMuPDF is MuPDF, the engine behind
`mutool draw`, so it agrees with `mutool-dump.py`/`mutool` rather than
independently confirming them.  It is still the best available check for the
pdfium gaps above and for background/`/Group` compositing.

## Rich text (/RC) oracle status

The native \`pdfium-dump\` here is built from bblanchon's upstream pdfium
binaries.  That build has no EmbedPDF rich-text patch: a FreeText
annotation is painted from /Contents and /RC is ignored.  The pinned fork
under \`refs/engines/pdfium\` has the patch, but its checked-in
\`out/wasi/pdfium_wasi.wasm\` and \`out/wasi/obj/libpdfium.a\` are from an
older commit (March 2026): they contain no \`CPDF_RichText\` symbols and their
objects do not link with the current wasi-sdk (wasm-ld rejects them).

\`pdfium-wasi-dump.c\` is the harness that links the fork's WASI
\`libpdfium.a\` to a renderer; \`build-wasi-dump.sh\` builds it and
\`wasi-dump.mjs\` runs it:

    tools/oracle/fetch-wasi-sdk.sh      # or use an existing wasi-sdk-30
    tools/oracle/build-wasi-dump.sh
    node tools/oracle/wasi-dump.mjs page.pdf 1 144 out.ppm

To finish the oracle, rebuild the fork's WASI library from the *current*
commit.  \`gn gen\` on the checked-in tree currently fails before compiling
(the checked-in \`build/\` scaffold is older than \`.gn\`: it lacks
\`expand_directory_allowlist\`/\`build_with_chromium\` and the hermetic Python),
so use a fresh gclient checkout of the fork or port \`pdfium_wasi.patch\` to
the current \`build/\`.  Until that library exists, the RTL oracles delete
/AP, probe the native oracle, and skip when it cannot draw /RC.


### Native fork oracle (working)

A native build of the pinned fork (out/native, Skia + Chromium clang 24 +
libc++) produces out/native/obj/libembedpdf.a with the rich-text classes.
Link the dump against it:

    tools/oracle/link-native-dump.sh ../wt-fork/pdfium
    tools/oracle/pdfium-dump-fork --ppm out.ppm --dpi 144 page.pdf 1

A styled Latin /RC fixture (red span around "Hello", /AP deleted) matches
Torcular at MAE 0.0009.  The Hebrew /RC fixture first painted 0 ink because
its /DA face lived only in the page resources: the reference font map resolves
/DA through AcroForm /DR, so put the face there.  With /DR (and every /RC body
on the rich layout) RTL FreeText matches at MAE 0.000030 and the mixed-
direction fixture at 0.001127.

Building the fork took a gclient checkout (skia, clang, libc++, buildtools)
and three local, build-only edits in that checkout: build/config/
gclient_args.gni (gclient did not finish its hooks), script_executable =
"/usr/bin/python3" in .gn, and a UseSkiaRenderer() stub in
core/fxge/cfx_gemodule.h (the source calls it but does not define it).  None
of these touches the pinned reference tree.

