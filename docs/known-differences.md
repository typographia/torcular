# Known differences

These are the T1 reference notes in the first 400 C1 resources.  All were
checked against pdf.js `getTextContent()` as the text-semantics oracle.  Six
are pdfium-only text-page defects; pdf.js agrees with Torcular, so
`corpus-check.py` counts them as **pdfjs-confirmed**, not failures.  The seventh
is a font-substitution case where both engines depend on substitute metrics.
None is an unexplained drift in glyph placement.

`tools/corpus-check.py` reads the same entries from
`tools/known-differences.toml`; each entry has an owner, the pdf.js evidence
and an expiry so a compatibility note cannot silently become permanent.
Entries with `verdict = "pdfjs"` are reported separately as pdf.js-confirmed;
`corpus-check.py` runs the pdf.js text dump at gate time and requires the
normalized text to match Torcular before accepting the verdict.

| File | pdfium difference | pdf.js evidence | Category |
|---|---|---|---|
| `bug_1591.pdf` | pdfium's text page falls back to the raw character codes (`1`, `2`) for a Type3 font whose `/Differences` names are `uniE022`/`uniE023`, and marks the glyphs `unicode_error`. Torcular decodes the names to U+E022/U+E023. | pdf.js returns `\ue022\ue023\ue022`, matching Torcular. | pdfium Type3 text fallback |
| `bug_1769.pdf` | pdfium's text page drops two glyphs from a form XObject when separate `Tj` operations are painted through a `0.001` form matrix. Torcular keeps the complete run. | pdf.js returns two `world` runs at `(50,100)` and `(200,100)`, matching Torcular. | pdfium text-page bug |
| `bug_431824298.pdf` | pdfium drops the trailing hyphen at the end of a line. | pdf.js returns `-hello--world-借款`, matching Torcular. | pdfium text-page heuristic |
| `bug_781804.pdf` | pdfium drops a hyphen between two text runs. | pdf.js returns `Verita-serumUser‐generated`, matching Torcular. | pdfium text-page heuristic |
| `bug_921.pdf` | pdfium drops single-character text objects in a non-embedded Type0/Identity-H font. | pdf.js returns 228 non-space characters, including the five pdfium omits, matching Torcular. | pdfium text-page heuristic |
| `bug_601362.pdf` | Calibri Italic is not embedded and the file has no usable `/Widths`; pdfium uses its built-in generic face, while Torcular resolves Calibri/Carlito or falls back to Liberation Sans Italic. | pdf.js returns the same text runs (`Test`, space, `file.`); the two references choose different substitute faces. | font substitution |
| `redact_shared_marked_form.pdf` | pdfium extracts text from only the first invocation of a shared Form XObject. | pdf.js returns two `SECRET keep` runs at `(50,100)` and `(50,300)`, matching Torcular. | pdfium form-text deduplication |

## Extended C2

The full 836-document C2 run has no unexplained T1 failures.  It adds eleven
pdf.js-confirmed entries and one known RTL entry:

- `ch_7_10.pdf`, `ch_7_11.pdf`, `ch_7_12.pdf`, `ch_7_14.pdf`, `ch_7_15.pdf`,
  `050_extra_m.pdf` and `test_m.pdf` are vertical-writing pages.  pdfium's
  `FPDFText_GetCharOrigin` reports a glyph-box origin, while pdf.js's transform
  `e/f` matches Torcular's text-matrix origin.
- `1m_diff_lsjdf.pdf`: pdfium decodes the simple-font bytes as `l/s/j/d/f`;
  pdf.js and Torcular both see the four `X` glyphs in the content stream.
- `example_001.pdf`: pdfium measures both overlapping TCPDF footer copies;
  Torcular keeps the second in semantic text but excludes it from T1 geometry
  as a paint duplicate.
- `example_033.pdf`: pdfium maps part of the embedded font to different
  Unicode and shifts some origins by less than 0.04 pt; the pdf.js line text
  matches all 35 Torcular lines.
- `example_018.pdf` is recorded as `known` rather than pdfjs-confirmed because
  bidi text order makes the whole-page pdf.js cross-check unsuitable.  pdfium
  repeats nine Arabic vowel/shaped glyphs at identical text matrices; pdf.js
  exposes one shaped run per origin, matching Torcular.

