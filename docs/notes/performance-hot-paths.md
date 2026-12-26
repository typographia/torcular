# Torcular performance — measured hot paths

> See also: [[TODO]], [[production-gap-vs-pdfjs]], [[wasm-performance]] (the
> wasm/browser baseline: `tools/bench-wasm.sh`)

A first profiling pass on the read/render pipeline (2026-11-14).  The goals
were to remove accidental work rather than change the rendering model: every
change below keeps the same layout geometry and the same pixels.

## Corpus and method

Three documents from the pinned references:

| alias | file | shape |
|---|---|---|
| `PDF32000` | `refs/layout/docling/docling-parse/docs/PDF32000_2008.pdf` | 756 pages, 127k objects, object streams |
| `fundamentals` | `refs/layout/kreuzberg/test_documents/pdf/fundamentals_of_deep_learning_2014.pdf` | 61 pages, image-heavy slides |
| `case10` | `refs/layout/docling/docling-parse/tests/data/cases/case_10.pdf` | one page, 2,296 glyph forms sharing a 2,296-entry `/ExtGState` map |

`tools/bench.sh FILE...` times `info`, `layout dump`, `text` and `render`.
Times below are best-of-five wall clock on a shared 20-core Linux host;
absolute numbers move with host load, so the ratios are the useful signal.

## Results

| command | before | after | speed-up | peak RSS before → after |
|---|---:|---:|---:|---:|
| `PDF32000 info` | 0.95 s | 0.45 s | 2.1× | 296 MB → 222 MB |
| `PDF32000 text` (756 p) | 17.5 s | 1.76 s | 9.9× | 350 MB → 254 MB |
| `PDF32000 render` p1 | 0.98 s | 0.47 s | 2.1× | 298 MB → 222 MB |
| `fundamentals text` (61 p) | 0.99 s | 0.13 s | 7.6× | 243 MB → 118 MB |
| `fundamentals render` p1 | 0.80 s | 0.38 s | 2.1× | 159 MB → 118 MB |
| `case10 info` | 0.64 s | 0.01 s | 64× | 1.15 GB → 7 MB |
| `case10 text` p1 | 5.5 s | 1.4 s | 3.9× | 6.4 GB → 46 MB |
| `case10 layout` p1 | 0.8 s | 1.4 s | 0.6× | 1.08 GB → 40 MB |
| `case10 render` p1 | 54.7 s | 3.5 s | 15.6× | 6.4 GB → 92 MB |
| `fundamentals render` p1 | 0.80 s | 0.15 s | 5.3× | 159 MB → 45 MB |

Pixel checks: the new `case10`, `PDF32000` and `fundamentals` PNGs are
byte-identical to the pre-optimisation renders.  `torcular text` output is
byte-identical on both text corpora.

## What was slow

### 1. `Font` cloned on every `Tf`, `q` and text-show

`Font` owns `/Widths`, the simple-font text map, CID maps and Type3
char-proc tables.  `current_font`, `GraphicsState.font` and the form resource
maps held it by value, so every `Tf`, `q` push and `Tj` cloned those tables;
the profile showed 13% in `String::clone` and 17% in `Font` drop glue.

`crates/torcular-content/src/interp.rs` now stores `Arc<Font>` in the
interpreter, graphics state and form maps.  `page_fonts()` keeps its owned
return type for the writer.

### 2. Text extraction built a display list and decoded images

`torcular text`, `layout dump` and `search` only need glyph geometry, but
`Interpreter::for_page` decoded every image, shading and pattern and emitted
the full display list.  On `fundamentals` image inflation was 30% of text
extraction.

New `Interpreter::for_text[_with_search]` skips images, shadings, patterns,
colour-space parsing, glyph outlines and `DrawOp` emission.  Form XObjects are
still executed, so form text is preserved.  In that mode only `/ExtGState`
entries with a `/Font` override are parsed: alpha-only states cannot move a
glyph.  `text_mode_preserves_layout_geometry` asserts full and text layouts are
identical.  The CLI text/layout/search/translate paths and the web text-layer
path use it.

### 3. SipHash on every PDF dictionary lookup

`lopdf::Dictionary` used `IndexMap<Vec<u8>, Object, RandomState>`.  Dictionary
probes are the inner loop of the interpreter, and SipHash on byte-string keys
showed up as the largest self-time on the pathological form page.

`vendor/lopdf/src/object.rs` now uses `rustc_hash::FxBuildHasher`.  Insertion
order (and therefore serialisation order) is unchanged.

### 4. Repeated form resource maps

PGF/TikZ output can repeat one large `/Resources` dictionary on every glyph
form.  `case10` has 2,296 forms, each naming the same 2,296 ExtGStates;
parsing them per form produced 5.3M `ExtGState` values (≈3 GB).

`ResourceCache` interns parsed `ResourceMaps` by a structural fingerprint of
`/Resources`, confirmed with full `Dictionary` equality.  Only dictionaries
with at least one sizable child are interned, so ordinary pages do not pay for
the fingerprint scan.  A form now holds `Arc<ResourceMaps>`; the parsed map is
shared instead of copied.  `resource_cache_interns_equal_dictionaries` covers
the hit and miss paths.

### 5. Page-sized transparency-group buffers

The CPU renderer allocated a page-sized `Pixmap` for every transparency group
and composited it back at `(0, 0)`.  Each glyph form in `case10` is a
knockout group, so a tiny mark cost a full-page copy and blend.

`crates/torcular-render/src/cpu.rs` unions the child op bounding boxes (plus
the stroke/AA margin), clamps the region to the canvas, and allocates/copies
only that rectangle.  Groups covering ≥90% of the canvas keep the old
full-canvas path to avoid a pointless copy.  Knockout element buffers and
non-isolated backdrops use the same cropped region.
`a_small_knockout_group_copies_only_its_backdrop_region` covers the offset
backdrop path.

### 6. Every parsed dictionary lived in its own allocation

The first pass still left `case10` at ~1.1 GB.  The renderer no longer copied
the resource maps, but eager loading had already parsed and retained 2,296
copies of the same 2,296-entry `/ExtGState` dictionary.  That is roughly 1 GB
of duplicate `Vec<u8>` keys and `Object` values before rendering starts.

`vendor/lopdf` now stores `Dictionary` as `Arc<ObjectMap>` (copy-on-write), and
the loader optionally interns large structurally identical dictionaries as
they are parsed.  The intern table is capped at 4,096 entries and only
considers dictionaries with at least 16 entries, so normal pages keep their
old parse cost.  Because dictionaries are copy-on-write, `set`/`get_mut`
preserve value semantics: editing one object clones the map first.

Result: `case10 info` 1.15 GB → 122 MB, `text` 1.08 GB → 134 MB, `render`
1.15 GB → 195 MB.

### 7. The CLI kept the input file alive for the whole command

Even after parsing, `PdfFile` held the 93 MB source buffer while `text` and
`render` ran.  Read-only commands now `drop(file)` once the `Document` exists
(and after the encrypted-document password reopen).  The peak is then set by
the load itself, not by render-time allocations:

| case10 | before `drop(file)` | after |
|---|---:|---:|
| `text` | 134 MB | 121 MB |
| `render` | 195 MB | 121 MB |

The `case10` load peak itself is now ~121 MB: 93 MB source + ~28 MB unique
parsed objects/runtime.

### 8. Native on-demand reader (the wasm path, shared)

The web adapter already used `Reader::read_shell` + `Reader::get_object` and a
per-page object closure.  That logic now lives in
`crates/torcular-syntax/src/lazy.rs` as `LazyDocument`, with a native
`FileRangeSource` (`read(2)`-backed, 16 MiB fetch window).  It is the same
code path for native and wasm:

- `info` reads the shell, then materialises only `/Metadata`, `/PageLabels`,
  `/Outlines` and the `/Info` string values.
- `text`, `layout dump` and `render` build the closure of one page (skipping
  `/Kids` and `/Parent`), so unrelated pages are never parsed.
- Multi-page text scans keep the eager loader: re-fetching shared resources
  per page costs more CPU than it saves memory.
- `--eager` (or `TORCULAR_EAGER=1`) forces the whole-file loader when CPU time
  matters more than peak memory on a form-heavy single page.

On-demand results:

| command | eager | on-demand |
|---|---:|---:|
| `case10 info` | 0.5 s / 121 MB | **0.01 s / 7 MB** |
| `case10 text` p1 | 0.95 s / 120 MB | **1.4 s / 46 MB** |
| `case10 layout` p1 | 1.0 s / 121 MB | **1.4 s / 40 MB** |
| `case10 render` p1 | 3.1 s / 121 MB | **3.5 s / 92 MB** |
| `fundamentals render` p1 | 0.38 s / 118 MB | **0.38 s / 44 MB** |

Encrypted files now use the same shell path: `read_shell` resolves the
`/Encrypt` object through the window-aware reader, authenticates before
loading the page tree, clears pre-authentication range/object caches, and
decrypts normal sparse objects in `get_object` while leaving object-stream
members plaintext after their container is decrypted.  `PDF32000` (empty user
password) drops from 222 MB to **25–32 MB** for `info`/`text`/`layout`/`render`.

### 9. 8-bit image decode and ICC colour transforms

The image-heavy `fundamentals` render spent over half its time in
`decode_image_rgba` and the matrix/TRC ICC transform:

- The generic raw decoder extracted every sample **bit by bit**, even at
  8 bits per component, then re-evaluated `/Decode` per pixel.
- `IccTransform::apply` ran three input `powf` tone curves and three sRGB
  `powf` encodes per pixel.

