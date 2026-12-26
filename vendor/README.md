# Vendored and forked code

Every crate below is also published under
[Typographia](https://github.com/typographia) as a fork of its upstream, with
Torcular's copy on the `torcular` branch (`lopdf`, `gif`, `tiff`, `image`,
`fax`, `pdf417`, `datamatrix`).  The workspace keeps the in-tree paths so a
checkout builds offline; the forks are what external hosts reference by git.
The two patch forks outside this directory, `tiny-skia` and `hayro`, follow the
same rule and live under typographia as well.

# vendor/lopdf

This is a source fork of [`lopdf`](https://github.com/J-F-Liu/lopdf), pinned at
the commit in `../../refs.lock` (`rust/lopdf`), MIT licensed.  It is maintained
in-tree so the syntax layer can be changed without waiting for an upstream
release or depending on a version range.

## Why vendor instead of depend

The syntax layer is the first thing every other layer touches.  It needs:

- the object model and xref details to be inspectable and editable;
- deterministic behaviour for the writer round-trip;
- a wasm-friendly build without a C toolchain;
- the freedom to replace a module (for example, xref recovery or stream
  filters) without forking the public API.

A normal crates.io dependency gives none of the first three.  A vendored fork
does, and `../refs/rust/lopdf` remains the upstream reference for diffing.

## Rules

- Keep the upstream `LICENSE` and attribution.
- Record every local change in `CHANGELOG.torcular.md` (add one when the
  first change lands).
- Do not copy code from this fork into another crate without the same
  attribution; `torcular-syntax` is the facade, this is the implementation.
- To update: fetch `../refs/rust/lopdf`, diff `src/`, and merge deliberately.
  Never replace the tree wholesale without running the writer round-trip and
  the oracle corpus.

## What Torcular uses

`torcular-syntax` re-exports `lopdf::Document`, `Object`, `Dictionary`,
`Stream`, `ObjectId`, `LoadOptions` and `SaveOptions`, and adds the
Torcular-specific header/version helpers.  The first refactor is to split the
reader, xref and writer modules so `torcular-write` can share the object model
without pulling the reader.
# vendor/fax

Source fork of [`fax`](https://github.com/pdf-rs/fax) 0.2.6, MIT licensed,
copied from crates.io with its `examples/` and `tests/` (which need the
`tiff` dev-dependency) removed.  It is the CCITT Group 3/4 decoder behind
`ImageFilter::Ccitt` in `torcular-render`: `CCITTFaxDecode` is a terminal
image filter, and the engine needs a decoder in-tree rather than a raw
payload.  `fax_derive` 0.2.0 still comes from crates.io.

## Rules

- Keep the upstream `README.md` and `Cargo.toml.orig` for attribution.
- Record every local change in `CHANGELOG.torcular.md` (add one when the
  first change lands).
- Its decoded rows were checked against pdfium's fax module and libtiff on
  the corpus sample (`fx/other/3bigpreview.pdf` object 212); re-check with a
  second engine before changing or replacing the decoder.
# vendor/jpeg-decoder

Source fork of [`jpeg-decoder`](https://github.com/image-rs/jpeg-decoder)
0.3.2, MIT OR Apache-2.0, selected by the workspace `[patch.crates-io]` entry.
It adds row-band (`decode_with_bands`) and cancel-callback APIs so
`torcular-render` can stream large sequential baseline JPEGs without full
planes/output and interrupt DCT work inside the codec; progressive and
multi-scan streams still retain coefficient planes until EOI.  See
`CHANGELOG.torcular.md` for the exact changes.

## Rules

- Keep the upstream `README.md`, `Cargo.toml.orig` and licenses.
- Record every local change in `CHANGELOG.torcular.md`.
- Keep the staged output byte-identical to `decode()` for every supported
  sampling/scaled mode; a staged decode that rejects must leave the caller
  free to retry the full path (`torcular-render/tests/dct_stage.rs`).
- The upstream crate is not yet mirrored under Typographia; move the patch
  there before external hosts reference it by git.
# vendor/image

Source fork of [`image`](https://github.com/image-rs/image) 0.25.10, MIT OR
Apache-2.0.  Only the BMP decoder is used (`BmpDecoder`, the same codec
pdfium's Rust BMP path calls); the manifest keeps `bmp`, `gif` and `tiff`
features so `image`'s own GIF/TIFF wrappers stay buildable, but Torcular
depends on `gif` and `tiff` directly for full colour-type coverage.

## Rules

- Keep `LICENSE-APACHE`, `LICENSE-MIT` and `Cargo.toml.orig`.
- Record every local change in `CHANGELOG.torcular.md`.
- The manifest is deliberately pruned: adding a codec means adding its
dependency here, not restoring upstream's full feature graph.
- `color-management` (moxcms) is off by default and no XFA path needs it;
  do not enable it without a colour-managed image requirement.

# vendor/gif

Source copy of [`gif`](https://github.com/image-rs/image-gif) 0.14.2, MIT OR
Apache-2.0, used by the `image-gif` painter/writer feature for first-frame
RGBA plus transparency.  No source changes.

## Rules

- Keep both licenses and `Cargo.toml.orig`.
- `Cargo.lock` is not copied; the workspace lock is authoritative.

# vendor/tiff

Source fork of [`tiff`](https://github.com/image-rs/tiff) 0.11.3, MIT, used by
the `image-tiff` painter/writer feature.  Local patches restore RGB palette
and CIELab decoding (see `CHANGELOG.torcular.md`); everything else is
upstream.

## Rules

- Keep `LICENSE`, `README.md` and `Cargo.toml.orig`.
- Build with
  `default-features = false, features = ["deflate", "fax", "jpeg", "lzw"]`.
  `jpeg` links zune-jpeg (pure Rust) for JPEG-in-TIFF, matching the libtiff
  path pdfium uses; it is behind the opt-in `image-tiff` feature.
- Sub-byte samples come back bit-packed (the crate's documented behaviour);
  the caller expands them and must drop row padding bits.
