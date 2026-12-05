# 06 — Writer

The writer is an object-graph serialiser and editor, not a renderer with a PDF
backend.  This note fixes the boundary before code exists.

## Two modes

| Mode | Use | Contract |
|---|---|---|
| Full | new documents, compaction, output with no signatures | renumbering allowed; read → write → read preserves semantics |
| Incremental | signed documents, small edits, translation overlay | original file prefix is byte-identical; only append |

Full mode is the easy path and the wrong default for an existing PDF.  Most
real documents have metadata, annotations, signatures or object streams that a
naive rewrite will lose.  The writer therefore starts with the incremental
path and treats full rewrite as a separate, tested operation.

## Incremental update

Given an input file and a set of changed/new objects:

1. Keep the original bytes as a prefix.  Do not normalise line endings, stream
   lengths, xref formatting or whitespace.
2. Append the changed objects with new object numbers (or reuse a free object
   number only if the original xref says it is free).
3. Append a new xref section whose `/Prev` points at the previous xref offset.
4. Append a trailer that inherits `/Root`, `/Info`, `/ID`, `/Encrypt` from the
   previous trailer unless intentionally changed.
5. If the file uses xref streams or object streams, append compatible objects
   or a new xref stream; do not mix formats arbitrarily.

Invariants:

- `output[0..original_len] == input[0..original_len]`
- the new xref chain reaches every object exactly once
- the page tree, annotations and metadata still resolve
- a signature's `/ByteRange` is untouched; otherwise refuse the write

## Full rewrite

Full mode may:

- renumber objects and drop unreachable objects;
- decompress and recompress streams;
- rebuild xref tables or xref streams;
- normalise the trailer.

It may not:

- change page content semantics, text geometry, annotation geometry or
  metadata;
- change the page order or the document catalog;
- drop a resource that is still referenced.

Full rewrite is validated by read → write → read on C0–C3, not by byte
comparison.

## Editing content streams for translation

Three modes, in increasing risk:

### Overlay

Append a new content stream or a Form XObject that draws the translated text
over the page.  The original content is untouched.  Use a background patch or
a white rectangle only when the source text must be hidden; otherwise the
result is bilingual/overprinted by design.

### In-place

Replace the text-showing operators in the original content stream:

- `Tj`, `TJ`, `'`, `"` become the translated string with the same `Tf`,
  `Tm`, `Td`/`TD`, `T*` and spacing operators where possible.
- If the translated text needs a different font, add a font resource and
  update `/Resources /Font`.
- If the new string is wider, choose a fit policy (condense, shrink, expand
  the line box, reflow) before writing.
- Update `/Widths`/`/W` only when embedding a new font; do not pretend the old
  font has new metrics.

### Reflow

Lay out the translated blocks with the engine's own text layout and emit new
page content.  The source page becomes a background image or a set of retained
graphics; the text layer is rebuilt.  This is the only mode that can change
line count without clipping, and the only one that needs full font shaping and
subsetting.

The writer exposes primitives; the policy lives in the translation layer.

## First overlay primitive

`PdfWriter::append_text_overlay` appends a new content stream and a standard
Helvetica resource to a page, leaving the original content stream untouched:

```text
q BT /FOverlay 12 Tf 1 0 0 1 x y Tm (translated text) Tj ET Q
```

The standard-font path is WinAnsi only: characters are encoded to their
single-byte WinAnsi codes (Latin-1 plus the CP1252 punctuation block), and a
character outside it is an error instead of a UTF-8 byte sequence painted as
mojibake.  For CJK, pass a font with the required coverage:

```sh
torcular overlay in.pdf out.pdf --text "你好，翻译测试" --font /path/to/CJK.ttf
```

`append_text_overlay_with_font` subsets the TrueType, embeds it as a
Type0/CIDFontType2, generates `/W`, `/CIDToGIDMap /Identity` and a `/ToUnicode`
CMap, and refuses text whose characters are not in the font.  The combined
`append_text_overlay_with_options` accepts either the standard face or an
embedded font plus `WriteMode`, so `torcular translate --incremental` can append
an overlay without rewriting a signed prefix.  Per-line fit, collision checks
and in-place/reflow are implemented; the remaining gap is styling a translation
that spans several source faces.

## In-place text replacement

`PdfWriter::replace_text_in_place` edits the existing text operators instead
of appending a cover and a new run:

```sh
torcular translate in.pdf out.pdf --map map.json --in-place --incremental \
  --font /path/to/NotoSansCJK.ttf
```

