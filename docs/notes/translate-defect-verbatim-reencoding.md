# Defect: verbatim re-encoding dropped math and non-Latin figure text

Status: FIXED on translate-m4.

## Symptom

`translate-dual … --verify` reported missing readback samples on documents
whose untranslated (verbatim) lines use subset fonts:

- TUD_thesis: 16 missing, all math-formula lines (`𝐼𝑛𝑝𝑢𝑡𝐵𝑦𝑡𝑒𝑠 = (1 + 5 ∗ 𝑁𝑢`).
  The clone extracted the formula as `𝐼𝑚𝑔[𝑙ix,=��ix]===ℜ={1 …`: `=` where a
  space belongs, U+FFFD in place of math letters.
- P19-1341: 7 missing, Ethiopic and Kannada figure labels in form XObjects.

## Cause 1 — incomplete ToUnicode fell through to codepoint codes

CambriaMath subsets map every math glyph in ToUnicode
(`<0D6B> <D835DC5A>` = 𝑚) but **have no destination for U+0020**: the
word spaces of a source line have no code at all.  `Font::encode_text`
tried the full ToUnicode reverse, failed on the space, and then fell
through to the "Identity-H codepoint" branch, which emitted every
character of the piece as its codepoint:

- `' '` → code 0x0020, which this very ToUnicode map extracts as `=` (the
  map has `<0020> <003D>`);
- `𝑚` U+1D45A → UTF-16 surrogates D835 DC5A, extracted as U+FFFD;
- `,` → 0x002C instead of the correct 0x000F.

The whole-line fallback is all-or-nothing, so one space corrupted every
piece containing it.

### Fix

- `Font::encode_text` for a composite font with a ToUnicode map now takes
  a per-character second chance (`reverse_code_for_char`): reverse
  ToUnicode entry, then the identity decode round-trip, then the embedded
  face's own cmap (glyph id → Identity code).  The codepoint-as-code
  branch stays only for Identity-H fonts **without** a ToUnicode map
  (pdfium extraction semantics) and for UTF-16 CMaps.
- New `Font::encode_text_pieces` returns `Codes` runs plus `Gap` advances:
  whitespace the font has no code for becomes a `TJ` number (250/1000 em)
  instead of failing the line.  Writer emissions (`push_original_text`)
  build a `Tj` or a `TJ` array accordingly, in both the clone page and the
  padding-page source side.

### Identity round-trip matters

A code with no ToUnicode entry extracts as its own value for an Identity
font (pdfium `CPDF_Font`), so when `decode(code) == ch` with
`code == ch as u32`, that code is exactly what the source page painted —
this is what recovers the Latin residue glyphs (`~` U+007E, `ı` U+0131)
in Kannada subsets whose glyph ids never received a ToUnicode entry.  The
embedded-cmap ladder sits *after* it: a cmap hit would paint a different
glyph than the source.

## Cause 2 — fonts declared only by form XObjects

P19-1341's figure labels live in a form whose `/Resources /Font` carries
`NotoSerifEthiopic-Regular` / `NotoSerifKannada`; the page's own resource
dictionary never lists them.  The verbatim writer resolved `line.font`
only against `page_fonts(clone page)`, so those labels fell back to the
substitute font, which cannot encode Ge'ez or Kannada → dropped.

### Fix

`form_font_refs` walks the page's form XObjects recursively (a form
without `/Resources` inherits the caller's, already visited).  The first
use of such a font imports it onto the page with
`add_named_font_resource` under a fresh `FT<n>` name and encodes through
`Font::from_dict` of the original font dict.  The clone page's resources
are already a private copy whenever a text-bearing form was cloned, so
the original page is never mutated.

## Verification

- TUD_thesis: 16 missing → **0** (1074 checks, 0 leaked, PASS).
- P19-1341: 7 missing → **0** (1037 checks, 0 leaked, PASS).
- Regressions: arxiv_2404.02040 950/0/0, 基于GPT 35/0/0, 2311.09278
  1184/0/0, 2501.17116v1 1575/0/0 and 2501.17116v1 (1) 745/0/0 — all PASS
  (the previously registered one-leak edges on the latter two no longer
  reproduce).