The raw decoder now has an 8-bit fast path: direct byte samples, 256-entry
`/Decode` maps, palette maps and stencil-alpha maps built once, plus a
branch-light RGB/Gray/CMYK path when no decode/mask is present.  ICC images
use a static, profile-independent 18-bit sRGB encode table plus 256-entry
tone-curve tables.  A bit-packed "flat bucket" table replaces the three
neighbour lookups; only boundary pixels pay for the exact formula.  Output is
still byte-identical to the scalar path on the corpus.

| `fundamentals` render p1 | before | after |
|---|---:|---:|
| eager | 0.38 s | **0.19 s** |
| on-demand | 0.38 s / 118 MB | **0.13–0.15 s / 45 MB** |

Remaining profile: Flate inflate ~13%, the 8-bit RGBA expansion ~21%, ICC
table lookups ~20% and tiny-skia compositing ~10%.  Further ICC work folded
the D50->sRGB matrix into the profile matrix once per image and splits the
per-image loop into a matrix block and an encode block, so the arithmetic can
be scheduled without interleaved table lookups; the `apply_rgba` share fell
from ~37% to ~26%, and a 32-document ICC/color/image A/B render remained
byte-identical.

`pdfium_stretch` now reuses one vertical accumulator instead of allocating a
source-width buffer for every destination row.

`ToUnicodeCMap` now keeps single-code `bfchar` rows in per-length hash maps
instead of inserting one interval per character; range rows remain in the
interval map.  Reverse-map construction merges both.  On `fundamentals text`
the `ToUnicodeCMap::put` hotspot disappears and task-clock falls from
~250 ms to ~175 ms, with byte-identical text/layout output.

PNG output keeps the canonical encoder by default.  `--fast-png` (or
`TORCULAR_FAST_PNG=1`) selects zlib's fast level: pixels are identical, the
file is larger (305 KB vs 175 KB on `fundamentals` p1), and render is
0.10–0.12 s instead of ~0.14 s.  T7 remains on the canonical default.

`zip`'s pure-Rust zlib-rs backend is not enabled through flate2's features
(that would also change the PNG compressor's bytes through feature
unification), but its streaming `Inflate` API is now used directly for PDF
Flate streams; see below.

### 10. Text grouping and the ExtGState map

Two smaller allocation hot spots were removed while profiling the text and
form-heavy paths:

- `flag_overlapping_duplicates` keyed its map by cloned `(String, size,
  String)` tuples, copying font and glyph text for every glyph.  It now keys
  by borrowed `(&str, Coord, &str)` in a read-only pass and applies the
  `paint_duplicate` flags in a second pass.  `LayoutPage::group` fell from
  ~5.9% to ~4.8% of `PDF32000 text`; layout output is byte-identical.
- The `/ExtGState` table is now `FxHashMap` instead of `BTreeMap`.  Form
  entry pushes the form's map onto a scope stack instead of merging it with
  the parent, so nested forms never clone a 2,296-entry table.  The
  `BTreeMap::insert`/clone entries disappeared from the `case10` profile;
  text/layout/render output is byte-identical.
- `show_string` now moves the decoded glyph text (and the font name for
  single-character glyphs) into the layout glyph instead of cloning both.
- `encode_srgb` uses `x + 0.5` truncation instead of `roundf`; this removes
  the remaining libm round from the ICC table build and boundary fallback.

### 11. Streaming zlib-rs decompression and nearest-neighbour stretch

`vendor/lopdf` now decodes `/FlateDecode` through `zlib_rs::Inflate` in 64 KiB
chunks rather than flate2's `Read` adapter.  This keeps the partial-stream
tolerance of the old path, retries raw deflate on a corrupt zlib header, and
does not touch the PNG encoder.  On `fundamentals text` the inflate/memmove
profile share fell from ~37% to ~20%, with text/layout output byte-identical.

`pdfium_stretch` detects the one-exact-tap-per-axis case (nearest-neighbour
magnification) and copies source pixels directly instead of running the two
weighted passes.  The general weighted path still reuses its vertical
accumulator.

### 12. Parser and per-glyph allocations

The text profile was spread across the parser and allocator rather than one
large kernel.  Three allocation-heavy paths were removed:

- `record_glyph` collected `input.text.chars()` into a `Vec` for every glyph.
  It now walks a `Chars` iterator with `peek()` for the last-character check;
  invariant rounding (`font_size`, `tfs`, `trm`) moved out of the loop.
- `parser::real` validated with nom and then allocated/UTF-8-validated the
  number for `f32::from_str`.  Short PDF reals now parse digits directly into
  an integer mantissa and a power-of-ten scale; long mantissas keep the
  standard correctly-rounded fallback.
- `Dictionary::get_opt` replaces 46 `get(...).ok()` optional probes in
  `torcular-content`; a miss no longer builds `DictError::DictKey(String)`
  with UTF-8 lossy conversion.

`fundamentals text` task-clock is now ~165 ms (from ~250 ms before the
ToUnicode + parser work), and text/layout/pixel output is byte-identical.

### 13. Shared font names and glyph text

Each glyph carried an owned `String` for its font name and one for its text.
A page reuses a handful of font names and a few thousand distinct characters,
so both are now reference-counted and interned:

- `Font.base_name`, `GlyphInput.font`, `Glyph.font` and `TextRun.font` are
  `Arc<str>`; moving a font name into a ligature's last glyph is a pointer
  bump instead of a copy, and the rest of the ligature clones the `Arc`.
- `ContentInterpreter` interns one-character strings in an
  `FxHashMap<char, Arc<str>>`; repeated characters share a single allocation.
- `serde`'s `rc` feature keeps the JSON representation of all these fields as
  plain strings, so text/layout dumps are unchanged.

Workspace `fundamentals text` instructions fell from ~1.465e9 to ~1.435e9
(-2.0%).  Peak RSS is dominated by the page tree and is unchanged within noise
(~119 MB); the allocation win shows up as fewer malloc/free calls in the text
path.

### 14. Allocation-free single-character decoding

`Font::decode` returned a fresh `String` for every character code even though
almost every code maps to one Unicode scalar.  It now has a `decode_text`
core that returns a small `DecodedText`:

- `Char(char)` for the common single-BMP-unit `/ToUnicode`, CID and builtin
  encoding cases;
- `Shared(Arc<str>)` for `/Differences` entries (the per-font table now stores
  `Arc<str>`, so repeated codes share one allocation);
- `Owned(String)` only for ligatures, multi-codepoint mappings and legacy
  Shift-JIS/GBK decodes.

`record_glyph` interns `Char` values directly, and `decode_char` serves the
metrics/glyph-id paths that only look at the first scalar.  `decode()` remains
as the `String`-returning convenience wrapper.

### 15. Document-level font cache

The interpreter rebuilt every page's `/Font` resources from scratch, so an
embedded font program and its `/ToUnicode` CMap were fetched from the lazy
reader, inflated and parsed once per page.  On `fundamentals` this showed up as
zlib inflate, `ToUnicodeCMap::parse` and `push_reverse_mapping` at the top of
the per-page profile.

`FontCache` keeps parsed `Arc<Font>` values keyed by the font dictionary's
object id; the CLI shares one cache across the pages of `text`, `search`,
`translate` and verification.  The cache stops inserting after 256 fonts so a
pathological document cannot turn it into a memory leak.

Measured against `37a66f0`:

| workload | instructions | task-clock (min) |
| --- | ---: | ---: |
| fundamentals text (61 pages) | 1.441e9 → 0.977e9 (-32%) | 203 ms → 148 ms |
| PDF32000 text | 23.10e9 → 20.86e9 (-9.7%) | 2.30 s → 2.14 s |

Peak RSS is unchanged within 1 MB.  Text, layout and PNG output remain
byte-identical, and the writer/pixel/text corpus gates stay green.

### 16. Inline micro rounding and hashed duplicate keys

`record_glyph` converts text-space coordinates to millionths with
`(value * 1e6).round() as i64`.  On baseline x86-64 `f64::round` is a libm
call; `round_to_i64` now truncates toward zero with the hardware conversion
and adjusts one step when the fraction reaches a half.  The rare non-finite
or `|value| >= 2^63` inputs keep the standard `round()` fallback, and a test
compares the helper with `round()` over edge cases plus 4,096 pseudo-random
values.

`flag_overlapping_duplicates` keyed its seen-origins map with the default
SipHash hasher over `(&str, Coord, &str)`; `torcular-layout` now uses
`FxHashMap` for that lookup.

Against `61c1a10`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 20.87e9 → 19.80e9 (-5.2%) |
| fundamentals text (61 pages) | 970e6 → 948e6 (-2.3%) |

Text, layout and PNG output is byte-identical.

### 17. Layout grouping and line assembly

`LayoutPage::group` is the last text-side block that runs per page.  Its
work is now allocation- and table-light:

- `walk_invisible`, `is_blank` and the whitespace start/end checks answer
  ASCII text from bytes instead of decoding chars and walking the Unicode
  whitespace predicate.
- The combining-mark check skips `unicode-bidi` for ASCII, and the line-level
  RTL scan returns early for ASCII runs.
- `flag_overlapping_duplicates` stores the first origin inline in the map
  value, so only characters that recur at different positions allocate a
  list.
- Final run ordering uses `sort_by_cached_key`: the visual projection (which
  scans back over walk-invisible glyphs) was recomputed on every comparison.
- `logical_line_text` takes ownership of the joined run string, removing one
  String allocation and copy per line; the join preallocates its capacity.
- `Font.simple_text` and the substitute face's char/width tables use
  `FxHashMap`, removing SipHash from per-glyph lookups.

Against `9ba7389`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 19.80e9 → 18.87e9 (-4.7%) |
| fundamentals text (61 pages) | 953e6 → 922e6 (-3.3%) |

Text, layout and PNG output stays byte-identical.

### 18. Shared glyph matrices and fewer vector regrowths

