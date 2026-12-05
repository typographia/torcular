# Migration map

The workspace was flat on 2026-11-03.  Everything was moved, not deleted.
Reference trees are now under `../refs/` and are pinned by `refs.lock`; the
existing notes are under `docs/notes/`.  The project itself lives in
`torcular/`, which is the git repository root; `src.pdfium/` is only the
reference workspace.

## Project

| Old path | New path |
|---|---|
| `pdf/` | `torcular/` (the git repository) |
| `docs/` | `torcular/docs/` |
| `tools/` (reference pinning) | `torcular/tools/` |
| `refs.lock` | `torcular/refs.lock` |
| `LICENSE`, `NOTICE`, `.gitignore` | `torcular/` |
| `refs/rust/lopdf/src` | also vendored at `vendor/lopdf/src` |

## Reference trees

| Old path | New path |
|---|---|
| `pdfium/` | `../refs/engines/pdfium/` |
| `pdf.js/` | `../refs/engines/pdf.js/` |
| `pdfium-render/` | `../refs/rust/pdfium-render/` |
| `hayro/` | `../refs/rust/hayro/` |
| `pdfcraft/` | `../refs/rust/pdfcraft/` |
| `pdf_oxide/` | `../refs/rust/pdf_oxide/` |
| `lopdf/` | `../refs/rust/lopdf/` |
| `krilla/` | `../refs/rust/krilla/` |
| `harumi/` | `../refs/rust/harumi/` |
| `liteparse/` | `../refs/rust/liteparse/` |
| `pdf-inspector/` | `../refs/rust/pdf-inspector/` |
| `anydoc/` | `../refs/rust/anydoc/` |
| `retain-pdf/` | `../refs/rust/retain-pdf/` |
| `BabelDOC/` | `../refs/translate/BabelDOC/` |
| `PDFMathTranslate-next/` | `../refs/translate/PDFMathTranslate-next/` |
| `kreuzberg/` | `../refs/layout/kreuzberg/` |
| `opendataloader-pdf/` | `../refs/layout/opendataloader-pdf/` |
| `docling/` | `../refs/layout/docling/` (three child repositories) |
| `mineru/` | `../refs/layout/mineru/` (three child repositories) |
| `embed-pdf-viewer/` | `../refs/layout/embed-pdf-viewer/` |
| `veraPDF-library/` | `../refs/verify/veraPDF-library/` |
| `veraPDF-model/` | `../refs/verify/veraPDF-model/` |
| `veraPDF-parser/` | `../refs/verify/veraPDF-parser/` |
| `tree-sitter-language-pack/` | `../refs/misc/tree-sitter-language-pack/` |
| `code-review-graph/` | `../refs/misc/code-review-graph/` |

`../refs/` is read-only by policy.  The two pre-existing modifications
(`embed-pdf-viewer`'s `BUILDCONFIG.gn` and `tree-sitter-language-pack`'s
`clone_vendors.py`) were preserved by the move.

## Notes and data

| Old path | New path |
|---|---|
| `notes/` | `docs/notes/` |
| `DocLayNet_extra.zip` | `data/DocLayNet_extra.zip` |

## Existing PDFium WASI build material

Moved to `local/pdfium-wasi/`:

- `build/`, `samples/`, `.cipd/`
- `.gclient`, `.gclient_entries`, `.gclient_previous_sync_commits`, `.gcs_entries`
- `1-build.patch`, `libpng.patch`, `args.wasi.gn`, `build_wasi.sh`
- `PDFIUM_WASI_BUILD.md`, `PDFIUM_WASI_MSYS2_BUILD.md`,
  `PDFIUM_WASI_PURE_BUILD.md`, `PDFIUM_WASM_BUILD_GUIDE.md`,
  `WASI_BUILD_GUIDE.md`

Moved to `local/env/`:

- `.venv/`, `node_modules/`, `package.json`, `package-lock.json`, `port.txt`

These are machine-specific and ignored by git.  If a build script still refers
to the old root paths, run it from `local/pdfium-wasi/` or adjust the path; the
reference tree itself is at `../refs/engines/pdfium/`.

## What did not move

Nothing was deleted.  The root `.claude/` settings stayed where the harness
expects them.  `refs.lock` is new and records the pin for every reference.