- `cargo test --workspace` under an 8 GiB memory cap: 484 passed, 0 failed.
- New unit tests: `incomplete_to_unicode_does_not_fall_back_to_codepoint_codes`,
  `encode_text_pieces_turns_unmapped_whitespace_into_advances`,
  `identity_font_without_to_unicode_keeps_codepoint_codes`.

## Follow-up: verbatim typography per run

After the re-encoding fix the user flagged two visual defects in the demo:
formulas were not typeset correctly, and bold/italic decorations were lost.

### Formula geometry: every run keeps its own size and baseline

Verbatim emission used the LINE's size and baseline for all runs.  Formulas
set sub- and superscripts as separate runs in the BODY face at a smaller
size and a lower baseline (measured on TUD: ArialMT 6 pt at y − 3.6 pt),
so flattening them onto the line baseline scattered the formula.  Each
source run now carries its own `size_pt`/`baseline_pt` (captured from the
layout run) and the writer emits the run at both — with material-difference
thresholds (|Δbaseline| > max(0.15 em, 0.5 pt), |Δsize| > 5 %) so ordinary
line jitter does not split the clone's run grouping.

### Decoration: math faces keep the ORIGINAL font

Verbatim runs used to be re-emitted in the output font whenever it could
encode them, so Latin and italic math symbols became upright Noto and bold
math lost its weight.  The face rule is now:

- math faces (name fragments cmmi/cmsy/cmex/math/stix/… — NOT texgyre or
  latinmodern, whose Termes/Roman faces are ordinary prose) keep the
  original font;
- runs the output font cannot encode (ł, Ethiopic, Kannada, math blocks)
  keep the original font;
- all other runs use the output font — its natural advances are what the
  extractor's synthetic-space heuristic expects.

Plus per-LINE bold: `TypesetLine.bold` (from the source font name) selects
the bold companion subset per line, so mixed-weight paragraphs and bold
author/heading lines keep their contrast (arxiv authors, TUD headings).

### Advance fit and whitespace

- The embedded face's glyph widths differ from the PDF /Widths by a per
  cent or two; over a line the drift widened/narrowed the inter-word gaps
  and the extractor glued or split words.  Runs containing a space are
  scaled horizontally to the source run's advance (Tm `a` =
  target/natural, clamped 0.5..2.5).  Single tokens (formula subscript
  runs) stay at natural advances — stretching them spreads glyphs.
- Whitespace is never encoded with the font's space code unless that code
  decodes back to the same whitespace: TeX fonts map ' ' to the
  visible-space glyph U+2423, which painted a box and made the faithful
  round-trip check reject whole lines (`Mikołaj` lost its ł when the line
  fell back to the output font).  `encode_text_pieces` now turns such
  whitespace into TJ advances.
- Simple fonts gained the reverse DECODE scan: a character whose ToUnicode
  reverse entry is missing but whose /Differences/glyph-name ladder
  decodes (`ł` = `lslash`) is found by the code whose extraction text
  round-trips.

### Verification

TUD_thesis 1074/0/0 PASS; arxiv_2404 950/0/0 PASS (was 30 missing before
the typography work); P19-1341 1037/0/0; 2311.09278 1184/0/0; workspace
488/0 under the 8G cap.  Formula render (TUD p13 vs clone p26) now matches
the source glyph-for-glyph in face, size, baseline and sub/superscript
placement; arxiv authors keep bold, emails keep their blue.

### Probe refinement: letter floor

The leak probes now require ≥ 8 ALPHABETIC characters in the source
prefix (not just 8 alphanumerics): overlay artifacts (2501.17116v1 keeps
a ghost copy of figure statistics such as "105 Mean: -0.0000") put
numeric labels on the clone legitimately, and a digit-heavy prefix cannot
distinguish a real untranslated leak from that original.  Row attribution
for the placed union clusters placed lines on a 0.7 pt baseline tolerance
now that runs keep their own baselines.

## Strict format consistency: per-glyph replay + inline style spans

### Per-glyph replay (formula kerning exact)