`show_string` already computes the text rendering matrix and the
text-to-user matrix for the glyph box, and `record_glyph` computed both again.
`record_glyph_prepared` takes them from the caller; the public `record_glyph`
keeps its old computing wrapper.  The same pass also:

- reserves one glyph slot per character code in `show_string`, so a page with
  many `Tj` operations does not regrow the glyph vector repeatedly;
- preallocates the content-operation vector from the stream length in the
  lopdf parser, with the `many0` no-consumption and error semantics kept;
- starts each run's text with a small capacity instead of growing from one
  byte, and preallocates the run/line vectors conservatively.

Against `b17f436`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 18.87e9 → 18.63e9 (-1.3%) |
| fundamentals text (61 pages) | 934e6 → 926e6 (-0.8%) |

Text, layout and PNG output stays byte-identical.  A spatial-bucket variant of
duplicate detection measured slower and was dropped.

### 19. Reuse `to_micro` and skip zero-hypot columns

The millionth-to-integer conversion was still open-coded with `round()` in
the bbox, path, annotation, link, form and page-box readers.  All 55 sites now
call `to_micro`, so filled/stroked boxes on text-heavy pages no longer enter
libm once per corner; the two glyph boxes in `show_string` alone accounted for
eight calls per glyph.

`effective_size` and the layout line thresholds computed `hypot(a, b)` even
for unrotated text.  IEEE `hypot(a, 0)` is exactly `|a|`, so a
`column_length` helper returns `a.abs()` when the second column is zero and
keeps `hypot` for rotated/skewed text.

Against `7540e3e`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 18.63e9 → 18.50e9 (-0.7%) |
| fundamentals text (61 pages) | ~921e6 (unchanged within noise) |

Text, layout and PNG output stays byte-identical.  A specialized zero-left
bbox transform measured slower than the generic corner loop and was dropped.

### 20. Manual scanners for names, integers and strings

The lopdf token parsers drove short tokens through nom's `alt`/`many0`
machinery and then validated UTF-8 and called `from_str`:

- `name` scanned one byte per `many0` step and grew a `Vec`.  It now scans
  the regular-byte run once, copies it at exact size, and only enters the
  `#xx` decoding loop when an escape is present.
- `integer` no longer formats the token through `from_str`; digits accumulate
  in a `u64` with checked arithmetic, and only oversized values fall back to
  the standard parser for identical error/saturation behaviour.
- `literal_string`/`hexadecimal_string` now scan directly, handling octal and
  single-character escapes, `CR/LF/CRLF` normalization, nested parentheses
  with the same depth limit, and odd trailing hex digits.  Hex output keeps
  SipHash-free nibble decoding and a bounded initial capacity.

Against `76274a3`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 18.48e9 → 17.10e9 (-7.5%) |
| fundamentals text (61 pages) | 926e6 → 862e6 (-6.9%) |

All lopdf parser tests and the text/layout/pixel gates stay green; output is
byte-identical.

### 21. Direct unsigned-integer tokens

`unsigned_int` (object ids, xref offsets, generations) still parsed `digit1`
then validated UTF-8 and called `FromStr`.  It now accumulates into a `u64`
with checked arithmetic and converts through a small `UnsignedToken` trait
for `u16`/`u32`/`u64`/`usize`; overflow keeps the same `MapRes` failure.

Against `6dc3e27`, PDF32000 text instructions fall from 17.10e9 to 16.59e9
(-2.9%).  Fundamentals is unchanged within its run-to-run variance.  Output
stays byte-identical.

### 22. Character classes and whitespace runs

Two more token-scanner hot spots disappeared:

- `is_regular` was two slice `contains` calls for every name byte.  A
  256-entry const table answers it with one load; `is_whitespace` and
  `is_delimiter` are direct byte matches.
- `space` (object syntax, not content syntax) drove whitespace and comments
  through `fold_many0(alt(...))`.  It now skips whitespace in a byte loop and
  consumes a comment only when its terminating EOL exists, matching the old
  fold's stop-at-EOF behaviour.

Against `71cb295`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 16.59e9 → 15.84e9 (-4.5%) |
| fundamentals text (61 pages) | 876e6 → 861e6 (-1.7%) |

Output remains byte-identical.

### 23. First-byte dispatch for objects and operands

Both object grammars went through a ten-way `alt` for every token, so a
number first attempted `null`, `boolean`, a reference, and `real` before
reaching `integer`; a name attempted all of those before `name`.  A first-byte
dispatch now selects the single grammar:

- `/` name, `(` string, `[` array, `t`/`f` boolean, `n` null;
- `<` is a dictionary when followed by `<`, otherwise a hex string;
- digits prefer a reference in object syntax and then fall back to a number;
- sign/dot starts a number.

`number` scans once for a decimal point and then calls the existing `real` or
`integer` parser, so values and edge cases are unchanged.

Against `f235c14`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 15.84e9 → 14.81e9 (-6.5%) |
| fundamentals text (61 pages) | 861e6 → 809e6 (-6.0%) |

Text, layout and pixel output remains byte-identical.

### 24. Iterate fixed-width character codes in place

`Font::code_chunks` collected `bytes.chunks(code_len)` into a `Vec` for every
`show_string`, even though the caller only walks it once.  The per-code body
moved into `Interpreter::show_code`; fixed-width simple fonts now iterate
`bytes.chunks` directly, while embedded CMaps and legacy Shift-JIS/GBK keep
the collected path.

Against `9ca19a9`, PDF32000 text instructions fall 0.9%; fundamentals is flat
within noise.  Text, layout and PNG output stays byte-identical.

### 25. One map probe for duplicates and borrowed operators

`flag_overlapping_duplicates` used a `get` probe and then `entry` for every
non-duplicate glyph, hashing the `(font, size, text)` key twice.  A single
`entry` now answers the probe and inserts the new origin in one lookup.

`Operation.operator` changed from `String` to `Cow<'static, str>`.  The
content parser interns the 70-odd standard PDF operators as `'static`
strings; only unknown operators allocate.  Callers use `as_ref()` and the
writer's assignments use `.into()`.

Against `d7ca351`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 14.68e9 → 14.09e9 (-4.0%) |
| fundamentals text (61 pages) | 808e6 → 771e6 (-4.6%) |

Text, layout and pixel output stays byte-identical.

### 26. Skip duplicate marking for non-layout consumers

The paint-duplicate pass is read only by `layout-diff`'s glyph geometry; the
plain text, search and translate outputs never inspect `paint_duplicate`.
Skipping the ten-percent pass measured on PDF32000 text was therefore free:
`LayoutPage` grew
`group_without_duplicate_flags`, `Interpreter` grew a default-on
`set_duplicate_flags`, and the CLI turns it off for text/search/translate/
verify while `layout dump` keeps the full pass.

Against `14d7147`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 14.09e9 → 12.79e9 (-9.3%) |
| fundamentals text (61 pages) | 771e6 → 754e6 (-2.3%) |

Plain text, layout-dump JSON and PNG output all stay byte-identical.

### 28. Inline dictionary keys

`Dictionary` stored `IndexMap<Vec<u8>, Object>`, so every `/Type`, `/Font`,
`/Resources` … key allocated its own heap buffer.  The map is now
`IndexMap<PdfName, Object>`; `PdfName` implements `Borrow<[u8]>`, so the
existing `dict.get(b"Key")`, `contains_key`, `remove` and `hash` call sites
keep working with slices.

Against `8ccaa64` (name values only):

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 12.77e9 → 12.58e9 (-1.5%) | 247 MB → 228 MB |
| fundamentals text | 751e6 → 748e6 (-0.4%) | ~119 MB (flat) |

Text, layout and PNG output remains byte-identical.

### 29. Inline string objects

`Object::String` now holds a `PdfString` with the same inline/`Arc` split as
`PdfName`: short literals and hex strings live in the object, longer strings
share an `Arc<[u8]>`.  `as_str()` still returns `&[u8]`, and the content
interpreter keeps passing slices to `show_string`.

Against `419a0e6`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 12.58e9 → 12.32e9 (-2.0%) | 228 MB → 226 MB |
| fundamentals text | 748e6 → 744e6 (-0.6%) | ~119 MB (flat) |

Text, layout and PNG output stays byte-identical.

### 30. Stream page operations with reusable operands

`run_page` built the whole page's `Vec<Operation>` and every operand vector
before interpreting a single operator.  It now uses
`ContentOperations::next_into`, which parses one operation at a time into a
single reused operand vector; `operation_into` keeps the same grammar as the
eager `operation` parser (comments, inline images, operand and operator
errors).  Forms and annotation appearances still use the eager `run` path, so
their error handling is unchanged; page decode errors abort exactly as before
and callers discard the interpreter.

`run_operation` was split into a borrowed `run_operation_parts(operator,
operands)` wrapper, so the streaming path does not construct an `Operation`.

Against `d952260`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 12.33e9 → 12.01e9 (-2.6%) |
| fundamentals text | 744e6 → 688e6 (-7.4%) |

Peak RSS is unchanged; text, layout and PNG output stays byte-identical.

### 31. Comment fast path in operation streaming

`operation_into`/`operation` skipped leading comments through
`many0(terminated(comment, content_space))`, which ran the nom fold for every
operator even though comments are rare.  A first-byte `%` check now enters
the comment loop only when a comment is present, with the old
stop-on-incomplete-comment behavior preserved.

Against `d6d692d`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 12.01e9 → 11.94e9 (-0.6%) |
| fundamentals text | 688e6 → 680e6 (-1.2%) |

Output is byte-identical.

### 32. Saturating micro rounding

