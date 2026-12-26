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
  window.
- `src/error.rs`: `Error::Cancelled`, `UnsupportedFeature::LosslessStaged` and
  `UnsupportedFeature::StagedMultiScan`.
- `src/lib.rs`: re-export `Band`.
- `Cargo.toml`: normalised published manifest kept beside `Cargo.toml.orig`;
  Torcular selects this tree with `[patch.crates-io] jpeg-decoder = { path =
  "vendor/jpeg-decoder" }` and calls the new API from
  `torcular-render/src/cpu/image.rs` (staged path for declared images of at
  least 1M pixels, full-decode fallback on unsupported streams).
- `Cargo.lock` was not copied.