Whitespace-free runs emitted in their ORIGINAL face now carry their
per-glyph positions (`SourceGlyph { text, x_pt, y_pt, advance_pt }`) and
the writer replays them one `Tm` + `Tj` per glyph (falling back to the
run-level path when any glyph's encode/decode changes its text).  The
source's own glyph order, intra-run kerning and off-baseline glyphs are
therefore reproduced exactly — the formula sheet now matches the source
glyph-for-glyph, including the small subscript runs that the run-level
path still set with natural advances.

### Inline (word-level) bold/italic spans

`doc_ir` builds `SourceStyleSpan`s for every source line that mixes
bold/italic faces: the runs are merged into one styled string
(`SourceLine::span_text`, word spaces inserted at run gaps) and each span
records its character range plus the bold/italic flags of the run's font
name.  Uniform lines keep the line-level flags.

On the translated path the styled text is what a translation provider
sees; the writer maps the spans onto the translated string by character
count (exact for the length-preserving saturation mock, proportionate for
length-changing providers) and emits ONE `TypesetLine` per span at the
cumulative output width, sharing the line's hscale:

- bold span → bold companion subset (`FOverlayBold`),
- italic span → synthetic oblique shear (Tm c = 0.2126),
- gaps (word spaces between spans) inherit the preceding span's style.

Verified on TUD's references: `[69] C. Clark.` upright, `What is
quantization?` slanted, `Accessed in 2025 …` upright again — the span
boundaries land exactly on the source's italic title.  arxiv paragraphs
keep inline `Definition 2.1`-style bold inside Chinese translations.

Tests: `doc_ir::style_span_tests` (mixed/uniform/italic) and
`translate::tests::inline_style_spans_keep_italic_within_a_translated_line`
(mixed run in one text object → clone carries both a sheared and an
upright Tm).

Batch after both changes: TUD 1074/0/0, P19 1037/0/0, arxiv_2404 950/0/0,
2311.09278 1184/0/0, 2501.17116v1 1575/0/0 (+ (1) 745/0/0), 基于GPT 35/0/0;
workspace 492 passed / 0 failed under the 8G cap.

## Follow-up: run-level TJ replay, segment scoping, cell style

- **Glyph replay is one TJ array per RUN** (Tm at the first glyph, one
  number per inter-glyph displacement).  The earlier per-glyph Tm+Tj
  version split the run in the clone's own extraction, and painter-order
  glyphs (a superscript typed before its base) then reordered around the
  caret ("W kˆ" became "Wˆ k" from 2202.05262).  One TJ keeps the source
  glyph order AND exact kerning: the run stays a single run no matter how
  the extractor sorts runs by origin.
- **Segment path emits only its own runs.**  A line that has both a
  cell-sized gap and verbatim re-emission (an equation plus a
  right-aligned number) emitted the whole line's run list once per
  segment, duplicating every glyph.  2202.05262 emitted `W`, `ˆ`, `k`
  twice each; the segment filter scopes runs to the segment's x range and
  the document verifies 668/0/0.
- **Cell paragraphs carry their dominant style** (first source line's
  fill, weight, slant) instead of being flattened to black regular.
- **Verify sample floor:** samples shorter than 4 alphanumeric characters
  are not meaningful readback probes (notation marks interpose between
  the letters), so they still consume their numbering slot but the
  containment assertion requires a real word.

## Follow-up: sized math variants and inline formulas

- **Sized delimiters.** Math faces pack several visually different
  variants of one character (stretchy braces/parens) behind one ToUnicode
  destination.  The reverse lookup took the first entry and the run-level
  advance fit then squeezed the whole run (Tm `a` 0.82), so `]`/`{` came
  back at 8.17 pt while `}` stayed 9.96 pt.  `Font::pick_code_for_char`
  now chooses among the reverse codes the one whose WIDTH matches the
  source glyph's advance; glyph replay covers whitespace-bearing runs too
  and the fallback advance fit clamps to 0.9..1.1.
- **Inline math in prose.** Inline math is content, not prose: style
  spans record the run font, math spans are re-emitted VERBATIM (source
  characters, same face) while the surrounding text stays translated;
  math-dominant LINES inside translated paragraphs are emitted verbatim
  (the SegText placeholder policy line anchoring used to bypass).  Clone
  fonts are loaded for every page — translated paragraphs previously had
  no source faces, which also silently dropped a verbatim formula line's
  math characters.
- **Probe refinement:** the leak probe's source text now drops formula
  lines and inline-math span ranges (kept verbatim), so a source prefix
  spanning the translated/kept boundary is not a leak (Elsevier code +
  formula page verified 235/0/0).

## Protected tokens and notation

`protected_spans` marks content that a translator must never touch, and
`translate_protected` splices those byte ranges from the source text into
the translated line while translating only the prose between them:

- URLs (`http://`, `https://`, `ftp://`, `www.`, `mailto:`) with trailing
  sentence punctuation removed from the range;
