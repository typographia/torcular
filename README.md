# torcular

The unified development workspace for [Torcular](https://github.com/coreseekdev/torcular):
the split crates and the vendored forks are git submodules, and the root
`Cargo.toml` patches each published git dependency to its local checkout, so
one checkout builds and tests the foundation together.

```sh
git clone --recurse-submodules https://github.com/typographia/torcular.git
cd torcular
cargo check --workspace
```

Update a crate in its own repository, then bump the submodule:

```sh
git -C crates/torcular-layout pull
git add crates/torcular-layout
```

The vendor submodules track their upstream fork's `torcular` branch:

```sh
git submodule update --remote vendor/lopdf
```

The five foundation crates and `lopdf` are patched to their local submodules.
`hayro` is a multi-crate Cargo workspace of its own, so the display crate still
resolves `hayro-jpeg2000` from its pinned fork; the submodule is a reference
checkout until the vendor workspaces get a local patch.

Only the foundation crates are split so far: `torcular-layout`,
`torcular-syntax`, `torcular-display`, `torcular-docmodel` and
`torcular-typeset`.  The remaining twelve crates stay in the
[workspace](https://github.com/coreseekdev/torcular) until their turn, and are
added here when they split.  The vendor submodules for the later crates are
already present.

Licensed under MIT OR Apache-2.0.
