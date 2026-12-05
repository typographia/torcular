# 03 — Licensing and clean-room rules

Torcular is intended to be permissively licensed (MIT OR Apache-2.0).  That
is only possible if copyleft references are used as **behaviour**, not as code.

## Rules

1. **Permissive references may be adapted.**  PDFium (BSD-3-Clause), pdf.js
   (Apache-2.0), Hayro (Apache-2.0 OR MIT), PdfCraft (MIT OR Apache-2.0),
   pdf_oxide (MIT OR Apache-2.0), lopdf (MIT), Krilla (MIT OR Apache-2.0),
   Harumi (MIT OR Apache-2.0), LiteParse (Apache-2.0), pdf-inspector (MIT),
   AnyDoc (MIT), RetainPDF (MIT), pdfium-render (MIT OR Apache-2.0),
   `stet-fonts` (Apache-2.0 OR MIT), `subsetter` (MIT OR Apache-2.0) can be read, copied and modified with
   attribution.  Add the source file and commit
   to `NOTICE` for every adapted fragment.
2. **Copyleft references are behavioural only.**  veraPDF (GPL-3.0 /
   MPL-2.0), BabelDOC (AGPL-3.0), PDFMathTranslate-next (AGPL-3.0): read the
   specification, the documentation and the observed output; never transcribe
   source into this repository.
3. **Unlicensed references are read-only.**  If a tree has no licence file,
   default copyright applies: read it for structural ideas, do not copy code,
   do not vendor it.  `refs.lock` records `-` for such a tree.
4. **PDF is a specification, not a source tree.**  ISO 32000-1/2 and the PDF
   Association's test suites are the normative reference.  A reference
   implementation's behaviour is evidence, not law.  PdfCraft is an
   implementation reference for object-model and editing details; it is not an
   oracle.  When it disagrees with pdfium on geometry or pdf.js on text
   semantics, the oracle wins.
5. **Fonts and CMaps are data.**  Bundled fonts and CMap tables keep their own
   licences; the engine's licence does not cover them.  The predefined CMaps
   under `crates/torcular-content/data/cmaps/` are Adobe data with a BSD-style
   licence copied alongside them.  The substitute fonts under
   `crates/torcular-content/data/fonts/` are Liberation 2.1.5 under the SIL
   Open Font License 1.1, with `LICENSE_LIBERATION` copied alongside them.
6. **No GPL code in the binary.**  If a GPL component is ever needed, it is an
   external process, not a linked dependency.
7. **No PDFium source in the product.**  The oracle is built from `../refs/` and
   used only in tests.  The engine crates must not depend on it.
8. **The pin, not the licence hash, is the guarantee.**  A licence file cannot
   change without the commit changing.  The hash exists so a silent
   relicensing is noticed, not trusted.
9. **Optional C/wasm engines do not enter the core.**  The `js-qjs` feature may
   link QuickJS (MIT) through `rquickjs`; a web build may load a wasm-compiled
   QuickJS instead.  XFA/XML parsing uses permissive Rust crates.  Both are
   opt-in, and the default/core wasm build stays pure Rust with no C
   toolchain.  The sandbox rules in `docs/01-architecture.md` apply to every
   JS engine.

## Reference inventory

| Path | Upstream | Licence | Use |
|---|---|---|---|
| `../refs/engines/pdfium` | embedpdf/pdfium fork | BSD-3-Clause | text geometry oracle, rendering oracle |
| `../refs/engines/pdf.js` | mozilla/pdf.js | Apache-2.0 | text run / text layer oracle |
| `../refs/rust/hayro` | LaurenzV/hayro | Apache-2.0 OR MIT | pure-Rust interpreter/renderer |
| `../refs/rust/pdfcraft` | storytold/pdfcraft | MIT OR Apache-2.0 | object model, edit, fonts, render |
| `../refs/rust/pdf_oxide` | yfedoseev/pdf_oxide | MIT OR Apache-2.0 | extraction, fonts, subsetting, FFI |
| `../refs/rust/lopdf` | J-F-Liu/lopdf | MIT | upstream for the vendored `vendor/lopdf` fork |
| `vendor/lopdf` | J-F-Liu/lopdf, pinned | MIT | **adapted**: the syntax layer implementation |
| `../refs/rust/krilla` | LaurenzV/krilla | MIT OR Apache-2.0 | PDF generation, Typst writer |
| `../refs/rust/harumi` | kent-tokyo/harumi | MIT OR Apache-2.0 | CJK write-back, overlay/in-place |
| `../refs/rust/liteparse` | run-llama/liteparse | Apache-2.0 | PDFium-based spatial extraction |
| `../refs/rust/pdf-inspector` | firecrawl/pdf-inspector | MIT | extraction, ToUnicode, structure |
| `../refs/rust/anydoc` | firecrawl/anydoc | MIT | multi-format extraction |
| `../refs/rust/retain-pdf` | wxyhgk/retain-pdf | MIT | translation/reconstruction pipeline |
| `../refs/rust/pdfium-render` | ajrcarey/pdfium-render | MIT OR Apache-2.0 | Rust FFI for the pdfium oracle |
| `../refs/layout/kreuzberg` | kreuzberg-dev/kreuzberg | MIT | extraction + layout |
| `../refs/layout/opendataloader-pdf` | opendataloader-project | Apache-2.0 | reading order, veraPDF integration |
| `../refs/layout/docling` | docling-project | MIT | document conversion, layout models |
| `../refs/layout/mineru` | opendatalab | AGPL-3.0 (check per subproject) | layout models, PDF-Extract-Kit |
| `../refs/layout/embed-pdf-viewer` | embedpdf | MIT | browser viewer |
| `../refs/translate/BabelDOC` | funstory-ai/BabelDOC | AGPL-3.0 | translation pipeline reference |
| `../refs/translate/PDFMathTranslate-next` | PDFMathTranslate-next | AGPL-3.0 | translation pipeline reference |
| `../refs/verify/veraPDF-*` | veraPDF | GPL-3.0 / MPL-2.0 | PDF/A, PDF/UA, WCAG validation |
| `../refs/misc/tree-sitter-language-pack` | kreuzberg-dev | MIT | unrelated tooling |
| `../refs/misc/code-review-graph` | tirth-kanani | MIT | unrelated tooling |

`refs.lock` is authoritative if this table drifts.  A `-` licence file means
the tree has no single top-level licence (Harumi declares its licence in
`Cargo.toml`; veraPDF ships GPL and MPL files; MinerU subprojects differ).

## Attribution

If the engine adapts code from a permissive reference, the file header names
the source file and commit.  `NOTICE` lists every adapted fragment.  Reading a
reference for behaviour does not require an entry, but a copied expression
does.