`round_to_i64` guarded every conversion with `is_finite()` plus a 2^63
range check before truncating.  The hardware float-to-int cast already
saturates at `i64::MAX`/`MIN`, which is exactly what `f64::round() as i64`
does for non-finite and out-of-range values, so the guard is redundant:
truncate, inspect the fraction, and use `saturating_add/sub(1)`.  NaN leaves
both comparisons false and returns zero; infinities are already at the
saturated extreme.

Against `b83a495`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 11.94e9 → 11.45e9 (-4.1%) |
| fundamentals text | 680e6 → 678e6 (-0.2%) |

The existing property test (edge cases plus 4,096 pseudo-random values)
confirms equality with `(value * 1e6).round() as i64`; all text/layout/pixel
gates and outputs remain byte-identical.

### 33. Per-show glyph metrics

A `Tj` advances its text matrix by pure translation, so the rendering
matrix's linear part, the effective font size and the raw Tfs are constant
for every glyph of one show operation.  `show_string` now computes those
once (`GlyphMetrics`) and passes them to `show_code`/`record_glyph`; only
`trm.e`/`trm.f` are converted per glyph.  The fallback recomputes when the
linear part is non-finite, where translation can change it.

Against `2dc699e`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 11.45e9 → 11.37e9 (-0.6%) |
| fundamentals text | 678e6 → 677e6 (-0.3%) |

Output stays byte-identical.

### 34. Run glyph-index capacity

New text runs started with `vec![index]`, so every run's glyph index vector
began at capacity one and grew through 2/4/8.  Starting at capacity 8 removes
those regrowth memmoves for the common word-length run.  Capacity 4 measured
slower; 8 is kept.

Against `b17aa22`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 11.37e9 → 11.30e9 (-0.6%) |
| fundamentals text | 677e6 → 675e6 (-0.3%) |

Output is byte-identical.

### 35. RC4 key schedule without modulo

The RC4 KSA computed `i % key.length()` for all 256 iterations.  It now
fills a 256-byte repeated-key buffer once and indexes it directly.  The
profile had the divide at the top of the KSA loop; this removes it from both
the division-free index walk and the repeated-key materialization.

Against `f191cc0`:

| workload | instructions |
| --- | ---: |
| PDF32000 text (RC4 encrypted) | 11.30e9 → 11.07e9 (-2.1%) |
| fundamentals text (unencrypted) | unchanged |

All text/layout/pixel output stays byte-identical.

### 36. Dictionary capacity for parsed objects

`inner_dictionary` started every parsed dictionary at capacity zero and grew
through the first handful of keys; `/Resources`, font and page dictionaries
all paid those rehashes.  Parsed dictionaries now reserve 4 entries.
Capacity 8 was 0.5% faster but added ~31 MB peak RSS (tiny dictionaries
over-allocated), so it was rejected; capacities 5–7 cost more memory for no
useful CPU gain.  Preallocating arrays was slower and was reverted.

Against `e47295c`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 11.07e9 → 10.95e9 (-1.0%) | 226 MB → 220 MB |
| fundamentals text | ~675e6 (flat) | ~119 MB |

Output is byte-identical.

### 37. Stream text and JSON output

The CLI used to retain every `line_text` result for the whole document in
`plain: Vec<String>`, then print it after all pages.  Plain text now goes
through one buffered writer as each page finishes; trailing page separators
are tracked as a pending-blank count so empty pages keep the exact old blank
line pattern.  `line_text` itself collapsed three allocations (run concat,
whitespace Vec, join) into one pass into one string.

`layout dump`, `text --map` and `text --json` now call
`serde_json::to_writer_pretty` on a buffered stdout lock instead of building
the complete JSON string and printing it.

Against `07711be`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 10.95e9 → 10.84e9 (-1.0%) | ~220 MB (flat) |
| fundamentals text | 675e6 → 671e6 (-0.6%) | ~119 MB |
| case10 layout dump | — | 39.8 MB → 36.8 MB |

All output stays byte-identical.

### 38. Run buffers shaped for real run lengths

Typical layout runs are 50–120 glyphs, not words: `TextRun.text` started at
16 bytes and the glyph index vector at 8, both regrowing several times per
run.  Text now starts at 128 bytes and glyph indices at 64; 128 indices was
slower (allocation/cache cost), so 64 is kept.

Against `1be7519`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 10.84e9 → 10.78e9 (-0.6%) |
| fundamentals text | ~671e6 → ~660e6 (~-1%) |

Peak RSS moves by under 1 MB and output stays byte-identical.

### 39. Skip joined line text and reuse page buffers

Three layout-side allocations/copies were removed for plain text runs:

- `Line::text` is the joined/bidi-reordered copy of the runs.  Plain
  text/search/translate read runs directly, so `LayoutPage::group_for_text`
  (via `Interpreter::set_line_text(false)`) skips that join entirely.
- `LayoutPage::reset` keeps the glyph and block vector capacities, and
  `Interpreter::for_text_with_search_and_fonts_on_page` reuses one page
  object across a document scan.  The CLI text loop feeds the finished page
  back in instead of allocating a fresh glyph/block vector per page.
- `axis_orientation` special-cases horizontal/vertical columns; the old
  path called `atan2`, `to_degrees` and `round` for every glyph even though
  ordinary pages are entirely axis-aligned.

Against `74622ed`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 10.78e9 → 10.55e9 (-2.1%) | 221 MB → 220 MB |
| fundamentals text | ~668e6 → ~662e6 (-0.9%) | ~119 MB |

Output stays byte-identical; `layout dump` still builds line text and still
runs the duplicate pass.

### 40. Advance the rendering matrix instead of recomputing it

Within a show operation the text matrix only translates.  `show_string` now
keeps the rendering matrix and text-to-user matrix locally; after each code
`record_glyph` returns its text-space advance, and both matrices advance by
the same `(dx, dy)` projection instead of rebuilding
`Ts × Tm × CTM` and `Tm × CTM` per glyph.

The first attempt scaled the rendering advance by Tfs again and broke
case10 geometry; the corrected update applies the text-to-user delta to both
translations.  Text, layout JSON and PNG output match the baseline again.

Against `492fe5a`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 10.55e9 → 10.50e9 (-0.4%) |
| fundamentals text | ~660e6 (flat within noise) |

A full `TextRef` arena for `TextRun.text` was prototyped and measured
slightly slower on PDF32000 (per-run range resolution outweighed the saved
allocations), so it was not kept.

### 41. Compact run text for text-only output

Text-only consumers were still paying for one run `String` plus a copy of
every glyph's text, even though they resolve lines from runs.  `build_runs`
now takes a `compact_text` mode (`group_for_text`): the run keeps an empty
`text` and records synthetic TJ spaces in a 128-bit mask.  `LayoutPage`
resolves a compact run lazily:

- `for_each_run_text` feeds glyph texts and synthetic spaces straight into
  the CLI's whitespace normalizer;
- `run_text` materializes on demand for the web/search bridges;
- runs longer than 128 glyphs materialize their text and fall back to the
  owned representation.

`layout dump` and web keep the full owned `TextRun.text`, so JSON shape and
behavior are unchanged.

Against `ad2375f`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 10.50e9 → 10.46e9 (-0.4%) | 220.8 MB → 219.9 MB |
| fundamentals text | ~660e6 (flat) | ~119 MB |

Output stays byte-identical.

### 42. Unroll the RC4 key schedule

The KSA has a strict dependency on the running `j`, but the loop branch is
independent.  Four unrolled `ksa_step!` invocations remove three quarters of
the loop-control instructions.  A keystream unroll was also measured
(another ~0.05%) and dropped to keep the code smaller.

Against `5d7446f`, PDF32000 text instructions fall 0.24%; unencrypted
workloads are unchanged and output stays byte-identical.

### 43. Search reuses pages and matches ASCII without allocation

The search command now reuses `LayoutPage` buffers across pages, like the
text loop.  The per-line lowercasing was also removed for ASCII: after
`line_text`, `contains_case_insensitive` compares windows with
`eq_ignore_ascii_case` instead of allocating a lowercased copy of every
line.  Non-ASCII queries keep the old `to_lowercase()` fallback.

Against `8b32c70`, `search PDF` on PDF32000 falls from 10.00e9 to 9.98e9
instructions (-0.2%) and drops ~0.2 MB peak RSS.  Text/layout/pixel output
is unchanged.

### 44. Reuse the RC4 key schedule within an object

Encryption transforms every string in an object with the same per-object
key, and each call used to run the KSA again.  `Rc4CryptFilter` now keeps a
one-entry thread-local cache of `(key, initial_state)`; a hit skips the
256-step key schedule and only copies the state.  PDF32000 text instructions
fall from 10.43e9 to 10.39e9 (-0.37%); output stays byte-identical.

### 45. Glyph text/font IDs with page tables

`Glyph` no longer stores two `Arc<str>`.  Text is a `GlyphText`:
`Char(c)` for the normal one-scalar glyph and `Id(u32)` only for the rare
multi-character entry; font names are `FontId`s into `LayoutPage::fonts`.
The tables are page-local, so `LayoutPage::reset` reuses their capacity
across pages.

- `record_glyph` stores `GlyphText::Char` directly; the old per-character
  text interning map is gone.
- The current font id is cached by `Arc` pointer per interpreter, so a `Tj`
  does not hash the font name per glyph.
- `layout dump` uses a custom `LayoutPage` serializer that resolves the
  tables back to the original `"text"` / `"font"` JSON strings.
- Layout grouping resolves text through inline helpers; ASCII invisibility
  now has a `char::is_ascii` fast path (this recovered most of the initial
  ID-table regression).

`Glyph` shrinks from 248 to 224 bytes (-10%).

Against `0d214d6`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 10.40e9 → 10.22e9 (-1.7%) | 220.4 MB → 219.7 MB |
| fundamentals text | 662e6 → 654e6 (-1.3%) | ~119 MB |