T2 has several oracle limitations of its own.  RTL lines are reordered from
painted visual order into logical order with the Unicode Bidirectional
Algorithm; when pdf.js and Torcular contain the same shaped characters but
group them into different words or lines, the difference is reported as
`pdf.js RTL` rather than text loss.  Pure vertical pages are compared after
taking the origin from the first glyph's text matrix, matching pdf.js `ttb`
transforms; pages that mix vertical and horizontal text are skipped until
cross-mode line grouping is implemented.  pdf.js omits fullwidth CJK
punctuation such as `。` and `：`
while pdfium, Torcular and the file's `ToUnicode` maps keep it.  It also keeps
a zero-scale space that pdfium drops, and it clips text at the crop box while
pdfium and Torcular retain the full run.  pdf.js can also expose a widget or
signature appearance as a separate item even when the same characters are
already in the page content; these are counted as `pdf.js overlaps`.
`text-run-diff.py` counts these cases separately (`pdf.js omits`,
`pdf.js spaces`, `pdf.js clips`, `pdf.js overlaps`) and requires the character
content to match after those named normalizations.  Failing fixtures with
`/Subtype /Redact` are counted as T2 skips: pdf.js executes redaction actions
against its text layer, while Torcular currently reads page content and does
not apply annotation redaction.

For `bug_1769`, `bug_921` and `redact_shared_marked_form`, pdf.js agrees with
Torcular, so they count as passes under the text-semantics tie-breaker.  They stay in
the reference list only because the raw pdfium dump still disagrees.
`bug_601362` is deterministic in Torcular through the bundled Liberation
package or a configured real Calibri/Carlito font, but pdfium's generic built-in
face has different advances.  The text runs agree, so this remains a geometry
note rather than a text-semantics defect.  `TORCULAR_SYSTEM_FONTS=0` makes the
gate use the bundled package; a host with Calibri/Carlito installed will use
that real family instead.

The following are deliberately skipped rather than passed:

- Pages with no non-space text in either engine.
- Pages where pdfium's text page is empty (Brotli content streams, XFA-only
  pages).  There is no oracle signal to compare.
- Documents that fail to parse page 1 in both engines (malformed xref or
  missing catalog); they are parser-recovery test inputs, not layout samples.

## T3 raster reference differences

T3 is advisory for reference-side limitations and font rasterisation.  The
remaining differences after the 2026-11-06 C2 run are recorded here with an
owner, reason, evidence and expiry so they cannot become silent permanent
exceptions.

