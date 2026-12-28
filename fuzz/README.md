# Fuzzing Torcular

`cargo-fuzz` targets for the parser, content interpreter and rasteriser.
These live outside the main workspace so a normal `cargo build` never needs
libFuzzer.

```sh
rustup toolchain install nightly       # once
cargo +nightly fuzz run load  -- -max_total_time=300
cargo +nightly fuzz run render -- -max_total_time=300
```

Seed the corpora with the pinned reference corpus (read-only; copy, do not
write into `refs/`):

```sh
mkdir -p fuzz/corpus/load fuzz/corpus/render
find ../refs/engines/pdfium/testing/corpus -name '*.pdf' -size -2M \
  | head -200 | xargs -I{} cp {} fuzz/corpus/load/
cp fuzz/corpus/load/* fuzz/corpus/render/
```

Any crash is a parser/interpreter/raster bug: reduce it with
`cargo +nightly fuzz tmin <target> <artifact>` and add the reduced input to
the regression suite before fixing.  The wasm production path also runs this
code, so a panic kills a worker: treat crashes as release blockers.

## Nightly window and artifact intake

tools/fuzz-nightly.sh runs a short campaign (ROUNDS, SECONDS_PER_ROUND)
and is the entry point for a timer.  Install the user units from
tools/systemd (adjust WorkingDirectory/ExecStart if the checkout is not
under ~/src.pdfium/torcular):

    cp tools/systemd/torcular-fuzz.service tools/systemd/torcular-fuzz.timer ~/.config/systemd/user/
    systemctl --user daemon-reload
    systemctl --user enable --now torcular-fuzz.timer

tools/fuzz-intake.sh <load|render> <artifact> replays an artifact once,
refuses inputs that still crash (those are release blockers), scrubs common
`/Info` metadata string values in place with tools/fuzz-scrub.py (same length
keeps xref offsets intact), replays the scrubbed copy, and copies it by
SHA-256 into fuzz/corpus/<target>/ and fuzz/regressions/<target>/.