`--incremental` works for overlay, reflow and in-place: it appends only the
changed page/resource objects, new content streams and font objects, leaving
the original file bytes as a prefix; this is the mode to use for signed
documents.  A recovered file with no usable previous xref falls back to a full
rewrite.  Without the flag the writer produces a full, compacted rewrite.
`--dry-run` prints the per-line placement report (`--report FILE` also writes
it) without producing a PDF; the report records source/target width, chosen
font size, overflow and the pre-write collision estimate.  Entries whose map
value is empty are left untranslated, so a skeleton from
`torcular text --map` can be filled incrementally.  `torcular text --map
--blocks` emits paragraph/block keys for `--reflow` instead of line keys.
`--verify` re-opens the written file, extracts its text and fails if any
non-empty translated target is missing.

With `--font`, a target the page's own font cannot encode is shown in an
embedded, subset Type0/CIDFontType2 fallback.  The fallback gets a new
`/Font` resource (`FTrans`); the source `Tf` and size are restored after the
edited run, so following operators keep their state.  Without `--font`, such a
target is an error rather than silently printed as `.notdef`.

The writer tracks `q/Q`, `Tf`, `Tz`, `Tc`, `Tw`, `TL` and the text line matrix,
decodes `Tj`, `TJ`, `'` and `"` with the page's font, and matches the trimmed
source string.  Source whitespace is collapsed the same way as `layout` line
text before lookup, and a `TJ` gap below -0.15 em is treated as a word break,
so a map keyed by layout text still matches a producer that omitted a space
glyph or used multiple spaces.
`'` and `"` are rewritten as their `T*` (plus `Tw`/`Tc`) prefix followed by a
`TJ`, preserving the line move.  When the translation is wider, the line is
condensed by lowering the font size in a temporary `Tf` and restoring the
original size after the run; vertical writing uses `/W2` advances and the
opposite TJ sign.  Show operators are first tried as one line:
the writer follows `Td`, `TD`, `T*`, `Tm` and `TL` while the baseline, scale and
rotation stay the same, then matches both the raw concatenation and the
fragments joined by a single space against the map.  The first operator carries
the translation, the redundant show operators are dropped, and the intervening
positioning operators stay so later `Td`/`T*` remain relative to the original
line matrix.  An explicit map entry for an individual fragment wins over the
joined line.  Text inside Form XObjects is edited too: the writer walks the
page's `/XObject` resources recursively, edits each form's own content stream
in place, and adds a fallback font to that form's resources when needed.  A
shared form is edited once, so every page that invokes it sees the same
translation.  A missing glyph without a fallback font, or a fit below 4 pt, is
an error; use `--font`, overlay or `--reflow` for those documents.

## Fonts and text encoding

- PDF strings are byte strings, not UTF-8.  Encode according to the font's
  encoding/CMap; write a `/ToUnicode` CMap for every new font.
- A simple font uses single-byte codes; a Type0 font uses the CMap's codespace.
  Do not write UTF-8 bytes into a `Tj` string.
- Embed a subset, not the whole font.  Use `subsetter`/`skrifa`; record the
  mapping from source character to glyph id.
- Widths must match the embedded font's metrics.  A wrong `/Widths` array makes
  text extraction and the next layout pass disagree.
- For CJK, decide vertical vs horizontal writing mode explicitly; `/W2` and
  `/DW2` are not optional.

## Signatures and encryption

- Detect `/AcroForm` signature fields and `/ByteRange`.  An incremental update
  may append after the signed range; a full rewrite invalidates the signature.
- If the task is "translate but keep the signature valid", only append an
  overlay outside the signed range; document the limitation.
- Encryption: decrypt for reading, re-encrypt on write with the same
  security handler only if the user asks.  Do not silently drop encryption.
- Permissions: a document that disallows modification is still readable; the
  writer refuses or warns according to policy.

## Writer API sketch

```rust
pub enum WriteMode { Full, Incremental }

pub struct WriteOptions {
    pub mode: WriteMode,
    pub preserve_signatures: bool,
    pub compress_streams: bool,
    pub object_streams: bool,
}

pub trait PdfEdit {
    fn replace_text(&mut self, page: PageId, run: RunId, text: &str);
    fn append_overlay(&mut self, page: PageId, content: &[u8]);
    fn add_font(&mut self, font: &FontResource) -> FontId;
}

pub fn write(input: &[u8], edit: &impl PdfEdit, opts: &WriteOptions)
    -> Result<Vec<u8>, WriteError>;
```

The concrete API will change; the invariants above will not.
