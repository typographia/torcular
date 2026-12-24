# Render gap register

This file is the dispatch basis for the remaining rendering work.  Each open
item has an owner (agent name/worktree), a scope, measurable acceptance and a
status.  Items are merged when they share a code path; reference disagreements
that we deliberately do not follow are listed separately and are **not** open
tasks.

Baseline (2026-11-28, `deps/parity-audit`):

- raster gate: 829 checked / 808 pass / 20 golden-only / 1 known / 0 fail
- live-diff over 0.005: six pages, all registered reference disagreements
- analytic coverage AA is the default for fills, stroke outlines and clip
  masks; `TORCULAR_SUPERSAMPLE_AA=1` restores 4x4 for comparison
- XFA: the current 13-page strict tool reports **0.00178900** and the 35-page
  mean **0.00544513** after M3a + XFA-2a; the earlier M2 figure 0.00151 used a
  different subset/metric, so compare only same-tool numbers.  Scripts are
  never executed.

## Open tasks

### R-AA-2 — analytic coverage for strokes and clip masks (P1 — CLOSED)

**Why.** `scan::exact_aa` is wired only to fills.  `PixmapMut::stroke_path`
strokes into an outline and calls tiny-skia's internal `fill_path`, and
`Mask::fill_path` also uses the 4x4 supersampler.  Stroked rules, dashed
strokes and clip-mask edges still have 16 coverage levels (+/-32 grey levels).

**Scope.**
- tiny-skia: add `stroke_path_exact_aa` (same hairline branch; non-hairline
  branch fills the stroke outline through `fill_path_exact_aa`) and
  `Mask::fill_path_exact_aa`; keep the old entry points.
- torcular-render: route `DrawOp::Path` strokes and the clip-mask builds
  (`cpu.rs` `local.fill_path` sites) through the new methods, under the same
  AA switch; default only after A/B.
- No change to hairline stroking or dashed-path geometry.

**Acceptance.**
- 829-page A/B (same binary, AA toggle): report better/worse/same, worst
  regression, best improvement; no page may cross 0.005 upward.
- gate stays 829/808/21/0; `ch_1`, `9_shapes`, `2_uncolor_tiling` do not regress.
- unit tests: fractional 2 px stroke edge coverage within 1/255; clip mask
  edge equals fill coverage for the same rectangle; empty/degenerate strokes.
- perf: end-to-end stroke-heavy page <=2x; raster-only numbers reported
  (a thin-stroke raster bench may exceed 2x and is recorded, not hidden).

**Status — CLOSED (2026-11-28).**  tiny-skia `7df14f8`, torcular
`7983735`, merged into `torcular-aa` / `deps/parity-audit`.  829-page
raster-live-diff, same binary, only `TORCULAR_SUPERSAMPLE_AA`: 312 better,
65 worse, 452 same; worst regression 0.004240 -> 0.004252 (`fx/FRC_8.2.4`
encrypted-metadata pages, all +1.2e-5), best improvement 0.004968 -> 0.000473
(`third_party/tcpdf/example_063`); no page crosses 0.005 upward.  `ch_1`
0.000932 -> 0.000664, `9_shapes` 0.000526 -> 0.000253, `2_uncolor_tiling`
0.004053 -> 0.002964.  Gate 829 checked / 808 pass / 21 golden-only / 0 fail.
Cost: raster-only 1000-stroke bench 2.3x and clip-mask 1.9x the 4x4 path;
end-to-end 1.28x on a 3000-stroke synthetic page, 1.12x on `ch_1`, 1.49x on
`9_shapes`.  Needs the tiny-skia `aa-strokes` commit adding
`stroke_path_exact_aa` / `Mask::fill_path_exact_aa`.

### XFA-1 — M3a controls and value formatting (P1 — CLOSED)

**Why.** M2 paints absolute-positioned fields but approximates marks and does
not format values; the remaining rect-only fixtures still differ.

**Scope (only this slice).**
- checkButton / radioButton marks per /MK /CA (`4 8 H l n u`), correct
  checked/unchecked geometry; radio dot.
- choiceList: list rows and selected row, combo-box arrow and text.
- passwordEdit: bullet glyphs instead of plain text.
- date/time: XFA picture-pattern formatting for the common
  yyyy-mm-dd / mm/dd/yyyy patterns **without** locale-dependent month names.
- No scripts, no FormCalc, no write-back.

**Acceptance.**
- the 13 M2 pages do not regress; named M3a fixtures (Test_CheckBox, choice
  and password cases) improve MAE against their goldens.
