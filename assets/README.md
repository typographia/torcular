# assets/

Engine data that is not Rust source and not a reference tree:

- `cmaps/` — predefined CMap resources (Adobe-GB1, Big5, Japan1, Korea1, ...),
  vendored with their upstream licences;
- `fonts/` — test fonts and any bundled fallback fonts, each with its own
  licence;
- `corpus/` — small hand-built PDFs used by the unit tests (the large corpora
  stay in `../refs/` and `../data/`).

Nothing here yet.  A file added here must have a licence note in its directory
or in `docs/03-licensing.md`.