| Fixture(s) | Difference | Evidence | Owner | Expiry |
|---|---|---|---|---|
| `brotli_decodeparms.pdf` | pdfium leaves the Brotli-compressed image blank. | Torcular and mutool both decode the image and agree with the file's Brotli stream; this is a pdfium decoder limitation. | rendering | 2027-03-31 |
| `2_shading_type4_h.pdf` | pdfium renders this free-form Gouraud fixture blank. | Torcular and mutool both render the Type 4 mesh; the pdfium golden is white. | shading | 2027-03-31 |
| `gradient_many_stops.pdf` | pdfium precomputes 256 shading steps, aliasing a 199-stop stitching function; Torcular samples the function at 2048 points. | T3 C2 reports MAE 0.6011 and 89.84% of pixels over 8 levels; the pdfium golden shows flat banded regions while the 2048-point sampling keeps the intended gradient. | shading | 2027-03-31 |
| `3_interpolate_image.pdf` | pdfium and MuPDF ignore `/CalRGB` for image samples and paint them as DeviceRGB; Torcular applies the parametric transform. | The page's DeviceRGB image quadrant matches live pdfium to 0.0001, so resampling is aligned.  For the CalRGB quadrant: Torcular `(210.4, 28.0, 50.2)`, pdfium `(115.1, 25.0, 15.0)`, MuPDF `(116.7, 25.0, 14.0)`, but pdf.js `(209.4, 27.4, 48.3)`, Poppler `(209.3, 26.4, 48.0)` and Ghostscript `(208.9, 27.3, 51.7)` agree with Torcular.  pdfium's `CPDF_CalRGB::TranslateImageLine` only reverses the bytes while `GetRGB` converts fill colours; ISO 32000-1 8.6.5.3 has no image exception.  Turning the hook off takes us-live from 0.00809 to 0.00002. | rendering | 2027-06-30 |
| `signature.pdf`, `signature_4.pdf`, `FRC_8.4.2_Annotation_Flags_F_Invisible.pdf` | pdfium and pdf.js paint annotations whose `/F` marks them Invisible (1) or NoView (32); Torcular's default screen mode follows ISO 32000-1 12.5.3 and hides them. | `signature.pdf` `/F 36` signature fields: pdfium/pdf.js show the cyan `/MK /BC` border, Torcular paints nothing by default (block 0.026, page 0.00071; `render --annotations print` gives 0.00043). `FRC_8.4.2_Annotation_Flags_F_Invisible.pdf` `/F 1`: pdfium 95 px / pdf.js 47 px / Torcular 0 (page 0.00036; `--annotations all` paints it). | rendering | 2027-06-30 |
| `check_box_no_color.pdf` | pdfium's form theme draws a beveled 1 pt gray frame when `/MK` has no `/BC` and there is no `/BS`; Torcular now draws the same frame as a solid 0.749 gray, so only the bevel/AA differs. | 72 dpi region: both draw ~600 non-white px; pdfium 242 top / 174 bottom, Torcular 207/223; page us-live 0.00028 -> 0.00025. | rendering | 2027-06-30 |
| `xfermodes.pdf`, `xfermodes2.pdf` | Transparency-group blend semantics over soft-masked pattern and image sources. | T3 C2 reports MAE 0.0386 / 16.82% (`xfermodes`) and 0.0972 / 38.12% (`xfermodes2`) after the image-SMask premultiply fix; the corpus `*_expected*.png` goldens show the same mismatch, so this is not a native-dumper artefact.  `xfermodes3.pdf` passes. | rendering | 2027-03-31 |
| `bug_481_coons_patch.pdf`, `bug_481_free_form_gouraud.pdf`, `bug_481_lattice_form_gouraud.pdf`, `bug_481_tensor_product.pdf` | Malformed mesh shading dictionaries with no valid page content. | pdfium renders white; Torcular paints the malformed pattern as black.  These are fuzzer regression inputs, not valid pages. | parsing | 2027-03-31 |
| `ch_1.pdf` | Non-embedded STKaiti/SimSun CJK fonts. | The CJK alias fallback resolves the families to installed faces when system fonts are enabled (verified: real CJK glyphs against Noto Serif CJK).  Policy (2026-11-07): the default bundle ships **no** CJK faces, so the deterministic T3 gate (bundled-only) still reports this fixture; wasm accepts the minor substitution delta, and native/local builds may embed CJK faces or use the installed system fonts. | fonts | 2027-03-31 |
| TrueType hinting | skrifa's embedded TT interpreter diverges from pdfium's FreeType build: enabling it (`TORCULAR_HINTING=1`) flips two embedded-TT fixtures to fail (font_1_embedded_font_en_feature mae 0.063, font_2_embedded_font_en_size14 mae 0.075) and shifts 3bigpreview slightly.  Unhinted outlines stay the default; the interpreter is wired and opt-in for comparison runs. | rendering | 2027-03-31 |
| `example_007.pdf`, `example_010.pdf`, `example_017.pdf`, `example_020.pdf`, `example_061.pdf`, `example_063.pdf`, `3bigpreview.pdf` | Antialiasing-only text differences. | The bundled Foxit CFF outlines match pdfium's shapes and advances, images resample through pdfium's stretch-engine policy (area-average minification, nearest magnification, outer-rect placement), and MAE stays below 0.05; more than 15% of pixels still differ by more than 8 levels because pdfium rasterises hinted FreeType outlines while Torcular uses unhinted tiny-skia. | rendering | 2027-03-31 |
| synthetic: a form with `/Resources <<>>` (or one that omits `/XObject`) doing `/Im1 Do` on a page image | pdfium falls back to the page's sub-dictionary for a category the form's dictionary lacks (`CPDF_Form::ChooseResourcesOfType`, cpdf_form.cpp:45-59, through `CPDF_StreamContentParser::FindResourceHolder`, :1357-1361) and paints the page image; Torcular paints nothing.  ISO 32000-1 7.8.3 requires a form's `/Resources` to list every resource it uses and grants page inheritance only to the obsolete form-without-`/Resources` case, and pdf.js also paints nothing.  The old per-name merge painted it, so this is a deliberate change, not a regression. | probe 2026-11-21 at 72 dpi: ours white, pdf.js white, pdfium red at (50,50); `a_form_resource_dictionary_is_authoritative` pins ours | rendering | 2027-03-31 |
| magnified images with `/Interpolate` | pdfium bilinear-resamples magnified images flagged `/Interpolate` (or above its huge-image threshold); Torcular always nearest-samples magnification. | The corpus contains no failing fixture for this yet; recorded so the gap is not silently widened later. | rendering | 2027-03-31 |

## Specification extraction gaps (2026-11-08)

The pdfium/pdf.js re-extraction behind `spec/fonts.allium`,
`content.allium`, `raster.allium`, `forms.allium`, `document.allium` and
`parser-security.allium` added 100 rules: 32 implemented, 48 partial, 20
missing and 0 violated.  The full inventory, evidence and gap ids are in
`docs/notes/spec-extraction.md`; this table is the accounting for the entries
that change visible output, corrupt a file or hang on hostile input.