Text, layout JSON and PNG output is byte-identical.

### 46. Split paint data out of Glyph

`Glyph` kept `bbox_loose` and `render_mode` for every glyph even though only
layout dumps and paint/translation consumers need them.  Those fields now
live in a parallel `GlyphPaint` vector:

- `Glyph` is 192 bytes (was 224, originally 248);
- text/search/translate and rendering set `set_paint_glyphs(false)`, so the
  loose-box transform is skipped and no paint entry is stored;
- layout dump keeps the full vector and the custom serializer zips it back
  into `bbox_loose` / `render_mode`;
- `/ActualText` synthesis splices the parallel paint vector alongside the
  glyph range;
- page reuse retains the paint vector capacity when enabled.

Against `509b384`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 10.22e9 → 9.99e9 (-2.2%) | ~220 MB |
| fundamentals text | 654e6 → 648e6 (-0.9%) | ~119 MB |

Text, layout JSON and PNG output remains byte-identical.

### 47. Compact glyph side data and contiguous run ranges

`Glyph` kept `gid`, the full six-word rendering matrix and an
`Option<u32>` MCID even though text extraction only groups by the linear
matrix.  Dump-only data now lives in the existing parallel `GlyphPaint`
entry (`gid`, `trm_e`, `trm_f`), the MCID is stored as `0 = none,
otherwise id + 1`, and the core matrix is only `[a b c d]`.  The layout
dump zips the side table back into the original `gid`/`trm`/`mcid` JSON.

`TextRun` also stored a `Vec<usize>` for a glyph sequence that is always
contiguous.  It now stores `glyph_start` and `glyph_len`, serialized back
to the same JSON array through a `collect_seq` range.  This removes the
per-run `Vec::with_capacity(64)` allocation (512 bytes per run) and turns
glyph iteration into a sequential index range.

- `Glyph`: 192 → 168 bytes (-12.5%)
- `TextRun`: 160 → 144 bytes (-10%); no glyph-index allocation
- layout-only `GlyphPaint`: 40 → 56 bytes

Against `f1a9c78`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 9.99e9 → 9.89e9 (-1.0%) | 219.9 MB |
| fundamentals text | 655e6 → 644e6 (-1.7%) | ~118.6 MB |

Text, layout JSON and PNG output remains byte-identical.

### 48. Cheaper per-glyph matrix application

The hot glyph recorder applied a full affine matrix for three values that are
usually zero or axis-aligned:

- a zero `origin_offset` reads `trm.e/f` directly (horizontal text);
- a zero text rise stores `0` without applying the matrix;
- horizontal and vertical advances/pen displacements use only their
  non-zero matrix column, keeping the same `+ e - e` rounding as `apply_xy`.

Against `420d5c9`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 9.89e9 → 9.80e9 (-0.9%) |
| fundamentals text | 649e6 → 640e6 (-1.4%) |

Text, layout JSON and PNG output remains byte-identical.

### 49. Axis-aligned bbox transform

`transform_bbox` applied the matrix to four corners.  When `b == 0 && c == 0`
(the ordinary upright text case) the x and y ranges are independent, so two
corners suffice and the other two matrix applications disappear.  Rotated
text keeps the four-corner path.

Against `e42bd36` (alternating A/B runs):

| workload | instructions |
| --- | ---: |
| PDF32000 text | 9.78e9 → 9.75e9 (-0.3%) |
| fundamentals text | neutral |

Text, layout JSON and PNG output remains byte-identical.

### 50. Per-show glyph styles and flat line runs (T2)

`LayoutPage` no longer stores a full 168-byte `Glyph` per character.  The hot
record is `GlyphCompact`:

- constant per-show fields (`font`, `font_size`, `tfs`, `trm`, `text_object`,
  `mcid`, `rise`, `vertical`) live once in `LayoutPage::styles`;
- the MCID is part of the style; text is a single `u32` (scalar or table id);
- six boolean flags are packed into one byte;
- origin/advance/pen are exact `i64` values (no lossy narrowing);
- the tight box is stored relative to the origin;
- precomputed text predicates (blank/invisible/leading/trailing space) remove
  repeated Unicode checks from grouping.

`GlyphCompact` is 96 bytes (was 168, -43%).  The full `Glyph` type remains as
a materialized view for tests/tooling; the page stores the compact record.

Line runs are now flat too: `LayoutPage::runs` owns all `TextRun`s and a
`Line` stores a contiguous `run_start`/`run_len` range.  This removes the
per-line `Vec<TextRun>` allocation.  The serializer reconstructs the original
`"runs": [...]` arrays.

Alternating A/B against `05b1e6e`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 9.75e9 → 9.78e9 (+0.3%) |
| fundamentals text | ~648e6 → ~646e6 (-0.3%) |

The instruction count is effectively neutral; the gain is storage density and
allocation removal, not raw text speed.  Peak RSS is dominated by the parser
and document caches, so it stays ~220 MB.  A 64-byte target would require
narrow i32 geometry.  A narrow prototype (`GlyphCompact` 52 B, page-relative
i32 origin/advance/pen/bbox) was measured and rejected: it was ~0.4% slower
than the i64 version, and without a wide fallback it corrupted reading order
on pages whose coordinates overflow i32.  Exact i64 geometry was kept.

Text, layout JSON and PNG output remains byte-identical.

### 51. Precomputed style metrics

`GlyphStyle` now also stores the text-axis size and normalized axis, computed
once when the style is interned:

- `size_h = hypot(trm[0], trm[1])`
- `size_v = hypot(trm[2], trm[3])`
- `axis = normalize(trm[0], trm[1])`, or the fixed vertical axis

Run grouping previously recomputed `hypot` and the axis division for every
glyph and again for every chunk boundary.  The style form removes that work
from both `build_runs` and `build_lines`.

Against `0d2084d`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 9.78e9 → 9.68e9 (-1.0%) |
| fundamentals text | ~648e6 → ~648e6 (neutral) |

Text, layout JSON and PNG output remains byte-identical.

### 52. GlyphCompact reaches 64 bytes

The tight box moved out of the hot record into a parallel `LayoutPage::bboxes`
column.  `build_runs` only needs text/origin/advance/style/flags, so the hot
glyph is now one cache line:

- `GlyphCompact`: 96 -> **64 bytes**
- tight boxes: separate `Vec<Rect>` column, still exact i64
- `run_bbox` and layout serialization read the parallel column

Against `d041e07`: instructions are neutral; PDF32000 text stays ~9.68e9 and
fundamentals ~64x e6.  The gain is the one-cache-line hot scan and the smaller
glyph record.  Text, layout JSON and PNG output remain byte-identical.

### 53. Allocation-free line run sorting

`Line::runs` sorting used `sort_by_cached_key`, which allocates a key vector
for every line.  Run lists are usually one to three entries, so a plain
`sort_by` with the existing projection comparator is both allocation-free and
slightly faster.  Output order is unchanged because the comparison key and
stability semantics are the same.

### 54. Rejected: per-glyph decode cache

A 256-entry direct-mapped cache of `(font pointer, code, length) -> char`
was added around `Font::decode_text`.  It removed repeated ToUnicode lookups
on simple fonts but cost more than it saved:

| workload | instructions |
| --- | ---: |
| PDF32000 text | +0.5% |
| fundamentals text | -1% |

Simple-font decoding is already a table lookup; the cache probe and key
construction dominate.  The cache was removed.  A useful decode cache would
need to live in the font and be built once at load time, not probed per glyph.

### 55. Rejected: operand-less operator shortcut

A first-byte check in `operation_into` bypassed the operand parser for
operators such as `q`, `Q`, `BT`, `ET`, `f`, `S`.  The branch cost more than
the avoided failed parse:

| workload | instructions |
| --- | ---: |
| PDF32000 text | +0.4% |
| fundamentals text | +0.5% |

The shortcut was removed.  The general operand loop is already cheap for
zero-operand operators.

### 56. Flat line MCID ranges

`Line` no longer owns a `Vec<u32>` of marked-content ids.  All line MCIDs live
in `LayoutPage::mcids`; a line stores `mcid_start`/`mcid_len`.  Tagged
documents no longer allocate one small vector per line, and untagged lines
carry no vector at all.

PDF32000 text instructions: 9.67e9 -> 9.65e9 (~0.2%).  Text, layout JSON and
PNG output remain byte-identical.

### 57. Inline the show/record chain

`show_code` and `record_glyph_prepared` now carry `#[inline]`.  The compiler
fuses the per-code matrix calculation, glyph creation and text-matrix advance
into `show_string`, eliminating the large `GlyphInput` argument setup and two
call boundaries from the hot path.

Against `de5cc28`:

| workload | instructions |
| --- | ---: |
| PDF32000 text | 9.67e9 -> 9.57e9 (-1.0%) |
| fundamentals text | ~648e6 -> ~645e6 (-0.5%) |

Text, layout JSON and PNG output remains byte-identical.

### 58. Shared empty dictionary

`Dictionary::new()` allocated a fresh `Arc<IndexMap>` for every empty
dictionary.  It now returns a shared static empty map; mutation goes through
`Arc::make_mut` as before.  This removes the allocation for empty dictionaries
without changing dictionary layout or lookup.

This is the first small step of the object-arena work; a full `Object` arena
would still be needed for the larger parser allocation share.

### 59. Inline dictionary accessors

`Dictionary::has`, `get_opt` and `set` are hot across the lopdf/torcular crate
boundary.  They are now `#[inline]`, allowing lookups and parser insertions to
inline into the caller.  PDF32000 text instructions fall a further ~0.1%.

### 60. Dense ObjectStore for indirect objects