- DOIs (`doi:` and bare `10.xxxx/…`), arXiv IDs, e-mail addresses;
- notation symbols: bullets, arrows, box drawing, geometric shapes and
  dingbats (`keep_symbol_char`).  The +1 saturation mock used to shift
  U+2022 to U+2023, a glyph the output font lacks, which silently dropped
  the bullet; the symbol range is now copied verbatim instead.

A protected range that is already inside a token is not emitted twice; the
ranges are sorted before splicing.

## Span size: superscripts keep their run's size

`SourceStyleSpan` carries the source run's `size_pt`.  A 12 pt author line
with CMR8 affiliation superscripts is a mixed-size line: `styled_runs`
keeps its spans (size is part of the coalescing key and of the uniformity
check), and the writer emits each span at `span.size_pt` rather than the
line size.  A math span whose prefix translation preserves the character
count keeps the source glyph x as its anchor (`glyph_shift = 0`), so the
superscript digits land at their exact source positions while the prose
around them is width-normalised.  Measured on 2311.09278 p1: all 8 author
spans reproduce the source x/y/size/face exactly (CMR8/CMMI8 7.97 pt).

## Word-slot mirror with per-word style

`SourceLine.words` maps the merged span text's whitespace tokens onto the
glyph stream: the glyphs (sorted by x) and the span text must have the same
whitespace-stripped characters, then each token owns the contiguous glyph
slice that covers its character count.  A glyph cannot straddle a token
boundary; the line then gets no word slots and keeps the line-level path.
Token boundaries therefore come from the TEXT, not from a gap heuristic —
a run text can carry a trailing space ("interferometry ." before a period)
that the glyph stream never paints, and the old ≥ 0.2 em glyph-gap rule
merged those two tokens.  Each `SourceWord` carries the style of its first
run (bold, italic, colour, face, size), a `mixed` flag when its glyphs span
styles, and its glyphs.

When the translated token count equals the word count and every style-span
boundary falls on a word boundary, `line_anchored_output` places each
token at its source word's `x` with `hscale = source word ink width /
token width` (clamped 0.5–2.5).  Word starts and word widths therefore
mirror the source, not just the line's two ends.  A word split across
styles (`mixed`) or a span boundary inside a word falls back to the
style-span path, which keeps the intra-word change.

A math word (CMR8 superscript, CMSY symbol) is not translated: its source
glyphs are replayed in its own face at its own size, exactly like a math
span.  Prose words use the output font and the word's own bold/italic/
colour.  A word also carries its own BASELINE (the first glyph's y): a
raised table header ("Close-Source" above "GPT-3.5") stays raised instead
of dropping onto the extractor's line baseline.

### Segment baseline groups

A residual table segment can merge two cells whose gap is below the
segment threshold, and a header cell can be raised above the extractor's
line baseline.  `segment_run_groups` splits such a segment's runs by
baseline (0.5 pt tolerance); each group is translated as its own piece at
its own baseline, with its dominant run's size/colour/weight, fitted to
the group's ink width.  Measured on 2311.09278 p5: "Metrics" stays at
757.49 and "Close-Source" at 761.70 (the source baselines), where the
merged segment used to flatten both onto 761.70 and collide with the
sub-header row.

Measured word-start coverage (glyph within ±1 pt of the source word start):
TUD pages 1–30 96.4 %, TUD all 71 pages 96.9 %, 2311.09278 95.9 %
(improved from 90.0 % / 88.1 % before the mirror; the text-token mapping
raised the full-document figures another 1.8 / 0.6 points, reference lists
included, the segment baseline groups added a further 0.1 / 0.7, and
keeping listings + the TJ order fix added 2.0 / 0.1).
Residual misses are chart/figure number labels (their paragraphs are not
word-slotted) and words whose glyphs span styles.

## Program listings (monospace + syntax)

The PDF itself says what is code: the font is fixed-pitch and the text
carries program syntax.  `font_name_is_monospace` recognises the common
families (Courier, CMTT, Consolas, Menlo, Nimbus Mono, Fira Code, …) and
`looks_like_code` requires at least two signal characters ({}[]();=<>#&|+*/_"\$%^~`)
covering ≥5 % of the non-space text.  A line is code when ≥60 % of its ink
is monospace and the text is code-like; a CELL/paragraph is code when the
aggregate does.

