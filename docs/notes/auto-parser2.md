# auto/parser2 — remaining parser partials and first-pass audit (2026-11-09)

Branch `auto/parser2`, based on merged `main` after `auto/parser`.

Scope: close P4 `IncrementalOffsetsShareTheHeaderBase` and P14
`FilterChainsBoundPredictorsAndStopAtImages`, then audit the first-pass parser
changes.  `docs/notes/spec-extraction.md` and `docs/notes/TODO.md` were not
edited.  Its matrix is stale for the rules below (it still shows 85
implemented / 15 partial); `tools/spec-status.py` reads the allium markers and
now reports **87 implemented, 13 partial, 0 missing, 0 violated, 0 unmarked**.

## Closed

| Rule | Gap | New status | Evidence | Regression tests | Files | Commit |
|---|---|---|---|---|---|---|
| `IncrementalOffsetsShareTheHeaderBase` | P4 | implemented | pdfium `fpdf_parser_utility.cpp:79-94`, `cpdf_syntax_parser.cpp:133`; pdf.js `document.js:1161-1170`, `xref.js:753` | `incremental_offsets_share_the_header_base`, `incremental_save_refuses_a_reconstructed_xref` | `vendor/lopdf/src/writer.rs`, `crates/torcular-syntax/src/lib.rs` | b12628b |
| `FilterChainsBoundPredictorsAndStopAtImages` | P14 | implemented | pdfium `fpdf_parser_decode.cpp:80-136,462-533`; pdf.js `parser.js:747-793`, `predictor_stream.js:27-46` | `filter_chains_stop_at_image_codecs`, `predictors_are_bounded_and_validated` | `vendor/lopdf/src/object.rs`, `src/filters/png.rs`, `src/error.rs`, `crates/torcular-syntax/src/lib.rs` | b12628b |
| `ObjectStreamIndexMatchesMemberIdentity` (audit) | P13 | implemented (strengthened) | pdfium `cpdf_object_stream.cpp:26-52,82-120` | `compressed_members_must_match_the_declared_index` (plus existing `object_stream_index_matches_member_identity`) | `vendor/lopdf/src/object_stream.rs`, `src/reader.rs`, `crates/torcular-syntax/src/lib.rs` | 882e71d |

## Implementation notes

### P4 — incremental offsets

- `IncrementalDocument::save_internal` writes the previous file bytes verbatim
  and then counted them from physical offset 0.  The reader strips bytes before
  `%PDF-` and keeps all xref offsets header-relative (`Reader::read`), so with a
  junk prefix the appended `startxref` and every appended object offset were
  `prefix_len` bytes too large.  The appended byte counter now starts at
  `previous_bytes.len() - header_offset`, using the same `%PDF-` search as the
  reader; `/Prev` was already the header-relative `document.xref_start`.
- A reconstructed xref sets `xref_start = 0` and there is no section to chain.
  `check_incremental_save_supported` now returns `ErrorKind::Unsupported` for
  an incremental save with non-empty previous bytes in that state.
- `torcular-write::save_edited` already falls back to a full save when the
  original has `xref_start == 0`, so the user-facing writer API is unchanged;
  direct lopdf callers get an error instead of silently writing an append
  without `/Prev`.
- Full (`Document::save*`) writes always start a new file at offset 0 and are
  unaffected.

### P14 — filter chains and predictors

- Decoding stops at the first image codec (DCT/JPX/JBIG2/CCITT, including the
  `DCT`/`CCF` aliases and any unknown name) and returns the decoded prefix,
  as pdfium's `PDF_DataDecode` does.  `decompressed_content`,
  `get_plain_content` and `decompressed_before_image_filter` share that path.
- The pipeline is validated first: every non-terminal filter must be a
  general-purpose decoder (Flate/Fl, LZW, ASCII85, ASCIIHex, RunLength,
  Brotli, Crypt).  A decoder after an image codec is rejected with the new
  `DecompressError::FilterChain` instead of being silently skipped (pdfium
  `ValidateDecoderPipeline`).
- `Stream::decompress()`/`decompress_inner` cannot strip an image codec from
  `/Filter` without mislabelling the partially decoded bytes, so it leaves
  such a stream untouched and returns `Unimplemented` as before.
- Predictor parameters: negative `/Columns`, `/Colors` or `/BitsPerComponent`
  are rejected (pdfium `GetAndCheckDecodeParams`); zero falls back to one
  sample (pdf.js `|| 1`); `columns*colors*bits` must fit pdfium's `INT_MAX-7`
  cap; predictor values other than 1, 2 and 10-15 are rejected; 0 and negative
  predictors mean no prediction (pdf.js `<= 1`).  `filters/png.rs` requires
  the input to hold one whole row before reserving the two row buffers, so a
  huge `/Columns` cannot force a multi-gigabyte allocation before failing.
- An empty `/Filter []` now decodes as raw content in `decompressed_content`
  too; previously that entry point returned an empty vector while
  `get_plain_content` returned the raw bytes.  pdf.js keeps an empty filter
  array's stream unchanged.

### Audit of first-pass changes

- `/Crypt` (P11) was re-read end to end: `crypt_filter_override` locates the
  `Crypt` position and its matching `/DecodeParms` entry (array element or
  single dictionary), `Identity`/unknown names resolve to Identity, `/EFF`
  selects the embedded-file filter, and `strip_crypt_filter` keeps the
  remaining filter/parameter arrays aligned.  No defect found beyond the
  ordering limitation already documented in `auto-parser.md`.
