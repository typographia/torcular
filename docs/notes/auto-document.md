# auto/document — D9, D10, D14, D15 closure (2026-11-09)

Branch `auto/document`.  Scope: the remaining partial rules in
`spec/document.allium` not owned by another module.  All four are closed;
`document.allium` now has 15 implemented rules and no partial rule.

| Rule | Gap | Before | After | Commit |
|---|---|---|---|---|
| `StructureAssociationUsesParentTree` | D9 | partial | implemented | `63e82f0` |
| `LinkAnnotationsCoverActionForms` | D10 | partial | implemented | `15ab2ab` |
| `ReadingOrderIsPaintOrderWithLocalSort` | D14 | partial | implemented | `0b90d6a` |
| `DuplicatePaintIsFlaggedNotCollapsed` | D15 | partial | implemented | `0b90d6a` |

`tools/spec-status.py --strict` now reports implemented 63, partial 32,
missing 5, violated 0, unmarked 0.

## D9 `StructureAssociationUsesParentTree`

**New status:** implemented.

**Evidence:** pdfium `core/fpdfdoc/cpdf_structtree.cpp:60-118`
(`LoadPageTree`: page `/StructParents` -> number tree -> parent array,
array index is the MCID), `:137-188` (`AddPageNode`: `/P` walk, depth cap 32,
dedupe map); `core/fpdfdoc/cpdf_structelement.cpp:120-186` (`/Pg` inherits to
MCR/OBJR kids); pdf.js `src/core/struct_tree.js:943-1085` (`parse` uses
`ParentTree`), `:1088-1142` (`#parseWithoutParentTree` only when no parent
tree), `serializable` (Alt, then ActualText).

**Behaviour now implemented**

- `document_structure` records whether the root carries `/ParentTree`
  (`StructureTree::parent_tree_present`), even when the value is malformed.
- `parent_tree` values are `Vec<Option<StructureRef>>`; a null slot keeps its
  position because the array index is the MCID.  Nums/Kids and parent arrays
  may be indirect objects.
- `page_marked_content(document, tree, page)` reads the page `/StructParents`
  key, looks the array up in the parent tree, and returns the element named by
  each array slot.  An element is parsed and its `/P` chain walked with a
  depth cap of 32 and a visited object-id set, so cycles terminate.
- The `/K` down-walk is only the fallback when the document has no
  `/ParentTree` at all (pdf.js `#parseWithoutParentTree`).
- `/Pg` inherits from a structure element to MCR and OBJR kids that omit it.
- `/RoleMap` is resolved exactly one level.
- `alt_text` falls back to `/ActualText` when `/Alt` is absent; `actual_text`
  keeps its separate value.

**API change:** `page_marked_content` now takes `&Document` first and returns
owned `StructureElement` values.  The only in-tree callers were tests and the
new tests; no CLI or web code used it.

**Regression tests** (`crates/torcular-content/src/structure.rs`):
`parent_tree_drives_membership_when_k_has_no_mcid`,
`parent_tree_keeps_null_slots_as_mcid_gaps`,
`page_marked_content_falls_back_to_k_without_a_parent_tree`,
`alt_text_falls_back_to_actual_text`,
`role_map_resolves_exactly_one_level`,
`cyclic_parent_chains_terminate`,
`mcr_page_inherits_from_its_element`; existing
`page_marked_content_finds_the_page_elements` and
`interpretation_carries_the_marked_content_id` updated to the new signature.

**Human decision:** a present but incomplete `/ParentTree` now yields no page
membership (both references behave this way); a PDF whose ParentTree is
damaged no longer gets the `/K` repair path.  If robustness is preferred over
reference parity, the fallback could trigger when the parent-tree lookup
misses instead of only when the tree is absent.

## D10 `LinkAnnotationsCoverActionForms`

**New status:** implemented.

**Evidence:** pdf.js `src/core/catalog.js:1806-2020`
(`Catalog.parseDestDictionary`): precedence `/A`, else `/Dest` (possibly an
action dictionary), else `/AA /D` then `/AA /U`; action cases URI, GoTo,
Launch/GoToR, GoToE, Named, SetOCGState, JavaScript; destination dictionary
`/D` dereferenced.  pdfium `core/fpdfdoc/cpdf_action.cpp:20-44` (action type
table), `:77-96` (destination/file only for the matching action types),
`:132-186` (`Named`, JavaScript), `:228` (`JavaScript` string or stream).

**Behaviour now implemented**

- `LinkTarget` gained `NamedAction`, `JavaScript`, `Embedded` and
  `SetOCGState`; `Remote` covers `/GoToR` and `/Launch`, and `Page`/`Uri`/
  `Named` keep their meanings.
- `/A` URI, GoTo, GoToR, Launch, GoToE, Named, JavaScript and SetOCGState are
  all typed; no supported action falls through to `LinkTarget::None`.