- A code line is re-emitted VERBATIM (source text, source glyphs), never
  translated: identifiers and literals must not shift.
- The PARAGRAPH/CELL context is passed to `line_anchored_output` (`code`
  flag): a lone brace line (`extern "C" {`, `}`) that is not code-like on
  its own still belongs to the listing and stays verbatim.
- `keep_face` is true for every run of a code line, so line numbers in
  ArialMT and syntax-coloured keywords both replay in their original
  faces; the `rg` fill fix keeps the colours.
- A code CELL bypasses `cell_slot_output` (re-flowing a listing destroys
  its column alignment).  A monospace word inside prose (inline code) is
  replayed as source glyphs by the word-slot mirror when the line is not
  wholly monospace.

Everything else (prose in a Courier novel, a table row of words) is not
code: the syntax test, not the face alone, decides.

### TJ replay order and subset font names

Two defects surfaced while validating listings:

1. `push_original_glyphs` pushed the TJ number BEFORE the glyph string it
   follows.  TJ numbers move the pen AFTER the preceding string, so every
   internal word gap moved one glyph to the left (`const int` extracted
   as `cons tint`; monospace listings made it obvious).  Strings now come
   first, then the adjustment toward the next glyph.
2. The layout IR can carry a subset-prefixed PostScript name
   (`OVQUHK+CourierNewPSMT`) while the loaded clone font exposes the same
   name (or a stripped one).  Resolution now compares names with the
   `ABCDEF+` prefix stripped on both sides.  Without it the listing fell
   back to the output font despite the source face being available.

Measured: TUD p27 listing — all 207 source glyphs on the listing lines
match x/y/face exactly (0 diffs), including bold Courier keywords, curly
quotes and the ArialMT line numbers.

### Probe whitelist normalisation

A verbatim math-italic glyph (U+1D456) NFKC-normalises to ASCII `i` in
the placed-text whitelist.  The probe tokens were built without NFKC, so
the whitelist missed kept listings and the gate reported false leaks
(arxiv 2404.02040: two "leaked source" lines).  Probe tokens now use the
same NFKC pass; the gate is back to 0 missing / 0 leaked.

## URLs broken across source lines