- harness-dependent pages stay out of the strict gate; report them separately.
- `cargo test -p torcular-xfa` and the content XFA tests pass; clippy clean for
  changed crates; no public data-structure change without a proposal.

**Status — CLOSED (2026-11-28).**  commit `569f7c7`, merged as `06ef254`;
independent checks: `torcular-xfa` 17 passed, content 391 passed,
`tools/xfa-page-gate.py` reproduces the numbers below.  Marks follow
CXFA_FFCheckButton/CFWL_CheckBoxTP (sign box deflated by width/4, 1 pt cross,
filled circle for the round radio dot), the combo box uses the 9 pt
drop-down button and CFWL_WidgetTP arrow, password edits show bullets, and
date/time values use the display picture (format/picture or the locale
medium pattern) for numeric pictures.

Acceptance (2026-11-28, 72 dpi, `tools/xfa-page-gate.py`):

- strict 13-page gate: mean 0.00189137 -> 0.00186538, no page worse;
  Test_CheckBox 0.00225808 -> 0.00222809,
  Test_Drop_downList 0.00157983 -> 0.00138264,
  Test_DateField_locale_fr_CA 0.00207925 -> 0.00202231,
  Test_DateField_locale_zh_CN 0.00207248 -> 0.00202887.
- whole 35-page corpus: 0.00553456 -> 0.00552204; 7 improved, 0 worse.
- passwordEdit masking is covered by a unit test; the only corpus password
  fixture is script-gated (its initialize script writes 123), so that page's
  MAE is unchanged.  Month-name pictures (en_* and nl_NL), CJK date units
  (zh_HK) and the Date_FormCale / MouseEvents harness pages are outside the
  strict gate.

Commands:

    systemd-run --user --scope -p MemoryMax=2G -p MemorySwapMax=0 -p RuntimeMaxSec=180 cargo test -p torcular-xfa
    systemd-run --user --scope -p MemoryMax=2G -p MemorySwapMax=0 -p RuntimeMaxSec=180 cargo test -p torcular-content --lib xfa
    python3 tools/xfa-page-gate.py --corpus <refs>/engines/pdfium/testing/corpus/xfa_specific \
        --binary target/debug/torcular --baseline tools/xfa-page-baseline.json

### XFA-2 — structural XFA

#### XFA-2a — rich text, glyph fallback, date literals (P2 — CLOSED)

Commit `5c4e495`.  Rich-text runs read `<font size/color/face>`, `<b>/<i>` and
inline CSS; a missing glyph no longer drops the whole string (the failing
characters get a fallback face); month names come from the document
`calendarSymbols` with en/fr/nl built-ins; zh_HK date literals render.

- strict 13-page mean 0.00186538 -> **0.00178900** (no page worse)
- 35-page mean 0.00552204 -> **0.00544513**
- Test_PasswordField 0.00375 -> 0.00246 (caption 16 pt), Test_CheckBox
  0.00223 -> 0.00194 (full-width colon), all eight DateField locales improve
- `torcular-xfa` 22 tests, content 391 tests

Known limits: one run cannot carry mixed span styles (the item is dropped
with a warning); fallback segments use CID default advances inside the run;
month names only for `calendarSymbols` locales plus en/fr/nl; E/G/A/Z
patterns stay raw; the password value remains script-gated.

#### XFA-2b — tables, flow, barcode, multi-pageArea (P3 product backlog)

The remaining XFA corpus outliers are harness/script-dependent:
`bug_434` (table whose golden includes script-produced result columns),
`barcode_test` (barcode data from script), `rotate` (line art).  Full
flow/auto-height, repeated subforms, barcode encoders and multi-pageArea
pagination are product features, not renderer-parity blockers for the strict
35-page set (current mean 0.005445).  Revisit only with a product requirement
and a non-scripted fixture.

### FORM-1 — AcroForm theme frame (closed 2026-11-29)

A widget with no `/MK /BC` gets pdfium's form-theme frame instead of a solid
0.749 border: a 1 pt bevel straddling the widget edge, light grey 242 on the
top/left half-band and dark grey 174 on the bottom/right half-band and on the
outer rim (`CFX_RenderDevice::DrawBorder`, kBeveled branch,
`core/fxge/cfx_renderdevice.cpp:1468-1533`; pdfium's reference build draws the
same pair around an unchecked box).  An explicit `/MK /BC` keeps the solid
ring, and a non-Solid `/BS` keeps `emit_free_text_border`.