- JavaScript payloads can be strings or streams (1 MiB decompression bound).
- Without `/A`, `/Dest` is used (a dictionary carrying `/D` is dereferenced;
  a dictionary carrying `/S` is treated as a malformed action dictionary),
  then `/AA /D`, then `/AA /U`.
- Remote integer destinations (`GoToR`/`GoToE`) are not bounded by this
  document's page count.

**CLI change (forced):** `crates/torcular-cli/src/main.rs` needed arms for the
new enum variants; JSON types are `action`, `javascript`, `embedded` and
`ocgstate`.

**Regression tests** (`crates/torcular-content/src/links.rs`):
`covers_named_javascript_gotoe_and_ocg_state_actions`,
`action_precedence_prefers_a_then_dest_then_aa`; existing
`reads_uri_and_internal_links` and
`resolves_named_destinations_name_tree_first` unchanged.

**Human decision:** pdf.js recovers an HTTP URL from
`app.launchURL(...)`/`app.launchURL`-style JavaScript and reports it as the
link URL; Torcular reports the script text instead.  Also, `SetOCGState`
object references are rendered as `"object/generation"` in the CLI, a format
choice rather than a reference-defined one.

## D14 `ReadingOrderIsPaintOrderWithLocalSort`

**New status:** implemented.

**Evidence:** pdfium `core/fpdftext/cpdf_textpage.cpp:1050-1120`: text objects
stay in content order, and same-baseline objects are inserted locally by x;
`ProcessTransformedTextObjects` emits them in that order.  pdf.js text content
items are emitted in operator/paint order.

**Behaviour now implemented**

- `build_lines` no longer applies a global top/left sort; lines stay in the
  order their first run was painted.
- Runs that share a baseline are still sorted locally along the writing axis
  (including the RTL reversal), which is the only reorder reference behaviour
  performs.
- Block reading order follows the paint order of each block's first line.

**Regression tests** (`crates/torcular-layout/src/lib.rs`):
`reading_order_follows_paint_order_not_visual_order`,
`same_baseline_runs_are_sorted_locally_by_writing_axis`.

**Human decision:** `spec/text-flow.allium` rule
`BlockKeepsColumnsAndReadingOrder` still states
`ReadingOrderOf(block) = VisualTopToBottomThenLeftToRight(lines)`.  With D14
the `block.lines` vector is paint-ordered, so a producer that paints
bottom-up will expose block lines bottom-first.  That rule should either be
read as a semantic expectation for ordinary producers or be amended to say
paint order; it is outside the six-file matrix and was left untouched.

## D15 `DuplicatePaintIsFlaggedNotCollapsed`

**New status:** implemented.

**Behaviour now implemented**

- `dedupe_overlapping` is renamed `flag_overlapping_duplicates`; it never
  drops a glyph.  A second glyph with the same font, size and text within
  0.7 pt of an earlier origin gets `GlyphFlags::paint_duplicate`, but both
  copies stay in `LayoutPage::glyphs`, in runs and in line text.
- `/ActualText` synthetics and whitespace are never flagged.
- The flag is read only by `tools/layout-diff.py` (`visible_text`) for the
  documented T1 glyph-geometry comparison; it does not alter layout output.

**Regression tests** (`crates/torcular-layout/src/lib.rs`):
`duplicate_paint_is_flagged_but_both_copies_stay`,
`actual_text_synthetics_are_not_flagged_as_duplicates`.

**Human decision:** none.  If a future consumer wants geometry collapse, that
consumer must document it, because the rule allows a collapse driven by the
flag but this implementation deliberately performs none.

## Verification

```
CARGO_TARGET_DIR=/home/nzinfo/.cargo/targets/torcular-wt-document \
  cargo test -p torcular-content -p torcular-layout -p torcular-web
CARGO_TARGET_DIR=/home/nzinfo/.cargo/targets/torcular-wt-document \
  cargo clippy -p torcular-content -p torcular-layout -p torcular-web \
  --all-targets -- -D warnings
CARGO_TARGET_DIR=/home/nzinfo/.cargo/targets/torcular-wt-document \
  cargo check -p torcular-cli
allium check spec/document.allium
tools/spec-status.py --strict
cargo fmt --all
```

Results: 120 content, 19 layout and 10 web tests pass; clippy is clean;
`allium check` reports no findings for `spec/document.allium`.

## Files

- `crates/torcular-content/src/structure.rs` — D9.
- `crates/torcular-content/src/links.rs` — D10.
- `crates/torcular-layout/src/lib.rs` — D14, D15.
- `crates/torcular-cli/src/main.rs` — D10 enum output arms (forced by the
  `LinkTarget` extension; no behaviour beyond formatting).
- `spec/document.allium` — status markers for D9/D10/D14/D15.
- `docs/notes/auto-document.md` — this note.

Commits: `63e82f0` (D9), `15ab2ab` (D10), `0b90d6a` (D14, D15), plus the
commit that adds this note and the spec markers.