Reference lists break URLs after a scheme or a slash
(`... URL: https:` / `//public.nrao.edu/...`).  The protected-token scan
is line-local, so each half was "translated" into a broken URL.  The
writer now uses the source layout's neighbouring lines:
`ends_in_open_url` recognises a trailing token that carries URL syntax
and ends in `:` `/` `?` `&` `=`; the line's last token and the next
line's first token are then spliced byte-identical around the break.
The check runs in both the whole-line and segment paths (a reference
row's cell segments split right before the URL), so `http:`/`https://`
continuations survive.

## Rotated text keeps its axis

`SourceLine.orientation_deg` carries the layout's text-axis angle
(0/90/180/270).  A rotated line is emitted with a rotated text matrix
`[hscale·cosθ, hscale·sinθ, shear·cosθ−sinθ, shear·sinθ+cosθ]` at its
source origin; θ=0 reproduces the old `[hscale,0,shear,1]`.  Rotated
paragraphs are anchored even without the saturation mock (the reflow
path used to place the text horizontally off-page — 2311.09278's margin
stamp was emitted at y=−32).  Verbatim rotated lines re-emit each run at
its own origin/face; translated rotated lines are width-fitted to the
source ink length, which is recovered from the glyph origins projected on
the text axis (per-glyph `advance` is the page-x component and is ~0 for
a 90° label).  Glyph replay is skipped for rotated lines (its TJ numbers
assume a horizontal text axis); the run-level path handles the rotation.

Measured: 2311.09278 p1 margin stamp `arXiv:…` is back at x=32, y=232
with the source 90° matrix and 20 pt size (trm `[0,17.35,−20,0]`, the
17.35 horizontal fit).

## Text-state continuation: Tc / Tw / Tz / Ts

The effective source advance already folds in the text state:
`Tz` (`Th`) scales it, `Tc`/`Tw` add tracking, `Ts` moves the baseline.
`push_original_glyphs` replays per-glyph positions, so all four are exact
for replays.  For the run-level fallback the fit used to be clamped to
±10 %, which flattened a tracked or condensed heading; it is now fitted
to the run's source advance exactly (clamp 0.5–2.5), so the aggregate
tracking/scaling survives.  Per-run baselines already carry `Ts`
(superscripts/subscripts), and translated word/line placement is fitted
to source ink widths, which include all four parameters.

## Output font companions by source family

`font_family` classifies the source face (sans / serif / monospace).
The writer embeds three Latin companions (Liberation Sans/Serif/Mono)
as subsets over the lines assigned to each family and selects the
companion per line.  A line whose text the companion cannot map (CJK
target text, symbols) falls back to the main `--font` face per line, so
the Chinese path is unchanged while the saturation mock keeps the
source's serif/sans/mono contrast (TUD body/headings stay sans; 2311
body stays serif).  A companion has no bold face; bold lines get a
fill+stroke render mode (`Tr 2`, stroke = 3 % of the size) instead of
the main font's bold overlay.  The main font keeps its `FOverlayBold`
subset.

## Regression guards found by the corpus sweep

- **Protected-span union**: the symbol pass merged a leading bullet into
  a protected URL later in the line by `last_mut().end = symbol_end`,
  producing an inverted range `(15,1)`.  Any line with a bullet plus a
  link crashed the splice (`slice index starts at 15 but ends at 1`,
  eight corpus documents).  Symbol runs are now collected, sorted and
  union-merged; `translate_protected` also clamps ranges to the text and
  never rewinds the cursor.
- **Subset font resolution**: stripping `ABCDEF+` from base names makes
  several CambriaMath subsets equal (`AAAABH+` vs `AAAABG+`), and the
  first match cannot encode bold math glyphs, so whole formula or figure
  label lines fell through to an uncapable output font and disappeared
  (823965316's metric table, arxiv 1901.00596's GCN labels).  Resolution
  now prefers an exact `/BaseFont` match in page resources, then an exact
  form-XObject font, and only then the prefix-insensitive fallback (with
  an encodability preference).  Form imports use the same exact-first
  rule.
- **Leak probes stay on one baseline**: a five-word probe prefix joined
  across visual rows can never appear in the per-row placed whitelist;
  kept code listings and formulas read as false leaks (ER2003 15,
  Vienna 4, ECS 2, paper 1).  `probeable_source` now returns the first
  baseline group of one line, skips math runs and notation-heavy lines,
  and code paragraphs skip the leak probe entirely.
- **Sample boundaries**: a 24-character sample cut split a letter-spaced
  word ("...E o"), and the truncated alphanumeric stream was not a
  subsequence of the placed line (Vienna spurious missing).  Samples are
  built from whole words up to 24 characters, and the readback assertion
  probes the longest 4+ letter word instead of the whole alphanumeric
  stream (a letter-spaced line extracts its runs in a different order).
  When the sample has no such word, the whole token stream is still
  required, so a fully missing overlay line is detected.
