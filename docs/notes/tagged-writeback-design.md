# Tagged PDF write-back design (translation)

Decision: **A — preserve `/StructParents` and MCIDs, replace the text but keep
the BDC/EMC markers** for the mono `--surgical` path.  B (drop tags) is a
downgrade, not fidelity; C (rebuild the structure tree from LayoutPage) is a
cross-crate project for a separate branch.

## Current state

- `clone_page_without_text` (translate.rs:96-132) copies only a page attribute
  whitelist and deliberately drops `/Annots` and `/StructParents`.  Dual pages
  therefore have no tags; `convert_dual_to_mono` (translate.rs:5837-5912)
  deletes source pages but leaves catalog `/StructTreeRoot`, producing dangling
  `/Pg` references.
- `strip_text_in_place` (translate.rs:277-354) keeps the page object,
  `/StructParents` and `/Annots`, and its `spliced_contents` (translate.rs:142-262)
  removes only show operators (`Tj/TJ/'/"`).  BDC/EMC markers survive but their
  marked content is emptied; translated overlay text is appended unmarked, so
  `text --order structure` cannot see it.
- Read side is complete: `torcular-content/src/structure.rs` parses
  `/StructTreeRoot`, `/RoleMap`, `/ParentTree`, `/StructElem`, `/MCID`;
  `structure_text_page` (textpage.rs) extracts in structure order;
  `LayoutPage.mcids` (layout.rs:801) and `Line.mcid_start/mcid_len`
  (layout.rs:760-777) carry MCIDs.  Write side has no structure-tree writer.
- Rules: ISO 32000-1 §9.6/§14.8; pdfium `cpdf_structtree.cpp:58-114` maps
  page `/StructParents` to a ParentTree array whose index is the MCID;
  pdf.js `struct_tree.js:267-303` requires `Nums`/`StructParents` to update
  tags.  Before coding, confirm whether an MCID must be unique within a page;
  if so, remove the emptied BDC/EMC pair when reusing it.

## Slice 1 scope

- mono `--surgical` only; dual clone remains untagged and says so in the report.
- `convert_dual_to_mono`: remove catalog `/StructTreeRoot` and `/MarkInfo`
  after deleting source pages; explicit downgrade, no dangling tree.
- `LayoutPage::line_mcid(&Line) -> Option<u32>`: `Some` only if the line has
  exactly one distinct MCID; otherwise `None`.
- `OverlayText.mcid: Option<u32>` (default `None`). When `Some(m)`,
  `write_overlay_body` emits `/P <</MCID m>> BDC … Tj … EMC` around the text;
  `None` keeps the current bytes.
- CLI fills `mcid` only when every source line carrying that MCID is in the
  translation selection; otherwise `None` and count `untagged_fallback_lines`.
- Report gains `tagged_lines` / `untagged_fallback_lines` and
  `translation_pages_tagged: false` for dual→mono.

## Fixtures and acceptance

- `structure.rs:561-649` `tagged_document()` fixture (BDC/MCID/StructParents,
  ParentTree, RoleMap, Alt); pdf.js `structure_no_parent_tree.pdf` and
  `structure_simple.pdf` cover K-walk vs ParentTree.
- `torcular text <out> --order structure` must read the translated line;
  `torcular structure <out> --json` still shows the P element/MCID.
- Non-tagged PDFs keep byte-identical output; strict 13/35 and raster gate
  stay green; `cargo test` for content/layout/write/cli.
- Once a tagged corpus PDF is used, check `Sønneland_2019.pdf` and
  `zh_file_structure.pdf`.

## Out of scope

- Nested BDC (`/Span`, `/ActualText`) stale after replacement; modifying
  StructElem attributes belongs to strategy C.
- Tagging dual clone pages; multi-MCID lines; a general structure-tree writer.
- Encrypted files and scripting.

## Status — slice 1 merged (2026-11-30)

Commit `ffa7550` (branch `tagged-a1`, recovered from a transient network
failure by `tagged-a1b`) was merged into `deps/parity-audit`.  The first
agent's 809-line uncommitted diff was preserved and completed, not rewritten.

- `LayoutPage::line_mcid()` returns `Some` only for a line with exactly one
  distinct MCID; `OverlayText.mcid` drives `/P <</MCID m>> BDC … EMC` in both
  `write_overlay_body` branches, and `None` keeps the old unmarked bytes.
- CLI fills `mcid` only when every source line carrying that MCID is
  translated; report gains `tagged_lines` / `untagged_fallback_lines`.
  `convert_dual_to_mono` removes catalog `/StructTreeRoot` and `/MarkInfo`
  and sets `translation_pages_tagged: false`.
- `text --order structure` on `structure_simple.pdf` reads all four translated
  lines (`TAGGED Heading 1`, `TAGGED paragraph 1.`, `TAGGED Heading 2`,
  `TAGGED paragraph 2.`); `structure --json` still shows MCIDs 0..3 and H1/P
  types; report shows `tagged_lines=4, untagged_fallback_lines=0`.
- Partial-translation fallback verified on `Sønneland_2019.pdf`: one MCID over
  eight lines with only one line translated -> `tagged_lines=0`,
  `untagged_fallback_lines=1`; non-tagged PDFs keep 0 BDC/EMC additions.
- Tests: layout 54+1, content 440+1+4, write 104, CLI 185+1 ignored; strict 13
  and 35-page mean 0.00524692 unchanged; raster gate 829/808/21/0.

Remaining out of scope: dual clone pages remain untagged, multi-MCID lines and
partially translated MCIDs fall back, nested `/Span`/`/ActualText` attributes
can go stale, and no general structure-tree writer was added (strategy C).