| Gap | Rule | Owner | Expiry |
|---|---|---|---|
| F2 | `PredefinedCmapNameResolvesThroughItsTable` | fonts | 2027-06-30 |
| F8 | `VerticalOriginDefaultsToHalfWidthAndDw2` | fonts | 2027-06-30 |
| D4 | `PageTreeRecoveryKeepsEveryLeaf` | document | 2027-06-30 |
| D6 | `OptionalContentVisibilityFollowsObjectIdentity` | document | 2027-06-30 |
| P2 | `XrefEntriesObeyRevisionAndGeneration` | parser | 2027-06-30 |
| P3 | `SignatureContentsStayCiphertext` | parser | 2027-06-30 |
| P4 | `IncrementalOffsetsShareTheHeaderBase` | writer | 2027-06-30 |
| D16 | `SyntheticSpacesFollowReferenceThresholds` | layout | 2027-06-30 |

## Optional-track scope boundaries (R6/R7, 2026-11-08)

JavaScript and XFA are opt-in tracks.  Their first slices are deliberately
smaller than pdf.js/Acrobat, so the boundaries are registered here rather
than being mistaken for silent engine behaviour.

| Area | Difference | Evidence | Owner | Expiry |
|---|---|---|---|---|
| PDF JavaScript | Only AcroForm field `/AA` actions run (`calculate`, `format`, `validate`, `keystroke`).  Document/page/open actions, `app.*`, `doc.*`, rich-text events and the full Acrobat object model are not implemented. | `torcular-js` builds a self-contained program from the `/AA /JS` source and a field-value snapshot; `merged_field_actions.pdf` yields the expected `calculate`/`format`/`keystroke` scripts, and the acceptance check runs them.  pdf.js implements a far larger scripting API. | scripting | 2027-06-30 |
| PDF JavaScript | `validate` returns only the `event.rc` decision; a value adjusted through `event.value` during validation is not written back.  `keystroke` likewise reports acceptance only. | pdf.js `#runActions` observes both `event.value` and `event.rc`; Torcular's provider contract returns one completion value per action, and value-producing actions are limited to calculate/format. | scripting | 2027-06-30 |
| PDF JavaScript | With `js-qjs`, scripts run on QuickJS (ES2020), not Acrobat's V8.  Engine-version-specific syntax or host behaviour can differ. | The provider boundary makes the engine a build choice; a host-delegated provider can use any engine.  The `js-qjs` tests cover ES2020 primitives, sloppy globals and the sandbox. | scripting | 2027-06-30 |
| PDF JavaScript | The default build links no engine and executes no scripts.  Field values stay at their stored `/V`. | `NoJsProvider` returns `Unavailable` by design (R6: off by default); the wasm demo supplies no host callback. | scripting | 2027-06-30 |
| XFA | Static packets are readable (`template`, `datasets`, `config`, …), including XDP splitting and `datasets`/XFDF values.  There is no XFA layout, rendering, dynamic-script or editing support; pages render from AcroForm widget appearances only. | `torcular xfa` reads both `/XFA` array and single-XDP fixtures; `rectangles_multi_page_xfa.pdf` yields `HelloWorldField = "Hello World!"`.  `simple_xfa.pdf` is dynamic (`dynamicRender=required`) and is reported as such rather than laid out. | forms | 2027-06-30 |

Web text selection is a DOM layer over the raster.  It copies the PDF text
layer, including invisible OCR text (`Tr 3`); an image-only scan has no text to
select and OCR remains an external pipeline, not part of rendering.