`Document.objects` was a `BTreeMap<ObjectId, Object>`.  PDF object numbers are
small and dense, so every insert allocated a tree node and every lookup paid
O(log n).  It is now a flat `ObjectStore`: a `Vec<Option<(ObjectId, Object)>>`
indexed by object number, with the generation beside the value.  Iteration
remains ordered by `ObjectId`, matching the old map for writers and xref
processing.

Against `bb76a6d`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 9.68e9 → 9.47e9 (-2.2%) | 220 MB → 212.8 MB |
| fundamentals text | ~648e6 → ~642e6 (-1%) | ~119.7 MB |

Text, layout JSON and PNG output remains byte-identical.

### 61. Inline axis-aligned bbox transform

`transform_bbox` is now `#[inline]`; its axis-aligned two-corner fast path is
emitted directly into `show_code`, removing a call from the hottest glyph
loop.  PDF32000 text instructions fall a further ~0.1%.

### 62. Inline small dictionaries

`Dictionary` storage is now an enum:

- up to 8 entries: `Vec<(PdfName, Object)>` with linear lookup;
- larger: the existing `IndexMap`.

`set` updates an inline entry in place, appends while small, and promotes to
the map only on the ninth entry.  Empty dictionaries still share a static
allocation.  Iterators cover both representations without boxing.

Against `a407966`:

| workload | instructions | peak RSS |
| --- | ---: | ---: |
| PDF32000 text | 9.67e9 → 9.11e9 (-5.8%) | 220 MB → 200.5 MB |
| fundamentals text | ~650e6 → ~642e6 (-1.2%) | ~119 MB |

Text, layout JSON and PNG output remains byte-identical.

### 63. Skip per-glyph vertical/mcid work when unused

`show_code` filled `w_vertical` and `mcid` for every glyph even though
horizontal text never reads the vertical width and a pre-interned style
already owns the MCID.  Both are now computed only on the paths that use them.

Against `989909a`: PDF32000 text 9.11e9 -> 9.07e9 (-0.5%), fundamentals
~642e6 -> ~637e6 (-0.8%).  Output is unchanged.

### 64. Rejected: multi-entry RC4 cache

An 8-slot thread-local KSA cache was tried to cover alternating per-object
keys.  PDF32000 text regressed 0.3%: key comparison and slot churn cost more
than the single-entry cache's misses.  The one-entry cache is retained.

### 65. Rejected grouping/text-output experiments

Two follow-ups were measured and removed:

- storing each run's union bbox in `TextRun` (computed during run building)
  made PDF32000 0.3% slower: the larger run records and per-glyph unions cost
  more than the later one-pass bbox walk;
- an ASCII byte fast path in CLI `line_text` regressed by 0.7%: the per-piece
  ASCII check and byte loop cost more than pushing decoded chars;
- precomputing the perpendicular bbox offsets in `show_string` regressed by
  0.2%: the extra option/branch costs more than two matrix multiplies.

Grouping and text output keep their previous implementations.

### 66. Inline core parser scanners

`space`, `name`, `unsigned_int` and `literal_body` are now `#[inline]`.
These four scanners dominate the remaining parser frames, and inlining them
into the object/dictionary/content loops removes call boundaries without
changing any parsing rule.

Against `961a2f5`: PDF32000 text 9.07e9 -> 9.01e9 (-0.6%).  Output is
unchanged.

### 67. Hand-written dictionary key scanner

`inner_dictionary` no longer drives `fold_many0` over a
`terminated(name, space)` pair.  It loops directly over the dictionary bytes
and uses a new `dictionary_key` scanner that builds `PdfName` from the
borrowed key slice, falling back to the escaped-name path only when `#xx`
appears.  Inline-image dictionaries terminate at the `ID` operator.

Against `74be672`: PDF32000 text 9.01e9 -> 8.93e9 (-0.9%),
fundamentals ~639e6 -> ~628e6 (-1.7%).  Output is unchanged.

### 68. Rejected: hand-written array loop

Replacing `many0(_direct_object)` with a direct array loop improved PDF32000
by 0.6% but regressed fundamentals by 1.7%; the per-item delimiter checks and
duplicate spacing dominate on number-heavy arrays.  The combinator is kept.
A future array fast path should specialise number/reference arrays rather than
replacing the generic object loop.

### 69. Single-pass integer numbers

`number` used to scan the digit run only to decide integer vs real, then call
`integer`, which scanned the same digits again.  It now accumulates the
integer value during the dispatch scan and returns directly for the common
finite-integer case; reals and overflow still take the existing paths.

Against `a5a2270`: PDF32000 text 8.93e9 -> 8.86e9 (-0.7%).  Output is
unchanged.

### 70. Inline number and operand scanners

`number`, `real`, `boolean`, `null`, `operand_value` and `operand` are now
`#[inline]`.  This removes call boundaries from the content operand loop and
the array/dictionary value dispatch.

Against `e39cee7`: PDF32000 text 8.86e9 -> 8.85e9 (~0.1%), fundamentals
~640e6 -> ~633e6.  Output is unchanged.

### 71. Rejected: numeric-array pre-scan

A fast path detected `[digits/whitespace/sign/dot...]` arrays and parsed them
without the generic object loop.  The detection scan cost more than the saved
dispatch: PDF32000 regressed ~0.4%, fundamentals were neutral.  The generic
array parser is kept.

### 72. Hand-written xref table scanner

The classic xref table no longer drives `fold_many1`, `pair`,
`separated_pair`, `many0` and `delimited`.  A direct loop reads subsections,
parses exactly `count` entries with `xref_entry`, and preserves the strict
20-byte and non-strict 19-byte EOL forms.  Free entries still shadow older
live entries by insertion order.

Against `eab79e2`: PDF32000 text 8.85e9 -> 8.77e9 (-0.9%);
fundamentals ~633e6 (neutral).  Output is unchanged.

### 73. Borrowed name values

Name objects in content streams and direct objects now use `name_pdf`, which
builds `PdfName` directly from the borrowed token slice.  The old path parsed
into a `Vec<u8>` and then copied it into `PdfName`.  Escaped `#xx` names still
use the generic name parser.

Against `d85657e`: PDF32000 text 8.77e9 -> 8.68e9 (-1.0%); fundamentals is
neutral.  Output is unchanged.

### 74. Borrowed literal strings

Plain `(...)` literal strings no longer allocate an intermediate `Vec<u8>`.
A fast scanner finds the closing `)` when the body has no escapes, nested
parentheses or line breaks and feeds the borrowed slice directly to
`PdfString::new`.  Escaped/nested strings keep the existing decoder.

Against `90b8a0b`: PDF32000 text 8.68e9 -> 8.55e9 (-1.5%);
fundamentals ~635e6 -> ~627e6 (-1.3%).  Output is unchanged.

### 75. Rejected: inline hex-string buffer

A stack-buffer fast path for `hexadecimal_string` avoided the intermediate
`Vec` for short hex strings and spilled to a Vec for long ones.  It was
neutral on PDF32000 (+0.1%) and slightly worse on fundamentals; hex strings are
not hot enough.  The existing decoder is kept.

### 76. Specialised content operand loop

`operation_into` now handles the three dominant operand kinds directly:
names, literal strings and numbers.  Each uses its borrowed/single-pass parser
and a new inline `skip_content_space`; arrays, dictionaries and other objects
fall back to `operand`.  This removes two dispatch layers from the hottest
`Tj`/`TJ` argument loops.

Against `92662a3`: PDF32000 text 8.55e9 -> 8.49e9 (-0.7%),
fundamentals ~627e6 -> ~622e6 (-0.8%).  Output is unchanged.

### 77. Rejected: per-object derived-key cache

Caching the MD5-derived RC4 key for the previous `ObjectId` avoided repeated
key derivation for multiple strings in one object, but the key comparison and
Vec clone were neutral on PDF32000 (+0.1%) and only slightly better on
fundamentals.  The derived-key cache is not retained; the KSA cache remains.

### 78. Hand-written content-stream tokenizer

`operation_into` now has a fully hand-written fast path for content streams:
it scans operands directly (names, literal strings, numbers, booleans, null,
arrays and dictionaries) and scans operators with a byte loop.  Inline images
(`BI`) and malformed/unsupported input fall back to the nom implementation.

Against `ae48709`: PDF32000 text 8.49e9 -> 8.38e9 (-1.3%);
fundamentals is neutral.  Output is unchanged.

### 79. Hand-written direct-object parser

`_direct_objects` / `_direct_object` now use a direct value parser covering
names, literal and hex strings, numbers, references, booleans, null, arrays
and dictionaries.  Reference detection is a bounded lookahead; malformed or
large inputs still fail through the existing error paths.

Against `dd077b6`: PDF32000 text 8.38e9 -> 8.27e9 (-1.4%);
fundamentals is neutral.  Output is unchanged.

Remaining nom users are stream/object-stream/xref-stream parsing and the
CMap parser; the next removal step is the stream/indirect-object path.

### 80. Hand-written stream and indirect-object parsing

The stream path now uses the direct dictionary/value parser and scans the
`stream`/EOL/`endstream` boundaries with slices.  Object headers (`N G obj`)
are parsed manually as well.  Length recovery and strict/non-strict error
handling are unchanged.

Against `0cc21fc`: PDF32000 text 8.27e9 -> 8.18e9 (-1.1%);
fundamentals ~622e6 -> ~619e6.  Output is unchanged.

Remaining nom users: object-stream/xref-stream parsing, header/trailer, and
CMap parsing.

### 81. Content collection without nom

The one-shot content collector and `ContentOperations::next` now drive the
hand-written tokenizer directly instead of wrapping `operation` in nom loops.
No performance change, but this removes nom from the content-stream path
except the inline-image fallback.

### 82. Hand-written inline images