- Object-stream index path (P13) had a real gap: `load_objects_raw` inserted
  every parsed member keyed by its declared object number and only filtered by
  container, bypassing the declared index.  A type-2 entry pointing at the
  wrong position could therefore resolve through the bulk map (the on-demand
  `get_compressed_object` path was correct).  The bulk and encrypted paths now
  keep the declared position and require
  `Compressed { container, index }` to select exactly that member; members
  past a smaller `/N` are not addressable (pdfium `Init`), and negative
  `/N`/`/First` rejects the container (`IsObjectStream`).

## Decisions a human must make

1. **Unknown terminal filter.** pdfium treats any unknown filter name as an
   image codec and returns the data decoded so far; pdf.js warns and returns
   the stream unchanged.  Torcular returns the decoded prefix (pdfium data
   semantics).  This also means `decompressed_content` no longer errors with
   `Unimplemented` for an unknown terminal filter.
2. **Unknown predictor values.** The P14 gap text named "unknown predictors
   are ignored" as the defect, so the stricter pdf.js range (1, 2, 10-15) is
   the oracle; pdfium maps every value >= 10 to PNG and ignores the rest.
   Values 0 and negative remain "no prediction" because pdf.js does that.
3. **Incremental save of a recovered document.** Refusal lives in
   `IncrementalDocument`, not in `torcular-write`: the writer facade keeps its
   documented full-save fallback.  If the intended contract is a writer-level
   refusal instead, `save_edited` should surface the error rather than fall
   back.
4. **Re-encryption after decryption.** `/Crypt` is stripped when the payload is
   decrypted, so an incremental save re-encrypts a changed stream with the
   document default (the original named filter is not restored).  The bytes
   are correct for the filter metadata that is written, but a file whose
   `/StmF` is Identity and whose stream named `StdCF` is written in the clear.
   Preserving the name would require recording the per-object crypt override
   across decryption.
5. **Status matrix.** `docs/notes/spec-extraction.md` still has the old
   statuses/totals; regenerate it with `tools/spec-status.py` when the branch
   merges (it was left untouched per the branch brief).

## 2026-11-09 T3 skip audit (836-document corpus)

The debug-build T3 audit went from 89 skip rows to 5, and every remaining row
also fails in the pdfium oracle (`pdfium-dump` cannot open it). Release-build
timings replace the earlier 30 s "timeouts": `xfermodes` 3.0 s,
`xfermodes3` 3.2 s, `example_056` 2.2 s, `example_058` 4.1 s.

Fixed paths:

1. **Truncated predictor row** (`filters/png.rs`, `parser_aux.rs`).  The final
   PNG-predictor row is decoded from the bytes that exist, matching pdfium
   `PngPredictor`; dropping or zero-padding it loses the tail of the last
   cross-reference entry (`FRC_1_8.2.4__original`).  A short `/Index` body now
   resolves its complete leading records instead of rejecting the stream.
2. **Rebuild scan** (`reader.rs`).  Comments and strings are skipped, object
   headers are accepted at any token start, unterminated streams stop at
   `/Length` or `endobj`, and `trailer` may be followed by a comment before
   its dictionary.  Fixes `2_halftone`, `jetman_std(_fixed)` and
   `bug_511_jbig_null_crash`.
3. **Missing array bracket** (`parser/mod.rs`).  An array without `]` ends at
   the enclosing `>>`/`endobj` without consuming it, as pdfium's loose object
   parser does; `/Kids[8 0 R>>` no longer nulls the page tree.
4. **Identity crypt filters** (`document.rs`, `encryption.rs`, `reader.rs`).
   `/V` 4/5 with `/StmF` and `/StrF` both `/Identity` loads with no password
   check (pdfium `OnInit`, cipher `kNone`).  Content and strings stay
   plaintext, `/EFF` still names the embedded-file filter, and
   `was_encrypted()` keeps the writer's refusal.  Fixes
   `FRC_3.5_AuthEvent_EFOpen` and `FRC_3.5_CF_EFF_StdCF_Strf_Stmf_Identity`.
5. **Zero-length paths and standard operators** (`cpu.rs`, `interp.rs`).  A
   painted lone moveto is a no-op (pdfium's `AddPathObjectFromPoints`), and
   `Tf`, `i` and `ri` are no longer reported as unknown operators.  The
   round-cap dot for `m h S` already fell out of tiny-skia.

The 13 `page 1 not found` FRC annotation files were fixed by items 2–3 (their
page trees use concatenated objects or unterminated arrays), not by a
page-tree fallback.

### Decision to confirm

- **Readable-but-encrypted files.** Identity crypt-filter files are reported
  as `encrypted: yes (decrypted: yes)`, and the writer refuses them via
  `was_encrypted()`. pdfium exposes the same read/no-password behavior; if the
  product wants these files writable (the content is plaintext), the writer
  guard needs a separate "plaintext content" flag.

### Text-corpus follow-up

The full T2 run (836 documents) went from 418 pass / 0 fail / 418 skip to
494 pass / 0 fail / 342 skip.  Two files briefly failed after the recovery
changes: `1m_diff_lsjdf.pdf` and `1m_same_xxxx.pdf` append a newer revision of
object 8 (`(XXXX)`) after a damaged object whose `/Resources` value contains
the stray bytes `57a ((`.  The literal-string skip treated the unclosed `(`
as a string running to EOF, and the second `<` of the following `<<`
started a hex-string skip, so the appended revision disappeared.  Recovery
now resumes at the next byte when a string never closes and advances past
both bytes of `<<`; both files extract `XXXX` like pdf.js.  Regression test
`an_unterminated_string_does_not_hide_later_revisions`.