The `js-qjs` build on `wasm32-unknown-unknown` also requires the embedder to
provide `env.__rquickjs_host_now_us` (rquickjs' only host import); this is a
build integration requirement, not a PDF semantics difference.

The bundled Foxit standard-14 CFF faces come from PDFium's
`core/fxge/fontdata/chromefontdata` and retain the PDFium BSD-3-Clause notice in
`crates/torcular-content/data/fonts/LICENSE_FOXIT`.  The 9⁴ CMYK table in
`crates/torcular-render/src/cmyk.rs` is the same standard sample grid used by
PDFium (`core/fxge/dib/cfx_cmyk_to_srgb.cpp`, BSD-3-Clause).  `hayro-jbig2` and
`hayro-jpeg2000` are pure-Rust, `unsafe`-free decoders under Apache-2.0/MIT.

## PostScript / Type 4 reference quirks

Ghostscript 10.06 keeps string contents changed by `put` after a later
`restore`, while it restores array elements and dictionary entries (the
PostScript VM snapshot rule).  Torcular restores string contents with arrays
and dictionaries as the `save_restore_rolls_back_array_and_string_mutations`
VM test expects.  `gs_diff.rs::string_save_restore_follows_the_spec_and_ghostscript_keeps_changes`
pins both results (Torcular 97, Ghostscript 90) instead of comparing them as
equal; this is the only Ghostscript differential exception.

## Documented boundaries and decisions (2026-12-31)

- **GPU SSIM (`a11y_160f`)**: CPU is the canonical rasteriser; the wgpu path is
  opt-in. 16 of 17 corpus pages reach SSIM >= 0.995; `a11y_160f` is 0.9914
  (tiny LCD-subpixel text AA).  The manual SSIM harness keeps a 0.70 regression
  floor rather than a 0.995 exit gate until the GPU backend becomes a supported
  canonical output.
- **Progressive/multi-scan DCT**: the vendored decoder converts each component
  to u8 samples and releases the i16 coefficient plane once its spectral scans
  are complete; before completion a full component plane is required by the
  progressive coefficients.  This is the staged-memory limit.
- **JPEG below 1/8**: scaled IDCT covers 1/1..1/8; smaller targets decode at
  1/8 and use the cap post-pass box downsample (not lossless).
- **Linearization grouping**: `edit optimize --linearize` emits an Annex F
  fast-web-view layout with one first-page section containing all objects;
  multi-group optimizer ordering is optional and not implemented.
- **Fractional tiling**: follows ISO 32000-1 `/XStep` tile origins (`tile_origin`
  test), accepting the documented difference from pdfium's rounded step.
- **DisplayList 1-bit stencils / GPU coverage**: the CPU DisplayList slice 5
  implements `/Decode`-aware stencil masks; the wgpu stencil sheet residual
  (0.8339 area-stretch variant) is an opt-in GPU measurement boundary.
- **Shading raster cap**: sampled/mesh shading textures stay capped at 513x513
  (`SHADING_SOURCE_PIXEL_LIMIT` = 1<<20 for future sizes).
- **PS JIT bounds**: dynamic runtime image dictionaries with unbounded fields or
  opaque `Unknown` dictionaries fall back to the host image decoder; runtime
  `define_font` stays VM-only; stack-shape analysis is capped at 32 shapes x
  2048 depth.
- **Form/Type3 frame caches**: per-invocation caches are bounded at 64 form
  keys and 256 Type3 keys and are not shared across pages/documents;
  CTM-anchored pattern/shading/soft-mask variants are correctness-keyed per
  invocation, not cached as separate variants.
- **PubSec diagnostics**: non-NIST curves (e.g. secp256k1), other
  OtherRecipientInfo KARI types and PBKDF2 salt choices other than `specified`
  OCTET STRING are rejected with explicit messages (`pubsec_crypto_tests.rs`).
- **Tagged writeback**: multi-MCID lines and partially translated MCIDs fall
  back to untagged overlay text (counted as `untagged_fallback_lines`); dual
  clone pages from `translate --dual` remain untagged.  A general
  structure-tree writer and per-MCID line splitting are out of scope.
- **pdfplumber compatibility**: Torcular follows ISO 32000-1/pdfium rules and
  its own `--order` modes; pdfblood's pdfplumber quirk switches (`--compat
  pdfplumber`) are not ported.
- **Wasm signing identity**: `signWithPkcs12` parses a PKCS#12 identity/chain
  (RSA, P-256, P-384) and `signWithIdentityProvider` asks a host JS callback for
  `{pkcs12, password?}` or `{keyPem, certPem, chainPem?}`;
  `SignOptions.chain_pem` embeds chain certificates in the CMS SignedData.
  The CLI exposes the same identity path as `signatures --pkcs12 FILE.pfx
  [--pkcs12-password P]`.  The wasm core still performs no file/certificate-store
  I/O.
- **GUI shell**: the GPUI desktop shell is an opt-in developer tool.  Its
  continuous view keeps ink/highlight/caret/selection overlays, stamps and widget
  values on every visible page and supports cross-page selection with
  page-specific text caches; the focused page still owns widget/link/find
  editing.
- **PERF-8 DCT scaling**: optional; the cap path already uses 1/8 scaled IDCT;
  deeper scaling remains 1/8 + box downsample and is not byte-identical.
- **Boa JS provider**: no Boa dependency is added (pure-Rust provider is
  optional); qjs/browser/host providers cover execution.
- **External publication targets**: npm publish/native packaging requires
  registry credentials (`npm whoami` -> ENEEDAUTH); the >=100h fuzz campaign and
  veraPDF full PDF/A oracle need external runtime/host resources beyond this
  repository.