Inline image dictionaries, `ID`/separator, data framing and `EI` recovery are
now scanned manually; the nom path is gone from content streams entirely.
Instruction count is unchanged, but `nom` is no longer needed for inline
images.

### 83. Hand-written header and binary mark

PDF header/version recovery and the binary-mark line are now scanned directly.
The trailer and xref-stream fallback still use the existing parser.

### 84. Hand-written trailer and xref selection

`trailer` now uses the direct dictionary parser, and `xref_and_trailer` tries
the classic xref/trailer path then the xref-stream object without a nom `alt`.
All incremental/object-stream tests pass again after keeping the original
fallback order.

### 85. Hand-written CMap parser

The ToUnicode/CMap parser no longer uses nom.  A tolerant token scanner and
direct section parsers cover codespace ranges, bfchar, bfrange, declared
counts, `usecmap` and metadata skipping.  Target strings now decode proper
UTF-16BE units.

Against `e8356ba`: PDF32000 text is neutral; fundamentals improves to
~613e6.  Output is unchanged.

nom now remains only in `parser/mod.rs`; the CMap module is dependency-free.

### 86. Hand-written xref start

`startxref`/offset/`%%EOF` parsing is now direct.  It must consume the EOL
after the keyword before parsing the offset, and only trim literal spaces
around the number; trimming all whitespace broke incremental/xref-stream
offsets.

### 87. nom removed from lopdf

The remaining parser helpers now use local `ParseErr`/`NomError` types and
direct scans: eol/comment, hex chars, booleans/null, array/dictionary
wrappers, content whitespace/operators and the inline-image fallback.  The
`nom` dependency is gone from `vendor/lopdf/Cargo.toml` and `Cargo.lock`.

Against `6eb3f2c`: PDF32000 text 8.18e9 -> 8.16e9 (~0.2%); fundamentals
~613e6 (neutral).  Output is unchanged and all workspace tests pass,
including object-stream/incremental/range-source coverage.

### 88. Short-number fast path

Integers up to 18 digits now use a wrapping accumulation loop and return
directly; longer values fall back to the checked parser.  `unsigned_int`
shares the same short path.  `dictionary_key` delegates to `name_pdf`.

Against `17b1f99`: PDF32000 text 8.16e9 -> 8.07e9 (-1.1%);
fundamentals ~613e6 -> ~606e6 (-1.1%).  Output is unchanged.

### 89. Rejected: per-page 256-entry simple-font tables

Building a 256-code decode table for every simple font on each page was much
slower: PDF32000 text rose 8.07e9 -> 8.30e9 (+3%).  The table must live with
the font and be built once at load time, not per page; the experiment was
removed.

### 90. Rejected: font-level 256-entry decode table

Building the simple-font decode table once per `Font` was still slightly slower:
PDF32000 text 8.07e9 -> 8.09e9.  Most simple-font decodes are already a direct
table lookup, so the 256 decode calls at load time are not amortized in these
documents.  Removed.

### 91. Dense XrefStore

`Xref.entries` is now a dense `XrefStore` indexed by object number instead of
a `BTreeMap`, mirroring the document ObjectStore.  Lookup, insertion and
ordered iteration keep the same semantics; Rayon iteration is supported.

Against `f8ac4d8`: PDF32000 text 8.07e9 -> 7.78e9 (-3.6%);
fundamentals is neutral.  Output and all object-stream/incremental tests are
unchanged.

### 92. Single-pass reference detection

Direct-object values on a digit now use one scanner that both detects and
parses `N G R`; the previous bool pre-scan followed by a second parse is gone.
Numbers that are not references still fall back to the number parser.

Against `1a2bd57`: PDF32000 text 7.78e9 -> 7.70e9 (-1.0%);
fundamentals is neutral.  Output is unchanged.

### 93. Rejected: hex-table fast path

A 256-entry hex table plus a no-whitespace pair loop was neutral on PDF32000
and added complexity; hexadecimal strings are not a large enough share.
Removed.

### 94. Rejected: flat block line ranges

Flattening `Block.lines` into `LayoutPage::lines` plus block ranges removed
per-block Vec allocations, but the reorder pass cost more: PDF32000 text
7.70e9 -> 7.72e9.  Fundamentals improved slightly, but the main text workload
regressed.  Reverted.

### 95. Rejected: text-only line permutation

A text-only page path built runs/lines and a `line_order` permutation without
Block objects or moving lines.  It was neutral/slightly worse (PDF32000
7.70e9 -> 7.71e9) because block membership must still be computed for reading
order; the permutation just replaces Block vectors.  Reverted.

### 96. Rejected: x-bucket block index

A 64pt x-bucket index for open blocks reduced candidate scans but cost more
than the linear block scan: PDF32000 text 7.70e9 -> 7.80e9 (+1.3%).  The
per-line hash/vec work dominates on pages with few blocks.  Reverted.

### 97. Rejected: RC4 collect into Vec

Replacing RC4's zeroed `Vec` plus in-place XOR with a direct iterator
`collect()` made PDF32000 text 7.70e9 -> 7.76e9 (+0.7%).  Zeroed allocation
plus the linear write loop is already efficient.  Reverted.

### 98. Specialised RC4 key schedule

PDF32000's per-object RC4 keys are 10 bytes, so the 256-step KSA dominated its
encrypted load.  `Rc4::new` now has constant-length schedules for the 5/10/16/32
byte keys used by PDF encryption (the key repetition is unrolled and the
identity permutation is a constant table), and the thread-local cache hands a
scratch state directly to `decrypt_state` instead of copying through an `Rc4`.

Against `0f822df`: PDF32000 text 7.71e9 -> 7.65e9.

### 99. memchr for stream and object boundary scans

`find_from` (`endstream`, `endobj`, `/Length`) used `slice.windows(n).position`,
which compares one offset at a time.  `memchr::memmem::find` has the same
semantics with a SIMD prefilter.  The scans run over whole object payloads
during load.

Load 2.68e9 -> 2.58e9 instructions; PDF32000 text 7.65e9 -> 7.55e9.

### 100. Parser-owned dictionary builder

The parser inserted every dictionary entry through `Dictionary::set`, which
takes `Arc::make_mut` and scans for an existing key on each insertion even
though the parser owns the fresh dictionary exclusively.  `Dictionary::builder`
keeps a `DictRepr` by value, applies last-wins insertion, and wraps the finished
dictionary in one `Arc`.

Load 2.58e9 -> 2.52e9; PDF32000 text 7.55e9 -> 7.48e9.

### 101. Encrypted objects stay in the reader buffer

The encrypted path copied every direct object into a
`BTreeMap<ObjectId, Vec<u8>>` (127k allocations, ~22 MB) before parsing it a
second time.  It now records `(id, start, end)` ranges into the existing file
buffer; the Encrypt dictionary and the decrypt pass borrow those slices.  The
range list is dropped as soon as decryption finishes.

Load 2.52e9 -> 2.33e9; PDF32000 text 7.48e9 -> 7.28e9; peak RSS
198 MB -> 172 MB.

### 102. Inline per-object crypt keys

`CryptFilter::compute_key` returned a fresh `Vec` for every encrypted string
and stream.  `ObjectKey` stores the key bytes inline, the MD5 input is assembled
on the stack, and the RC4 cache key is inline too.  This removes two heap
allocations per payload.

PDF32000 text 7.28e9 -> 7.27e9; encrypted streams also spend less time in the
allocator.  A thread-local inflate chunk was kept alongside this work: it is
instruction-neutral but removes a 64 KiB allocation per stream.

### 103. Font discovery reads metadata tables only

Scanning system fonts read every `.ttf`/`.otf`/`.ttc` file whole just to list
family names and styles: ~164 MB across ~440 faces on this host.  The scanner
now reads the sfnt directory and only the `name`, `OS/2` and `head` tables,
builds a minimal valid sfnt per face, and falls back to the whole file if the
directory is malformed.  The bundled-font path is unchanged.

On PDF32000 (which resolves substitute fonts) text drops by roughly 1% and
peak RSS 172 MB -> 140 MB.  Text output is byte-identical on 100 pdfium corpus
PDFs and layout JSON is byte-identical on 50, against the pre-change binary.

### 104. Rejected: page content fast path and parser probes

Decoding a single-stream page without the page-level concatenation buffer, and
reusing one operand vector across pages, were within measurement noise; both
were reverted.  Replacing the name terminator scan, hex-pair decoding and the
`space` fast path with table-driven variants was neutral or slower and was
reverted as well.

### 105. Clip masks only over the clip region

`DrawOp::Clip` allocated a full-page `tiny_skia::Mask` per clip, filled the
clip path into it and, for a nested clip, allocated a second full-page mask
and combined the two entry by entry.  A figure assembled from thousands of
cell clips is therefore O(clips x page area): the page 5 of `10228056.pdf`
has 25,548 clips (12,304 `clip -> clip -> image` cells) and spent 3.20 s in
`draw_ops` alone, 2.4 s of it in mask allocation, zeroing and combining.

tiny-skia requires a `Mask` to have exactly the pixmap's size, so a smaller
mask is not expressible.  The renderer now detects a clip whose subtree is
exactly one normal-blend paint (`single_normal_leaf`, Path with both fill and
stroke excluded, groups/soft masks/StencilMask excluded).  For such a clip
`(paint * mask) over backdrop` equals `masked paint over backdrop`, so the
subtree can be rendered into a pixmap sized to the clip bounds and composited
back with SourceOver; SourceOver is associative, so the two are the same
layer.  An integral rectangular clip needs no mask at all, and a rectangle
covering the canvas is a no-op clip.

Measured on `10228056.pdf` page 5 (native, serial, same pixels):

