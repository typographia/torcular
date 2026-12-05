# torcular

The unified development workspace for [Torcular](https://github.com/coreseekdev/torcular):
the split crates and the vendored forks are git submodules, and the root
`Cargo.toml` patches each published git dependency to its local checkout, so
one checkout builds and tests the libraries together.

```sh
git clone --recurse-submodules https://github.com/typographia/torcular.git
cd torcular
cargo check --workspace
```

Update a crate in its own repository, then bump the submodule:

```sh
git -C crates/torcular-content pull
git add crates/torcular-content
```

The vendor submodules track their upstream fork's `torcular` branch:

```sh
git submodule update --remote vendor/lopdf
```

## Libraries split so far

`torcular-layout`, `torcular-syntax`, `torcular-display`,
`torcular-docmodel`, `torcular-typeset`, `torcular-content`,
`torcular-render`, `torcular-write`, `torcular-display-svg`,
`torcular-xfa`, `torcular-js`, `torcular-freetype`,
`torcular-harfbuzz` and `torcular-gpu`.

The three application shells stay in the
[workspace](https://github.com/coreseekdev/torcular): `torcular-cli`,
`torcular-gui` and `torcular-web`.  They are entry points, not libraries a
host would reuse.

## Vendor patches

The standalone vendor packages are patched to their submodules: `lopdf`,
`fax`, `pdf417`, `datamatrix`, `image`, `gif` and `tiff`.  `hayro`
and `tiny-skia` are multi-crate Cargo workspaces of their own, so their
submodules are reference checkouts and the engine resolves them from the pinned
forks.

Licensed under MIT OR Apache-2.0.