`check_box_no_color` page MAE against live pdfium at 72 dpi 0.00025 -> 0.00012
and against the golden 0.00135 -> 0.00128; the raster gate stays at
829/808/21/0.  Acceptance:

    tools/with-memory-limit.sh python3 tools/golden-corpus.py \
        --corpus ../refs/engines/pdfium/testing/corpus --limit 100000
    python3 tools/raster-live-diff.py --corpus <one-page-dir> --blocks 0

Choice/listbox generated appearances are not covered by the corpus.

### TRICKY-1 — constructed TRICKY fixture (P3 — CLOSED)

The rule and unit test existed (cpop-renamed Liberation), but no real document
exercised the interpreter.  A spec-built PDF fixture now does:
`crates/torcular-cli/tests/fixtures/tricky.pdf` embeds the same Liberation
Sans subset on two pages; page 1's family is `cpop Test` (FreeType's TRICKY
list), page 2's is `Liberation Sans`.  Both draw a 100 pt "A" through a
standard `/FontFile2` + `/FontDescriptor` font dictionary.

`crates/torcular-cli/tests/tricky.rs` renders both pages and asserts the PNGs
differ.  That can only happen when the TRICKY page takes the FreeType hinted
outline and the ordinary page takes skrifa's unhinted one; both pages are
identical if the branch is removed.  Measured difference: 478 px of 60,000
at 72 dpi; no real-world font needed.

### CJK-1 — bundled CJK policy (CLOSED 2026-12-02: do not bundle)

Decision: the CLI does not enable `cjk-bundled-fonts`; no CJK face is bundled
into the shipped binary.  Callers that need CJK glyphs supply a face
(`translate --font`) or enable native system fonts; the library keeps the
`cjk-bundled-fonts` feature as an explicit opt-in for product builds that
accept the size cost.  `ch_1` is therefore a system-font/reference difference,
not a blocker.  This closes the product decision without adding ~47 MB.
Gate after removing the CLI feature: 829 checked / 808 pass / 20 golden-only /
1 known (`ch_1.pdf`) / 0 fail; the page moved from golden-only to the existing
known-difference list rather than failing.

## Accepted reference differences (not tasks)

| Page | Difference |
|---|---|
| `gradient_many_stops` | golden and live pdfium disagree; we match golden |
| `bug_743` | pdfium does not paint a Type3 glyph filled with a shading pattern; spec wins |
| `1m_diff_lsjdf` | corrupt-file recovery (pdfium keeps first body, we/pdf.js keep later) |
| `3_interpolate_image` | pdfium/MuPDF ignore CalRGB for image samples; spec/pdf.js/Poppler/GS convert |
| `3bigpreview` | pdfium rounds fractional tile steps up (spec wants /XStep multiples) + substitute face |
| `xfermodes2` | golden and live pdfium use different blend backends |
| annotation flags | pdfium/pdf.js paint Invisible/NoView; default screen mode hides per spec, `--annotations` selects |
| TCPDF pages | glyph-bitmap AA fingerprint (FreeType hinted grid), not a path-raster gap |

## Closure rule

A task closes only when its acceptance commands are recorded in this file and
the gate plus the task's A/B are green.  When no P1/P2 task remains, the
renderer moves to the next phase (translation/write-back work); P3 items are
reported as known differences, not blockers.

**Status 2026-12-03: no P1/P2/P3 render task is open.**  The raster gate is
829 checked / 808 pass / 20 golden-only / 1 known / 0 fail, the XFA 13-page
strict tool exits 0 and the 35-page mean is 0.00524692.  The remaining
above-0.005 pages are registered reference disagreements (TCPDF glyph AA,
gradient_many_stops golden-vs-pdfium split, pattern stepping), not engine
rules to fix.  P3 items (TRICKY-1,
CJK-1, XFA-2b) are known differences or product decisions; the
tracked renderer corpus is at gate 829/808/21/0 with the analytic rasteriser
for fills, strokes and clip masks.
## Reader/render closure (2026-12-03)

No engine render task is open.  Evidence:

- raster gate: 829 checked / 808 pass / 20 golden-only / 1 known / 0 fail;
  the one known page is `ch_1.pdf` (CJK substitute-face glyph phase, not a
  rule gap).
