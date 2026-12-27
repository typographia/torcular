# torcular

The unified development workspace for Torcular, the PDF engine from
[Typographia](https://github.com/typographia): every crate, the vendored forks,
the specification, the acceptance tooling and the fuzz harness live here as
submodules or tracked files.  The original project overview, status and command
reference are kept in [README.project.md](README.project.md).

```sh
git clone --recurse-submodules https://github.com/typographia/torcular.git
cd torcular
cargo check --workspace
```

## Layout

`crates/` holds seventeen submodules: the fourteen libraries
(layout, syntax, display, content, docmodel, typeset, render, write,
display-svg, xfa, js, freetype, harfbuzz, gpu) and the three application shells
(cli, gui, web).

`vendor/` holds the nine upstream forks, each tracking its `torcular` branch:
lopdf, hayro, tiny-skia, gif, tiff, image, fax, pdf417, datamatrix.

`spec/` is the normative Allium set, `docs/` the architecture, acceptance,
licensing, roadmap and oracle notes, and `AGENTS.md` the operating rules.
`tools/` carries the oracle builders, corpus and pixel gates, translation
sweeps and performance lint.

## Supported platforms

- **Native**: Linux (`x86_64`) and Windows (`x86_64`); Windows native builds
  and tests run in CI.
- **Browser**: `wasm32-unknown-unknown` through `torcular-web`.
- **macOS**: explicitly **not supported**. No macOS native build, SDK setup,
  or CI job is provided; native macOS builds fail with a clear compile error.
  Browser wasm can still be produced from another host target.

## Trusted references

The reference trees are a sibling directory, not a submodule:

```sh
tools/refresh-refs.sh              # restore every tree pinned by refs.lock
tools/refresh-refs.sh engines/pdf.js
```

`refs.lock` records the commit and licence hash for every reference;
`TORCULAR_REFS` overrides the default `../refs` location.

## Fuzz corpus

The corpus is large and lives in
[typographia/torcular-fuzz-corpus](https://github.com/typographia/torcular-fuzz-corpus):

```sh
git clone https://github.com/typographia/torcular-fuzz-corpus.git fuzz/corpus
cargo fuzz run -p torcular-fuzz load
cargo fuzz run -p torcular-fuzz render
```

## Updating a crate

Commit in the crate's own repository, then bump the submodule:

```sh
git -C crates/torcular-content pull
git add crates/torcular-content
```

The vendor submodules follow the same rule:

```sh
git submodule update --remote vendor/lopdf
```

The five foundation crates, the rest of the crate graph and the standalone
vendor packages are patched to their local checkouts.  `hayro` and
`tiny-skia` are their own multi-crate workspaces, so they stay git
dependencies and their submodules are reference checkouts.

Licensed under MIT OR Apache-2.0.
