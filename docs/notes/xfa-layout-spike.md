# XFA layout and rendering — feasibility note

> 2026-11-27, branch xfa-spike (worktree /tmp/xfa-agent).  Spike only: the main
> checkout is untouched.  The geometry engine and the diff tool are in this
> branch; nothing is wired into the renderer yet.

## 1. Question

Can Torcular render the checked-in XFA corpus, and if so what is the smallest
useful slice?  Today torcular-xfa reads packets and datasets, and the page
renderer paints the AcroForm widget tree.  XFA-only documents therefore render
only the fallback page content ("Please wait...").

## 2. Corpus evidence

Path: refs/engines/pdfium/testing/corpus/xfa_specific.

| Fact | Value |
| --- | --- |
| PDFs | 35, one page each |
| Golden PNGs | 222 (base _expected.pdf.0.png plus skia, skia_mac, skia_win variants) |
| /NeedsRendering | true on all 35 |
| AcroForm /Fields | empty on all 35 (pure XFA) |
| dynamicRender | required on all 35 (config packet) |
| Page content stream | only the 960-byte "Please wait..." fallback |
| Template elements | 76 field, 87 draw, 121 textEdit, 9 dateTimeEdit, 8 checkButton, 14 button, 2 barcode, 2 choiceList, 1 numericEdit, 1 passwordEdit |
| Script/event docs | 21 of 35 |
| Script-free docs | 14 of 35 |
| Multiple pageArea | 6 (the PagePosition cases) |
| Tables | 1 (bug_434) |
| Barcodes | 1 page (barcode_test, PDF417 + QR) |

The public pdfium build used as the oracle has pdf_enable_xfa = false
(~/.cache/torcular/pdfium-8125/args.gn), and FPDF_LoadXFA is a stub that
returns false (fpdfsdk/fpdf_view.cpp:378-391).  pdfium-dump on these pages
returns only the fallback text; earlier sampling gave us-live = 0.0 against the
golden (both blank where XFA should be) while the golden contains the form.

The goldens are Acrobat/XFA output.  Some also depend on the pdfium XFA test
harness, not only on the PDF:

- fx/*/test_summary.txt says the test program checks the current system date
  (the DateField cases) or compares all five generated pages (PagePosition);
- the en_US DateField golden prints the literal debug string locale="en_US" in
  a draw field that is empty in the template, because the harness script writes
  it at run time;
- MouseEvents_enter/exit capture hover state (the whole field is highlighted or
  filled), which a static layout cannot reproduce.

Consequence: the golden is the only content reference, but not every golden is
fully derivable from the file.  Those pages must be excluded from a strict XFA
gate or recorded as harness-dependent.

## 3. Reference hierarchy for XFA

| Area | Reference | Note |
| --- | --- | --- |
| What the page should contain | checked-in golden | Acrobat/XFA engine output |
| Layout geometry rules | pdfium xfa/ source | the engine is in-tree (xfa/fxfa/layout, 5.1k lines) but disabled in the public build, so it is a rule source, not an oracle |
| Second opinion | pdf.js src/core/xfa | full implementation, but it generates XHTML/CSS (template.js, 6.6k lines) and is not directly portable |
| Build oracle | pdfium with pdf_enable_xfa = true | requires pdf_enable_v8 = true and the blink GC plugin; heavy (v8 tree, long build).  Not attempted in this spike. |

So: copy geometry rules from pdfium source with file/line pointers; validate
against golden pixels; do not invent coefficients.

## 4. Verdict

A full XFA engine is out of scope: layout, data binding, FormCalc/JavaScript,
locale formatting, barcodes and pagination together are tens of thousands of
lines in pdf.js/pdfium.

The corpus, however, is almost entirely absolutely positioned: fields and draws
carry x/y/w/h, and only the button row uses a trivial tb flow.  A native subset
that resolves pages, fields, captions, margins, borders and single-line text is
therefore feasible and useful:

- 13 of 35 documents are rectangular-widget forms with no scripts and no
  tables; the spike reproduces all of their box geometry within 1 px;
- the remaining pages are missing one feature each (script state, date
  formatting, table layout, barcode, graphics), which gives a clean milestone
  order rather than a wall.

Note the terminology: these are dynamic XFA templates
(dynamicRender = required), not static XFA.  Classic static XFA forms ship their
content in the page stream and need no layout; this corpus needs layout because
the page stream is only a placeholder.

## 5. Architecture options

| Option | Idea | Verdict |
| --- | --- | --- |
| A. Synthetic content stream | Build a PDF content stream + font resources from the template | Rejected. Needs resource/font dictionary assembly, duplicates the text layout, and hides XFA fields from the item text layer. |
| B. Widget annotations + AP | Emit one annotation per XFA field | Rejected. XFA fields are not AcroForm widget annotations; annotations are painted after text selection and translation would not see them. |
| C. Native layout IR | XfaLayoutPage -> adapter -> LayoutPage + DisplayList | Recommended. Reuses the interpreter's font substitution, shaping and glyph raster; fields become normal page marks and enter the text layer. |

Recommended pipeline:

    XfaForm (template + datasets)
        -> torcular_xfa::layout::layout_page  (boxes, runs)      [spike, done]
        -> torcular_content::xfa_paint        (glyphs + DrawOps) [next]
        -> torcular_layout::LayoutPage + torcular_render::DisplayList
        -> existing CPU renderer / text layer / translate

Where to plug in:

- Page policy.  When form_model() == Xfa, paint the XFA layout and skip the page
  content stream (it is only the fallback).  If a page does carry real content
  as a background, paint the content first and overlay XFA; the corpus has no
  such page, so start with the replace rule and record it.
- Fonts.  XFA typeface names are not embedded.  Map them through the existing
  substitute path (torcular_content::substitute, pdf.js standard fonts +
  aliases).  Text anchors are font-independent; glyph raster is not.
- Text layer.  Push XFA runs into LayoutPage glyphs so text, search, item lines
  and translation see them.  Writing translated values back is a separate
  problem (edit datasets or the template value, not the page stream).
- Data binding (minimum).  Field SOM name -> datasets path (existing
  XfaForm::field_values, exact then shortest suffix), then template <value>.
  XFDF and datasets are already flattened by the crate.

## 6. Layout rules ported in the spike

All coordinates are top-left in the template; the public API converts to PDF
user space (bottom-left, points).

| Rule | Source |
| --- | --- |
| Page size = medium/@short x @long; body origin = contentArea/@x,@y | XFA template |
| Page area selection by pagePosition (first, only, rest, last, any/absent) | XFA 3.3 page set |
| Field rect = parent origin + x,y,w,h; children without coordinates stack top-to-bottom | cxfa_fffield.cpp, cxfa_contentlayoutprocessor.cpp |
| Margin insets deflate the field before the caption is split off | cxfa_fffield.cpp:186-284 (CapPlacement) |
| Caption reserve is clamped to width/height; placement defaults to left | cxfa_caption.cpp:61-68 |
| Check button shrinks to the UI size (default 10pt), aligned by para | cxfa_node.cpp:4208-4215, cxfa_ffcheckbutton.cpp:104-160 |
| Default edge thickness 0.5pt | cxfa_edge.cpp:28 |
| Lowered/raised 3D colours #808080/#FFFFFF outer, #404040/#C0C0C0 inner | cxfa_box.cpp:341-360 |
| Line height = 1.2 x font size; a single line box is one font size, middle-aligned by (h - size)/2 | cxfa_node.cpp:2430, 3890-4008 |
| Unfilled widgets paint #F1F4FF in the goldens | golden sampling; pdfium theme uses white (cfwl_edittp.cpp:49), so this intentionally follows the golden |

The baseline inside a line needs the resolved font's ascent.  The spike uses
0.8 x size only to print a baseline; the diff metric therefore compares the ink
centre with the line box centre, which is font-independent.  The painter must
use the real font ascent.

## 7. Spike implementation

Files in xfa-spike:

- crates/torcular-xfa/src/layout.rs — template XML tree, units, page-area
  selection, container walk, field/draw geometry, captions, margins, borders,
  values, warnings.
- crates/torcular-xfa/examples/xfa_layout.rs — prints one page as JSON.
- tools/xfa-layout-diff.py — runs the example, measures the golden ink in each
  predicted window and reports residuals.

Metric: for borders, predicted rect vs the golden ink bounding box in a
4-pixel window; for text, predicted origin vs golden ink left, and predicted
line-box centre vs golden ink centre.

13 rectangular-widget documents (14 script-free minus RadioButton):

| Metric | mean | p95 | max |
| --- | --- | --- | --- |
| border left | 0.70 | 0.84 | 0.84 |
| border top | 0.68 | 0.84 | 0.84 |
| border right | 0.17 | 0.70 | 0.84 |
| border bottom | 0.33 | 0.77 | 0.84 |
| text dx | 0.75 | 1.58 | 1.58 |
| text vertical centre | 0.72 | 1.08 | 1.08 |

Sample (Test_TextField.pdf, 3 items): border dL=-0.70 dT=-0.84 dR=+0.09
dB=+0.32; caption dx=-0.84, value dx=-1.20; both dy_center=+0.74 pixels, at
72 dpi.

Whole corpus (35 pages, 87 borders, 110 text runs): border left/top/bottom means
1.07/1.22/1.40 px; the outliers are known gaps — MouseEvents hover state
(4.7 px), RadioButton round shape (4.2 px), bug_434 table cells (46 px) and
table text (285 px).  rotate.pdf yields no items because it is a shape draw
with a line/rectangle UI.

Current renderer baseline on the 14 script-free pages: mean MAE 0.0124 against
the golden (fallback text only), i.e. the golden content is entirely missing.

Tests: cargo test -p torcular-xfa (10 tests, 2 new geometry tests).  The tests
were run under systemd-run --user --scope -p MemoryMax=2G -p MemorySwapMax=0
-p RuntimeMaxSec=180.

Warnings emitted by the layout for unsupported features: scripts, table layout,
date/time locale formatting, barcode generation, check-mark raster, rich-text
flattening, multi-page-area selection.

## 8. Milestones

| Milestone | Content | Exit criterion |
| --- | --- | --- |
| M1 (done) | template parser, absolute layout, captions, margins, borders, JSON diff | 13 docs, boxes <=1 px, text anchors <=1.6 px |
| M2 (done in this branch) | painter adapter: glyphs -> LayoutPage, paths -> DisplayList, XFA-only page replacement, real font ascent | 13 docs render; block diff explains every differing block; no page worse than the fallback baseline |
| M3 | controls and formatting: check/radio marks, choice list, password bullets, barcode encoders, date/time locale patterns, table layout, FormCalc via torcular-js | checkpoint fixtures per feature; script-free set fully reproduced |
| M4 | flow subforms with auto height, dynamic pagination, PagePosition multi-page, data binding refresh | the 6 PagePosition pages and a real dynamic form |
| M5 | writer/translation: edit datasets/template values, flatten, export to AcroForm | round-trip the XFA corpus through translate |

M2 is the only milestone that changes the renderer; it touches torcular-content
and torcular-layout, not torcular-render (the display list already has every op
needed).

## 9. Risks

1. Golden reproducibility.  10+ pages depend on test-harness scripts or hover
   state; they cannot be gated pixel-exactly.  Record them as
   harness-dependent, do not fit rules to them.
2. No XFA oracle.  Public pdfium cannot render XFA.  A private oracle build
   needs v8 + XFA and the blink GC plugin; budget a day and a large v8 build, or
   accept golden-only validation.
3. Fonts.  Myriad Pro is not available; glyph shapes and some vertical metrics
   differ.  Anchors and boxes are unaffected, which is why the spike metric is
   geometric.
4. Dynamic flow.  Absolute positioning covers this corpus, but real dynamic
   forms (tables, repeated subforms, auto-height) need the flow engine from M4.
   Do not advertise general XFA support after M2.
5. Security.  XFA scripts and FormCalc are untrusted input; keep them in the
   existing sandbox and do not execute during a plain render.
6. Translation/writer semantics.  XFA text is not page content; translating it
   means editing values, not streams.  The existing translate path will not work
   unchanged.

## 10. Verification

    cd /tmp/xfa-agent
    cargo build -p torcular-xfa --example xfa_layout
    cargo test -p torcular-xfa          # under the systemd-run memory cap

    ./target/debug/examples/xfa_layout \
      /home/nzinfo/src.pdfium/refs/engines/pdfium/testing/corpus/xfa_specific/fx/test_case_0030/Test_TextField.pdf

    python3 tools/xfa-layout-diff.py \
      --binary target/debug/examples/xfa_layout \
      --corpus /home/nzinfo/src.pdfium/refs/engines/pdfium/testing/corpus/xfa_specific \
      --pattern 'fx/test_case_0030/*.pdf'

## 11. Decisions requested

1. Accept the golden as the XFA content oracle and pdfium xfa/ source as the
   geometry reference (no XFA-capable oracle build for now)?
2. Exclude the harness/script-dependent goldens (MouseEvents, the date debug
   string, bug_434 results) from the XFA gate and gate them per feature instead?
3. Approve M2 (painter adapter + page replacement) as the next slice.

## 12. M2 implementation

Branch `xfa-spike`, worktree `/tmp/xfa-agent`.  The page replacement lives in
NaN; the geometry engine stays in `torcular-xfa`.

### Interface

```rust
// torcular-content::xfa_page
pub enum XfaPaintOutcome { NotXfa, Painted { warnings: Vec<String> }, Failed(String) }
pub struct XfaPageRender { pub layout: LayoutPage, pub display_list: DisplayList, pub warnings: Vec<String> }

pub fn page_is_xfa_fallback(doc: &Document, page_id: ObjectId) -> bool;
pub fn paint_xfa_page(&mut Interpreter, doc: &Document, page_id: ObjectId,
                      page_number: u32, search: &FontSearch) -> XfaPaintOutcome;
pub fn layout_xfa_page(doc: &Document, page_id: ObjectId, page_index: u32,
                       page_box: &PageBox, search: &FontSearch, paint_glyphs: bool)
    -> Result<Option<XfaPageRender>, XfaError>;
```

`layout_xfa_page` is the requested `layout_page -> (LayoutPage, DisplayList)`
equivalent.  It cannot live in `torcular-xfa`: that crate has no dependency on
`torcular-layout`/`torcular-render`, and adding one to `torcular-content`
would create a package cycle (`torcular-content -> torcular-xfa` already exists).
The geometry entry point stays `torcular_xfa::layout::layout_page`; the painter and
its font machinery are in the crate that owns them.

### Replacement rule

`page_is_xfa_fallback` requires all three:

1. `torcular_xfa::form_model(doc) == FormModel::Xfa` (catalog
   `/NeedsRendering` true and no non-signature `/Fields`);
2. a readable `template` packet;
3. a content stream of at most 2048 bytes containing `Please wait` (the
   corpus placeholder is 960 bytes).

A page with any other content keeps its content stream.  A template that fails
to lay out also falls back to the stream, so an unsupported document behaves
as before.  Scripts and FormCalc are not executed; the layout warnings are
printed by the CLI.

The on-demand page loader (`LazyDocument::page_document`) now also loads the
catalog's `/AcroForm` closure when `/NeedsRendering` is present: the form
model is document-level and is not reachable from the page closure.  Without
this a default (non-`--eager`) `torcular render` could not see the XFA form.

### Painting

- Text: `Interpreter::draw_xfa_text` sets a plain fill text state and calls
  the existing `show_string` path.  Glyphs enter `LayoutPage` exactly like
  `Tj` text, so `text`, `search`, `layout items` and `translate` see the
  fields.  Fonts come from the existing substitute path: the XFA typeface is
  turned into a synthetic `/BaseFont` name (style suffix `Bold`/`Italic`), and
  an unknown family falls back to Helvetica/Liberation Sans, the direction
  pdfium's font mapper takes.  Widths for alignment and the outline for paint
  come from that same face; the baseline uses the face's real ascent.
- Borders: fill plus a centred solid stroke; the 3-D styles use a four-bar band
  inside the box.  The goldens put the light band on top/left for `lowered`
  (the opposite of `CXFA_Rectangle::StrokeLowered`), and the golden is the
  appearance reference, so the colours follow it.
- Check boxes: the layout no longer applies the editable-field fill
  (`#F1F4FF`) to a check box; the goldens leave it white.  The on-state mark
  is drawn as an X for M2 (M3 owns the real mark).

### Results (72 dpi, page MAE against the golden, `render ... --dpi 72`)

13 script-free rectangular-widget pages:

| page | fallback | M2 |
| --- | --- | --- |
| Test_TextField | 0.01177 | 0.00064 |
| Test_NumericField | 0.01201 | 0.00080 |
| data_binding | 0.01197 | 0.00132 |
| Test_Drop_downList | 0.01242 | 0.00120 |
| Test_CheckBox | 0.01306 | 0.00172 |
| Test_DateField_locale_en_US | 0.01248 | 0.00178 |
| mean over the 13 | 0.01250 | 0.00151 |

All 35 XFA pages improve against their golden, including the harness-dependent
ones and the known-gap pages: bug_434 table 0.06333 -> 0.05768, rotate
0.02597 -> 0.01578, barcode_test 0.02377 -> 0.01369.  The 10 harness/script
pages are still excluded from a strict gate (hover state, the script-printed
locale string, current-date output, the bug_434 result columns); M2 only
records that replacing the fallback never makes them worse.

### Known gaps after M2

- Date/time fields print their raw value ("20160406"); locale patterns are M3.
- Choice lists have no drop-down arrow; check marks are an X approximation.
- Data binding is template-local; a `bind match="global"` value that the
  golden takes from the harness stays at the template value.
- Barcodes, images, table layout, rich text and multi-page-area pagination are
  reported as warnings and painted as nothing (or as their boxes).
- The fallback page's own stream is replaced, not overlaid: a page with a real
  content background plus an XFA foreground is left on the content path.

### Verification

```
cargo build -p torcular-cli
cargo test -p torcular-xfa
cargo test -p torcular-content --lib xfa_page   # 3 tests

./target/debug/torcular render <pdf> 1 --out out.png --dpi 72
./target/debug/torcular layout dump <pdf> 1      # captions/values in the IR
./target/debug/torcular text <pdf> 1             # fields in the text layer
```

All cargo commands ran under
`systemd-run --user --scope -p MemoryMax=2G -p MemorySwapMax=0 -p RuntimeMaxSec=180`
(builds used 6G / 600s).  `cargo clippy -p torcular-xfa --no-deps --all-targets`
`-- -D warnings` passes; the new `xfa_page.rs` and the `draw_xfa_text` block
produce no clippy diagnostics.  The rest of `torcular-content` already had
toolchain-version warnings under `-D warnings` before this branch.

### Dynamic XFA script slice (2026-12-26)

`torcular-xfa/src/script.rs` runs load-time JS events in the existing sandbox
with a self-contained `xfa.form`/global field environment (`rawValue`,
`formattedValue`, `value`, `isNull`, `resolveNode`, `xfa.host`), bounded
sizes and deterministic skip records for FormCalc/host errors.  Lifecycle is
`initialize` → `formReady` → `calculate` (up to 4 fixpoint passes); returned
SOM-path values overlay layout/painter text, barcodes, checkboxes, lists and
date fields via `XfaForm::with_field_values`/`layout_xfa_page_with_updates`.
Web `xfa_run_load_scripts` uses the host provider or optional QuickJS.
Rendering still never executes scripts implicitly; validate/click/change/hover
triggers are explicit APIs.  A bounded Rust FormCalc interpreter (field paths,
arithmetic/comparison/logic, `if`/`then`/`else`/`endif`, `rawValue` writes)
runs without a JS host, `resetData` restores template defaults, repeated
field updates target one SOM instance, and web exposes
`xfa_run_validate`/`xfa_run_click`/`xfa_run_mouse_enter`/`xfa_run_mouse_exit`/
`xfa_run_change`/`xfa_run_trigger`/`xfa_run_hover` plus
`xfa_write_updates`/`xfa_run_load_scripts_and_write`/
`xfa_run_trigger_and_write`; script/UI updates persist into `/XFA` datasets
(including repeated `[n]` siblings), XFDF `data` packets and template
field/draw defaults, and CLI `torcular xfa --run-load|--trigger|--update
--out` writes the same.  FormCalc covers aggregates, string/date/time
builtins, finance functions (`Apr`, `Cterm`, `FV`, `Ipmt`, `NPV`, `Pmt`,
`PPmt`, `PV`, `Rate`, `Term`) with bounded periods/iterations, `Date()`/
`Time()` through the host clock (UTC; wasm falls back to 1970-01-01),
`Num2GMTime`, indexed/wildcard refs and `resolveNode`.  `Get`/`Post`/`Put`
go through an explicit `XfaScriptHost::formcalc_host_call` policy hook; the
default rejects them with an explicit network-disabled error, and no code in
this crate performs network I/O (calls are capped at 8, arguments at 256 KiB).
Repeated-subform template events expand per concrete indexed SOM instance
(`Items[n].V`), so relative writes and `[n]` triggers update one sibling
without clobbering others and write back to the matching datasets leaf.
Rendering still never executes scripts implicitly: load/validate/click/
mouse/change triggers and layout updates remain explicit APIs.  Wave 8 adds
bounded `Eval`/`Parse`, `Encode`/`Decode` (URL/HTML/XML plus Base64/Hex),
`UnitType`/`UnitValue`, deterministic v4-shaped `Uuid`, local `var`, bounded
`for`/`while` (1024 iterations) with `break`/`continue`/`elseif`/multiline
headers, and `Eval` recursion depth 8.  Wave 9 adds the defaulted
`XfaScriptHost::formcalc_timezone_offset_minutes()` hook (default UTC,
-840..=840), localized Date()/Time() with rollover, GMT±HH:MM zoned
formatting, Num2GMTime/Time2Num/IsoTime2Num timezone handling, bounded
`foreach`, and script `return`/`exit`.  Remaining limits: deterministic
(non-crypto) `Uuid`, `Parse` date/numeric pattern subset, unsupported JSON
Encode selector, user functions/`do`/`throw`, and the default native clock
reading the wall clock.  Tests: xfa 180, web 98 `xfa,js-qjs` features, content
lib 905, CLI 110 with `layout-head` + integration.