- XFA page gate: 13 strict pages exit 0; 35-page mean 0.00524692.
- text gate: 836 checked / 460 pass / 0 fail / 376 skip; the 35 dynamic-XFA
  pages are skipped because pdf.js getTextContent() only exposes the
  placeholder while Torcular extracts the laid-out template text (covered by
  the XFA gate), and the four public-key pages are skipped as
  `encryption-key-required` because both pdfium-dump and pdf.js fail to open
  them without a recipient key.  The corpus tools accept
  `TORCULAR_PUBSEC_KEY` (or the checked-in fixture key) and never downgrade
  symmetric security-handler failures to skips.

Accepted reference disagreements are listed in
`tools/known-differences.toml`: `gradient_many_stops` (golden vs local
pdfium split; our per-pixel output matches local pdfium at MAE 0), the
TCPDF glyph-AA family (FreeType hinted-grid phase), fractional tiling
stepping (pdfium's own fixed bug), CalRGB sample handling (spec/pdf.js
rather than pdfium) and damaged-file recovery.

### Explicitly blank, with reasons

- **WebGL2 tile compositor** — the Canvas2D/tile renderer is complete and
  passes the raster gate; WebGL2 is a host pan/zoom performance feature,
  with no PDF-spec or reference-engine rule to implement.
- **Form overlay focus/submit UI** — host application UI.  The engine
  exposes `document_form_fields`, field values, `save_with_form_values` and
  the JS provider boundary; an embedder can build the overlay without new
  renderer work.
- **a11y reporting** — the structure tree, roles, MCIDs and item-level text
  are exposed; producing an accessibility DOM/report is host UI.
- **Annotation authoring (stamp/ink/caret)** — reader parses and paints
  annotation appearances; creating new annotations is editing, outside the
  reader/translation mission.
- **Adobe.PubSec** — decryption, not rendering; CMS EnvelopedData unwrap
  (RSA PKCS#1 v1.5 + PEM recipient key) and `torcular text|layout|render|xfa
  --pubsec-key` extract the compliant S5 fixture, but the FRC fixtures label
  `/AESV2` with a 24-byte DES-EDE3 key and PKCS#12 bundles are not parsed.
  Corpus gates record these as `encryption-key-required` skips only when the
  references also fail without a key.
- **XFA dynamic scripts** — static XFA layout/painter/writer is complete;
  FormCalc/JavaScript execution is a separate sandbox item.
- **ICC per-transform LUT / form resource scoped stack** — performance-only
  follow-ups; current outputs are byte-identical, so they are not fidelity
  gaps.

### Translation interfaces kept

- `LayoutPage::text_items()` and `text_item_lines()` expose per-item text,
  the full matrix, direction, per-item bidi level, per-character line
  levels, ordered bidi spans, line/column/eol and line text;
  `text_item_lines_for()` lets the web selection layer reuse materialised
  items.  A contiguous RTL paint run inside an LTR line is now reversed to
  logical order.
- `DocIr` (`SourceGlyph`/`SourceLine`/`Seg`/`SegText`) and layout `regions`
  remain the translation-facing units; regions are the no-translate zones.
- The CLI default `text` path stays run-based to keep the T2 baseline;
  viewer/selection and translation consume the item layer, so switching it
  later is an interface-preserving change.

Item-layer bidi spans are now split at bidi boundaries: `TextItemLine.spans`
covers `text` with `(item, start, end)` character ranges and an item may
appear more than once (`example_018.pdf` p1 y=516.70 closes the mixed-direction
case).  Mixed vertical/horizontal grouping and double-column merging were
re-checked (2026-12-03) and are not gaps: lines stay separate per writing mode
by design (`5.2.pdf`: 13 horizontal + 3 vertical), and the EOL-only rule gives
110 item lines on `10228056.pdf` p1 (run 110, pdf.js 109) with no
cross-column merge.

### Automated audit

`python3 tools/render-gap-audit.py` parses every open (`- [ ]`) and
partial (`- [~]`) bullet in `docs/notes/TODO.md`, including indented
continuation lines, and requires an explicit classification (translation,
host/UI, scripting, decryption, parsing, performance or the reader text
layer).  Its current output is:

```
open bullets: 14; all classified non-raster
  decryption: 2
  host-ui: 3
  parsing: 3
  performance: 1
  scripting: 1
  signatures: 1
  translation: 3
partial bullets: 1; all classified non-raster
  host-ui: 1
render-related open bullets: 0
render-related partial bullets: 0
```

The former `[~]` text-layer bullet is closed by the bidi-span work above; the
remaining partial bullet is host/UI work.  Any unclassified bullet makes the
tool exit 1.  This is the check that keeps the render list empty instead of
relying on prose.