| | before | after |
|---|---:|---:|
| `draw_ops` | 3,202 ms | 894 ms |
| whole render (serial) | 1.83 s | 1.25 s |
| wasm render (SIMD, page 5) | 5.85 s | 2.38 s |
| wasm render vs scalar baseline | 17.4 s | 2.38 s (7.3x) |

Pixel parity: the page differs from the previous renderer by MAE 0.000091,
max channel 5, no pixel above 8 (crop-edge rounding); seven other documents
tested are byte-identical.  Text-layer JSON is unchanged on all of them.

### 106. Image cache hits are O(1)

The decoded-image cache is an LRU: `HashMap<ImageCacheKey, Entry>` plus a
`VecDeque<Key>` order.  A hit did `order.retain(|k| *k != key)` and then
`push_back`, i.e. walked the whole cache for every reused image.  That is
quadratic for a page with thousands of images: `10228056.pdf` page 5 has
12,304 images, so zooming (a new dpi invalidates the raster cache and
re-walks the display list) spent seconds in the cache bookkeeping alone.

Hits no longer rewrite the order; eviction is insertion-order (FIFO), which is
enough for a bounded performance cache.  A stale entry still removes its key
from the order, which is rare.  Pixels are unchanged.

Wasm, 96 dpi then re-render at 110/120/130/96 dpi:

| `10228056` page 5 | before | after |
|---|---:|---:|
| first 96 dpi render | 2.5 s | 2.45 s |
| 110 dpi re-render | 3.54 s | 0.47 s |
| 120 dpi re-render | 3.83 s | 0.47 s |
| 130 dpi re-render | 3.91 s | 0.52 s |
| back to 96 dpi | 3.46 s | 0.41 s |

Typical pages gain 5-10% on zoom (`2303.17568`: 102 ms -> 88 ms at 120 dpi);
the cost was invisible when a page had few distinct images.

### 107. sRGB OutputIntent images skip the per-pixel transform

`10228056.pdf` declares an sRGB /OutputIntent, so every DeviceRGB image
carried an `IccTransform` and `decode_image_rgba` ran the full
TRC -> colorant matrix -> D50 -> sRGB encode chain for each pixel.  Its page 5
holds 3.6M image pixels; the chain was ~1.4 s of the 1.88 s raster.

`IccTransform::with_matrix` now round-trips a 16x16x16 grid once at profile
construction; when every value comes back within one 8-bit step the shaper
*is* the output space, and `apply_with_policy` returns the input bytes
directly.  That is the correct answer for an sRGB OutputIntent (the document
says its device RGB is sRGB), not an approximation.  Non-sRGB profiles keep
the full path.

| `10228056.pdf` page 5 | before | after |
|---|---:|---:|
| native serial render | 1.38 s | 0.94 s |
| wasm raster (display list prepared) | 1.88 s | 0.76 s |
| wasm first render incl. display build | 2.3 s | 1.2 s |

Pixels are identical (max channel diff 0) on `10228056`, `1710.02187`,
`125944523` and `2303.17568`; the sRGB round trip was already exact for these
inputs.

### 108. Stretch weight tables are cached

`pdfium_stretch` rebuilt its 16.16 weight table with f64 area math for every
image placement.  Documents commonly place one image size many times (a grid
of cells, a repeated logo), so the tables are now keyed by
`(dest_len, src_len, interpolate)` in a bounded (512-entry) thread-local cache.

On a synthetic 12,000-placement workload with 48 distinct destination sizes
the stretch pass drops 136 ms -> 72 ms (1.9x).  `10228056` page 5 varies every
cell's size, so it stays within noise there (zoom re-render 470 -> 445 ms);
the win is on layouts that repeat a size.  Pixels are unchanged.

### 109. Rejected: deferring the `W` clip-path clone

Every `W`/`W*` cloned `self.path` so the clip segments survived the paint that
may follow.  `W n` (the common case) then moved those segments into the frame
and threw the original away, so the clone looked pure waste.  Storing only the
delta and resolving at `n` was implemented and measured: `n` must then take
`self.path`, which loses the buffer `clear()` normally reuses, so every
subsequent path regrows from zero and the moved Vec keeps its doubling slack.
On `10228056` page 5 the display list grew 41.3 -> 45.3 MB and the wasm
display build went 414 -> 454-475 ms.  Reverted.

A real fix would clone into an exact-capacity buffer while keeping the path
buffer reusable (e.g. swap with a recycled `Vec` and shrink the result), but
the clone itself is not the measured bottleneck.

### 110. Clip paths are stored in compact f32 coordinates

A clip path is rendering-only: it is never written back, and the rasteriser
converts every point to `f32` page points before building the tiny-skia path.
It was stored as the same `PathSegment` the layout/writer use, i.e. `i64`
micro-points (`Point` = 16 bytes; a `CubicTo` segment = 56 bytes).

`PathSegment` is now generic over its point type (`PathSegment<P = Point>`,
so existing users are unchanged), and `DrawOp::Clip` holds a `ClipPath` of
`PathSegment<ClipPoint>` where `ClipPoint` is two `f32`s.  The conversion is
the exact `x as f32 / 1e6` the renderer already did, so pixels are identical;
only the stored width halves (a `MoveTo`/`LineTo` 24 -> 12 bytes, a `CubicTo`
56 -> 28).

On `10228056` page 5:

| | before | after |
|---|---:|---:|
| display list (estimated) | 41.3 MB | 36.2 MB |
| wasm memory after render | 90.3 MB | 85.5 MB |
| native peak RSS | 93 MB | 87-88 MB |
| display build (wasm) | ~414 ms | ~385 ms |

Pixels are byte-identical on the checked pages and across the four test
documents.  Stronger quantisation (e.g. 1/8-pt `i16` offsets) was rejected:
at 1/8 pt a clip edge can move by a visible fraction of a device pixel at 300+
dpi, while `f32` is exactly what the rasteriser consumes anyway.

### 111. Fill-only glyph raster cache (the wasm outline path)

`freetype-text` is a C dependency, so the wasm build draws fill-only text as
outline `DrawOp::Path`s.  `glyph_run_shifts` already snaps each bitmap-path
glyph origin to an integer device pixel, which means the glyph's raster
relative to that origin is the same wherever the glyph appears at the same
scale, rotation and colour.

`GlyphSnap` now carries `shape`, a hash of the outline normalised to its
origin, computed once when the display list is recorded.  The renderer keeps a
bounded (8 MB) thread-local cache keyed by `(shape, transform linear, fill
colour)`; a miss rasterises the glyph into a pixmap sized to its device
bounds, a hit blits it with `draw_pixmap` at the snapped origin (the parent
clip mask is applied on the blit).  Stroke glyphs, non-Normal blends,
text above 50 device px and hand-built snaps (`shape == 0`) keep the direct
path.

On the wasm build: `1710.02187` + `gpt-llm-latest` mean page render 103 ms ->
87 ms (-16%).  Colour is quantised through the cached premultiplied pixmap, so
antialiased text edges can differ from the direct path by 1-2 8-bit steps
(~0.02-0.16% of bytes on the checked pages); geometry and text extraction are
unchanged.

### 112. Shared normalised glyph outlines (`DrawOp::GlyphPath`)

The wasm build has no FreeType, so fill-only text was materialised as one
`DrawOp::Path` with a fresh outline `Vec<PathSegment>` per glyph occurrence.
On `1710.02187` page 1 that is 3,996 glyphs and **5.39 MB** of display list for
one text page; pdfium (bitmap glyph ops referencing a shared face) and pdf.js
(operator lists referencing fonts) store glyph geometry once, not per
occurrence.

Fill-only glyphs (mode 0, no pattern/shading) now emit
`DrawOp::GlyphPath { outline: Arc<GlyphOutline>, origin, fill, blend, glyph }`.
The outline is normalised to the glyph origin in compact f32 page points and
interned per interpreter by `(font Arc, code, code length, glyph_to_user
linear bits, font size, h-scale, rise)`.  The renderer builds the tiny-skia
path from the relative outline and places it at `origin`; glyph-run snapping
translates `origin`, and the raster cache works unchanged (the relative
geometry is exactly what the cache keys on).  SVG, GPU, docmodel, XFA path
collectors and region/rule detection learned the new variant; stroked or
patterned text keeps `Path`.

| wasm display list | before | after |
|---|---:|---:|
| `1710.02187` page 1 (3,996 glyphs) | 5.39 MB | **0.79 MB** |
| `gpt-llm-latest` page 1 | 1.52 MB | **0.69 MB** |
| `10228056` page 5 | 37.3 MB | **32.3 MB** |

`1710` page 1: display build 128 -> 95 ms, raster 165 -> 157 ms, zoom
re-render 160 -> 148 ms.  Pixels differ from the previous build by at most one
8-bit step (f32 normalisation rounding); text geometry is unchanged.

## Remaining opportunities

- **Encrypted multi-page scans**: password and PubSec text scans now use the
  per-page lazy reader (`LazyDocument::open_file_with_pubsec_key` after a
  transient full-file read to unwrap the CMS file key); decrypting only
  reachable objects during the scan remains the largest load-side opportunity.
- **Form-heavy single pages**: `case10` still needs all 2,296 forms for one
  page, so on-demand parsing trades memory for CPU.  `--eager` selects the
  faster whole-file path when that trade is not wanted.
- **ICC per-transform caches** landed (`display::icc_cache`): repeated
  RGB/CMYK colours hit bounded exact memo tables (1M RGB LUT 415ms→5.88ms,
  Matrix/TRC 112→27ms), while unique photo colours still pay the miss path.
  DCT capped decode now uses scaled IDCT in the vendored decoder; progressive
  coefficient planes remain the next transient-memory target.
- **Form resources** now use a scoped resource stack (no whole-map clone on
  form entry); remaining per-call overhead is form-frame lowering, which wave 7
  caches per invocation.
