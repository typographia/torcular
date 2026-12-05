# pdf417 vendoring review

Upstream: https://github.com/Sofiman/pdf417/ @ 8a59902 (v0.3.0)
Verdict: **vendorable** (MIT, pure Rust, no unsafe), but not yet
production-ready without the patches below.

## Inventory

- Rust 2021, `#![no_std]`, no allocation; 4,380 lines (3,072 in generated
  tables), one dependency: `awint_core 0.17` (big integers, no_std).
- Supports PDF417, Truncated PDF417 and MicroPDF417, numeric/ascii/bytes/UTF-8
  segments, EC 0-8.
- 21 unit tests pass on Rust 1.99.  668 KB upstream with images/examples;
  the vendored copy is 180 KB.

## Findings before adaptation

1. **Doctests are stale** (`cargo test --doc` fails).  `lib.rs` calls
   `PDF417::render(&mut storage)` but the method takes no argument, and the
   MicroPDF417 example uses `get_variant`/`MicroPDF417::new` from an older
   API.  Fix the examples or mark them `ignore` when vendoring; they are not
   evidence of encoder correctness.
2. **Clippy errors on a current toolchain**: `0 * M_PDF417_VARIANTS_COUNT`
   in `tables.rs:3002,3045` and `generators/micro_pdf417.rs:44`
   (`clippy::identity_op`), plus 20 warnings.  Fix the identity terms (they
   are arithmetic accidents that happen to be zero) and add a lint baseline.
3. **Panics in the numeric path**: `high_level.rs` uses `unwrap()/expect()`
   around `awint` big-integer operations (45-digit base-10 packing).  The
   invariants look true, but the public API returns no error for them; wrap
   the encoder and audit/convert these to checked errors.
4. **Unchecked size arithmetic**: the `pdf417_width!`/`pdf417_height!`
   macros multiply columns and module scale without overflow checks.  The
   integration must validate `cols <= 30`, `rows <= 90`, module scale and the
   target box before allocating.
5. **Dependency risk**: `awint_core 0.17` must be pinned/audited; it is the
   only transitive dependency and is no_std.
6. **No fuzzing/differential tests**: unit tests cover the encoders, but there
   is no vector comparison with ZXing/pdfium.  Add a differential check for
   `barcode_test` (value 1234567890) and a malformed/oversized input test
   before using it in the XFA painter.

## Adaptation plan

1. Add `vendor/pdf417` as a path dependency of the XFA painter (not a
   workspace member), preserving `LICENSE`.
2. Fix the doctests and clippy issues above; record each patch in
   `vendor/pdf417/VENDORED.md`.
3. Add a thin safe wrapper that validates the field box and value length,
   maps errors to a warning, and returns the module matrix (no drawing in the
   encoder).
4. Differential-test the matrix against ZXing for `1234567890`; keep the
   pdfium-like module/quiet-zone drawing from the QR implementation.
5. Only then replace the PDF417 marker warning in the XFA painter.

No code in this review changes the upstream algorithm or its tables.
