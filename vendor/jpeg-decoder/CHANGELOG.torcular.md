# Torcular changes to vendor/jpeg-decoder

Upstream: image-rs/jpeg-decoder 0.3.2, MIT OR Apache-2.0.

- `src/staged.rs` (new): row-band output for sequential JPEG DCT decoding.
  `Band`, `BandEmitter`, `StagedSequentialWorker` and coefficient-strip IDCT
  render one MCU-row window at a time instead of allocating full component
  planes and a full output buffer; output is interleaved in the same pixel
  format and colour transform as `decode()`, with band height `<= band_rows`.
- `src/decoder.rs`: add `decode_with_bands(band_rows, sink)` (top-to-bottom
  bands; sink returning `false` aborts with `Error::Cancelled`) and
  `set_cancel_callback` / `clear_cancel_callback` polled at MCU rows, every
  64 decoded blocks, and scan boundaries.  Progressive and multi-scan
  sequential streams still keep i16 coefficient planes until EOI, then emit
  one MCU row at a time; lossless staged decode and an already-streamed
  multi-scan first scan reject precisely (`LosslessStaged`, `StagedMultiScan`).
- `src/upsampler.rs`: band-aware upsampling (`upsample_and_interleave_row_band`
  with `base_rows`) so subsampled components resolve rows from the rolling
  window; generic integer-ratio upsampling clamps writes to `output_width`
  and avoids underflowing the band base row.
- `src/decoder.rs`: add public `DecodeScale` (`Full`/`Half`/`Quarter`/`Eighth`,
  with `divisor()` and ceil `dimensions()`), `Decoder::set_scale` for an
  explicit 1/1..1/8 IDCT factor, and `Decoder::scale_to_fit` that picks the
  finest scale whose decoded dimensions stay within a requested bound
  (falling back to 1/8 when even that is larger).  `Decoder::scale` keeps its
  upstream cover semantics.  Scaling a lossless JPEG returns
  `UnsupportedFeature::LosslessScaling`.  `FrameInfo::update_idct_size` uses
  integer ceil division and validates the IDCT size.  `color_no_convert` now
  bounds its output to the row length instead of panicking on padded line
  buffers.
- `src/idct.rs`: derive scaled dimensions with integer ceil division and add
  `choose_idct_size_to_fit` plus unit tests for fit boundaries, all-zero,
  DC-only and saturated scaled blocks.
- `src/error.rs`: `Error::Cancelled`, `UnsupportedFeature::LosslessStaged`,
  `UnsupportedFeature::LosslessScaling` and `UnsupportedFeature::StagedMultiScan`.
- `src/lib.rs`: re-export `Band` and `DecodeScale`; doc examples are `no_run`
  because upstream test images are not vendored.
- `Cargo.toml`: normalised published manifest kept beside `Cargo.toml.orig`;
  Torcular selects this tree with `[patch.crates-io] jpeg-decoder = { path =
  "vendor/jpeg-decoder" }` and calls the new API from
  `torcular-render/src/cpu/image.rs` (staged path for declared images of at
  least 1M pixels, full-decode fallback on unsupported streams).  Upstream
  dev-dependencies/bench targets are pruned and an empty `[workspace]` lets
  `cargo test -p jpeg-decoder` run standalone from this directory.
- `tests/scaled.rs` + `tests/fixtures/*.jpg`: scaled-dimension, odd-size,
  4:2:0/4:2:2/4:4:4, baseline/progressive, gray/RGB/CMYK, fit-bound,
  staged-band parity and cancellation coverage.
- `Cargo.lock` was not copied.
- `src/decoder.rs` / `src/staged.rs`: progressive staged decode now converts
  each component to its u8 sample plane as soon as all of its spectral
  coefficients are complete and releases the i16 coefficient plane; at EOI
  bands come from `render_bands_from_samples` instead of coefficient arrays.
  Normal progressive decode also drops finished coefficient planes after the
  worker plane is collected.  A later malformed scan targeting a released
  component returns `Error::Format` instead of indexing an empty plane.
