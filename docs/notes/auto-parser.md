# auto/parser — parser/security rule closure (2026-11-09)

Branch `auto/parser`.  Scope: F14 and parser-security gaps in priority order.
`docs/notes/spec-extraction.md` and `docs/notes/TODO.md` were not edited; the
status matrix there is stale for the rules below and its totals
(59 implemented / 36 partial) no longer match `spec/*.allium`.
`tools/spec-status.py` reads the allium markers, which are current.

## Closed

| Rule | Gap | New status | Evidence | Regression test | Files | Commit |
|---|---|---|---|---|---|---|
| `MalformedToUnicodeSectionDropsOnlyThatSection` (fonts) | F14 | implemented | pdfium `cpdf_tounicodemap.cpp:50-63,145-259` | `malformed_to_unicode_section_drops_only_that_section`, `to_unicode_duplicate_codes_last_wins`, `to_unicode_usecmap_falls_back_to_adobe_collection` | `vendor/lopdf/src/parser/cmap_parser.rs`, `vendor/lopdf/src/encodings/cmap.rs`, `vendor/lopdf/src/encodings/data/Adobe-*-UCS2.bcmap` | b4b8914 |
| `StandardHandlerProbesAndTagsPermissions` | P9 | implemented | pdfium `cpdf_security_handler.cpp:213-233,467-497` | `standard_handler_probes_and_tags_permissions` | `vendor/lopdf/src/document.rs`, `vendor/lopdf/src/encryption.rs` | 9bd28a8 |
| `CryptFilterNameOverridesStreamCipher` | P11 | implemented | pdf.js `parser.js:728-735,868-880`, `crypto.js:824-831,1305-1352` (pdfium ignores `/Name`; pdf.js is the chosen oracle) | `crypt_filter_name_overrides_stream_cipher` | `vendor/lopdf/src/encryption.rs`, `vendor/lopdf/src/object.rs` | 0c73533 |
| `StreamLengthRecoveryStaysInsideTheObject` | P12 | implemented | pdfium `cpdf_syntax_parser.cpp:742-810`; pdf.js `parser.js:616-737` | `stream_length_recovery_stays_inside_the_object` | `vendor/lopdf/src/parser/mod.rs` | 61df336 |
| `RecoveryIgnoresTrailersInsideStreams` | P6 | implemented | pdfium `cpdf_parser.cpp:809-859` | `recovery_ignores_trailers_inside_streams` | `vendor/lopdf/src/reader.rs` | 7bdbfc7 |
| `ObjectStreamIndexMatchesMemberIdentity` | P13 | implemented | pdfium `cpdf_object_stream.cpp:23-101` | `object_stream_index_matches_member_identity` | `vendor/lopdf/src/object_stream.rs`, `vendor/lopdf/src/reader.rs` | 824d0eb |
| `HeaderToleranceIsReadWriteConsistent` | P16 | implemented | pdfium `fpdf_parser_utility.cpp:79-94`; lopdf `parser/mod.rs` lenient header | `header_tolerance_is_read_write_consistent` | `crates/torcular-syntax/src/lib.rs` | 824d0eb (folded into the P13 commit) |

## Still partial / untouched

- P4 `IncrementalOffsetsShareTheHeaderBase` — not attempted (time).
- P14 `FilterChainsBoundPredictorsAndStopAtImages` — not attempted (time).

## Implementation notes

- F14 section tolerance is a gate in the parser: a section whose declared
  count differs from its entries, or that contains an unparsable line, is
  dropped as a unit.  `from_sections` also drops a whole `bfrange` section
  that contains `end < start` or an empty destination, matching pdfium's
  `is_valid` gate.  The `usecmap` fallback reads the four pdf.js Adobe UCS2
  binary CMaps and resolves a miss by CID when the bf tables do not map the
  code.
- P9 normalisation happens in `EncryptionState::permissions()`; the raw `/P`
  is kept for key derivation (normalising it would break the file key), as in
  pdfium where `permissions_` is raw and `GetPermissions` masks.
- P11 decryption happens when the object is decrypted (before the filter
  chain), so a stream with `Crypt` at a non-first position is decrypted out of
  order.  pdfium accepts only a lone `Crypt`, so the common case is correct;
  full in-chain ordering (pdf.js) would need a decrypting `Stream` layer.
- P13 validates `/Type /ObjStm`, integer `/N` and `/First`, and index
  identity.  `/N` mismatches still only warn (pdfium accepts the available
  pairs); a missing/negative `/N` or `/First` is rejected.

## Decisions a human must make

1. **Data duplication.** The four `Adobe-*-UCS2.bcmap` files now exist both in
   `crates/torcular-content/data/cmaps/` and
   `vendor/lopdf/src/encodings/data/` (139 KiB).  The content copy predates
   this branch and is used for `/Encoding` CMap parsing.  Either make the
   content crate read the vendored copy or move the files to one shared
   location; that edit is outside this branch's ownership.
2. **Owner permission value.** `GetPermissions` applies the standard-handler
   mask even to the owner's `0xFFFFFFFF`, so the observable value is
   `0xFFFFFFFC`.  The rule text says "an owner authentication yields
   `0xFFFFFFFF`"; the implementation follows pdfium's mask order and the test
   asserts `0xFFFFFFFC`.  If the intended contract is the pre-mask value, the
   accessor should return the unmasked `Permissions::all()` instead.
3. **Status matrix.** `docs/notes/spec-extraction.md` still lists the old
   statuses and totals; regenerate it with `tools/spec-status.py` and update
   the prose totals (left untouched because the branch brief forbids editing
   it).
4. **P11 EFF test.** `/EFF` parsing is implemented, but no end-to-end fixture
   exercises an encrypted `/Type /EmbeddedFile` stream; a human fixture would
   confirm it against pdfium/pdf.js.
