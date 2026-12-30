# Agent guide

Short, durable rules for working in this repository.  The detailed reasoning
lives in `docs/`; this file says which reference to trust for what.

## Reference hierarchy

| Area | Normative reference | Where |
| --- | --- | --- |
| Page rasterisation, glyph bitmaps, colour | pdfium, **overridden by ISO 32000-1** | `refs/engines/pdfium` + `tools/oracle/pdfium-dump` + checked-in corpus goldens |
| Raster gaps in pdfium, page background/compositing | pdf.js, PyMuPDF | `tools/oracle/pdfjs-raster.mjs`, `tools/oracle/pymupdf-raster.py` |
| Text page, runs, spaces, reading order | pdfium `CPDF_TextPage`, pdf.js | `docs/notes/text-order.md` |
| FreeText `/RC` line breaking | pdfium UAX #14 class + pair tables | `core/fxcrt/fx_linebreak.cpp`, `core/fxcrt/fx_ucddata.inc`; `tools/gen-rich-break-tables.py` |
| pdf.js chunks / `hasEOL` / text semantics | pdf.js | `refs/engines/pdf.js/src/core/evaluator.js` |
| Substitute font choice for unembedded fonts | pdf.js | `src/core/font_substitutions.js`, `src/core/standard_fonts.js` |
| Encrypted files, writer, structure | ISO 32000-1 | `docs/` |
| XFA content on the page | checked-in XFA corpus goldens (Acrobat) | `refs/engines/pdfium/testing/corpus/xfa_specific`; `docs/notes/xfa-layout-spike.md` |
| XFA layout geometry rules | pdfium `xfa/` source (rule source, not oracle) | `xfa/fxfa/layout`, `xfa/fxfa/cxfa_fffield.cpp`, `cxfa_ffcheckbutton.cpp` |

XFA is the one area where pdfium cannot be the raster oracle.  The public
build sets `pdf_enable_xfa = false`, so `FPDF_LoadXFA` is a stub
(`fpdfsdk/fpdf_view.cpp:378-391`) and `pdfium-dump` sees only the "Please wait"
fallback page.  The checked-in goldens are Acrobat/XFA output, but some also
depend on the pdfium XFA test harness (`fx/*/test_summary.txt`, current-date
checks, a script-printed `locale="en_US"` string, hover state), so they are not
all reproducible from the file alone.  Port layout rules from pdfium's `xfa/`
source with file/line pointers, validate against the goldens, and exclude
harness-dependent pages from a strict gate.  See
`docs/notes/xfa-layout-spike.md`.

A stream written directly inside a page dictionary
(`/Contents << /Length 47 >> stream ... endstream`) is out of spec:
ISO 32000-1 7.3.8 requires streams to be indirect objects, and pdfium
deliberately dropped support for this shape (commit `41109a4bb`,
pdfium:165/2119); its pixel fixture `direct_content_stream.pdf` expects a blank
page.  Keep rejecting it: it is a negative test, not a parser gap.

A page is replaced only when `form_model()` is XFA and its content stream is the
960-byte "Please wait" placeholder; everything else keeps its stream.  The
painter is `torcular_content::xfa_page` (geometry stays in `torcular-xfa::layout`); XFA text runs go
through `Interpreter::draw_xfa_text`, which reuses the content font/glyph path so
`text`, `search`, `layout items` and `translate` see the fields.  Do not execute scripts or
FormCalc during a render.  M2 numbers and gaps are in section 12 of the note;
no XFA page may end up worse than the placeholder baseline.

Every XfaItem mark (border, special UI mark, QR/PDF417 module) is built in
`torcular_content::xfa_marks`; `torcular_write::xfa_pages` appends the same
strings, so a written page and the painted page share one geometry
implementation.  Do not re-implement a mark in the writer: add it to
`xfa_marks` and both callers pick it up.

XFA images may also be runtime form values: layout prefers a form packet
`<value><image>` whose field path matches the template field (by name/suffix)
over the template placeholder.  This follows pdfium's
`CXFA_ImageLayoutData::LoadImageData` reading the form node's `GetFormValueIfExists()`
(`xfa/fxfa/parser/cxfa_node.cpp:891-906`), not the template default used by
`ResetData`.  The form packet is added to `PACKET_NAMES` so a single XDP
stream is split correctly, is parsed lazily on the first image leaf, and a
missing/mismatched/non-base64/undecodable form image warns and falls back to
the template.  Geometry/alpha/provider paths are untouched; no script runs.
For either source, layout reads `<value><image>` and emits
`XfaItemKind::Image` for every `aspect` mode
(`fit`, `height`, `width`, `none`, `actual`), carrying `hAlign`/`vAlign`
from the image or its containing draw/field `<para>`.  The rectangle is
resolved once by `torcular_xfa::image::image_placement`; both the painter and
the writer call it, so their scale/anchor/clip math cannot drift.  Inline
content is base64-decoded with pdfium's exact byte filter/limb loop
(`XFA_RemoveBase64Whitespace` + `XFA_Base64Decode`, `xfa/fxfa/parser/cxfa_node.cpp:396-446`)
into `XfaImageSource::Inline`; `href`/`usehref` is kept as
`XfaImageSource::Href` and only an optional `ImageProvider` may resolve it.
The default provider is inline-only and performs no I/O — network fetching is
never enabled by this crate (reserved feature name: `image-http-reqwest`).
`torcular_write` copies JPEG bytes verbatim into a DCTDecode image XObject
named `XFI{n}` and emits the shared placement rect clipped to the frame.
`aspect="actual"` uses the JPEG JFIF density when declared (96 dpi
otherwise); `none` is 1 px = 1 pt.  PNG is opt-in through the
`image-png` Cargo feature (no PNG code or dependency by default); 8-bit
RGB/Gray embed directly and RGBA/GrayAlpha split into a DeviceGray `/SMask`
(both streams Flate; a fully opaque alpha drops the mask); indexed, sub-8-bit
and 16-bit PNGs normalise like the painter.  BMP/GIF/TIFF are the independent
`image-bmp`/`image-gif`/`image-tiff` features (CLI: `image-formats`) and share
`torcular_content::xfa_image_decode`: 8-bit RGB/Gray base plus optional Gray
/SMask, 16-bit TIFF keeps the high byte, gray 1/2/4-bit expands to 8 bits,
CMYK/CMYKA and YCbCr follow libtiff's `TIFFReadRGBAImageOriented` arithmetic
(floor CMYK, the CMYKA alpha sample is ignored, fixed-point YCbCr tables;
subsampled YCbCr strips/tiles (LZW/PackBits/Deflate too) are MCU-expanded),
CIELab 8/16 uses the libtiff `TIFFCIELabToRGBInit` tables and WhitePoint,
ICCLab reuses them with the ICC PCS 128/32768 offset (pdfium skips it),
ITULAB 8/12 maps unsigned samples through Decode 433 (RFC 2301 defaults),
JPEG-in-TIFF decodes through zune-jpeg, palette TIFF expands through
`/ColorMap` for 1/2/4/8/16-bit indices (needs the local `vendor/tiff`
RGBPalette patch; 16-bit is spec-valid though libtiff stops at 8), and GIF /
multi-page TIFF use the first frame.  Vendored image-rs crates are recorded
in `vendor/README.md` and `vendor/*/CHANGELOG.torcular.md`; `moxcms` stays
off.  The oracle is pdfium's `xfa_image_edit.pdf` +
`xfa_image_edit_agg.png`: 120x120 JPEG → 80x80 at (18,18), PDF bottom y=694.
The painter draws the same inline JPEG (SOF size, 8 bpc, RGB/Gray, DCT) into
the display list with that same placement rectangle, so rendering the original
dynamic-XFA PDF and the written PDF agree; its crop MAE against the AGG
golden is ~0.0009.  CMYK JPEG and unresolved href warn and skip only the
image (with `image-png` both painter and writer embed PNG; the painter passes
the alpha plane as a Gray `ImageData` smask).  No script is executed.

XFA text width is a font map, not a rule: the goldens were rendered with
Acrobat's Myriad Pro / Minion Pro.  `xfa_typeface_alias` maps those two
typefaces to Liberation Serif, the installed face with the same Times advances
as Myriad Pro (pdfium's POSIX XFA map in `fgas_fontutils.cpp` also ends on
FreeSerif, a Times-metric serif); the Date_FormCale caption "Date Field" at
10 pt is 41 px wide in the golden, 41 px here, and 45 px under the old Chrome
Sans.  Other typefaces keep the ordinary substitute path; a draw that still
measures past its box is a metric gap, not a wrapping bug.  Font is inherited:
layout resolves each subform/field/draw <font> over its ancestor, overriding
only the attributes present, and caption fonts merge over the field font.

`wrap_fixed` (layout option, default true since the face map; CLI opt-out
`--xfa-no-wrap-fixed`) wraps fixed-h static text inside the declared h and
drops wrapped lines whose block falls past the bottom.  The first line is
always kept: a 16 pt label in a 12 pt box paints (Test_RadioButton's "Your
gender:"), and only later lines are dropped.  The box and the next sibling keep
their declared geometry, and single-line `textEdit` is unchanged.  On the
corpus every fixed-h line now fits its box, so the default is a rendering
no-op there and changes `write --xfa-pages` bytes only through the embedded
face.

Horizontal overflow of a fixed-h static leaf is clipped to the run's box:
`XfaTextRun.clip` is set only when the painted line (including margins, indent
and alignment) exceeds the line box by more than the 0.2 em break tolerance,
so auto-height leaves, fitted runs and the whole corpus stay byte-identical.
The clip is per wrapped line, and tab segments share their line's clip.  The
`q <rect> re W n ... Q` ring is built once in `torcular_content::xfa_marks`
(`text_clip_ops`) and used by both the painter (`Interpreter::run`) and
`write --xfa-pages`; a clipped run therefore renders identically in both.

XFA page count and the pageArea list are template state, not PDF pages: a
dynamic XFA document has one placeholder PDF page but may resolve to several
logical pages (`layout::page_count` = 1 + `breakBefore targetType="pageArea"`).
Select page areas with pdfium's `FindPageAreaFromPageSet_SimplexDuplex`
rules, not a pagePosition rank: on middle pages an earlier `any` beats a
later `rest`.  A pageArea's own draw/field children are layout/text content.  `render` skips
them on page 1 (the Acrobat goldens use a real Myriad Pro face at 72/128pt and
painting the substitute raises the 35-page MAE even though the text is
correct: `PagePosition_any_rest` no furniture 0.00406, with furniture
0.00540); a virtual page N>1 paints them because that is all a later page has.
`render <xfa.pdf> N` borrows the single placeholder PDF page with `index = N`
and never touches the page tree.

Repeated subforms paginate instance by instance in the single-column body
flow.  An instance that does not fit the space left splits at its direct flow
children (fields/draws without an explicit `y`): the children that fit stay on
the page and the tail continues at the top of the next one with the instance x,
width and data binding.  A table/repeat/subform child is atomic and is never
split recursively; an instance whose children carry an explicit `y` is
absolutely positioned and stays whole (placed alone with a warning when it is
taller than the page).  A repeated subform with an explicit `y` still paginates
instance by instance, and each continuation page keeps that `y` offset from the
content area top.  Tables split at row boundaries and repeated instances
split at direct-child boundaries in multi-column body flow too: a split keeps
the instance offset relative to its starting column, so the continuation
starts at the next column's left edge and only moves to the next page when
every column is full.

The table says which implementation to follow, not which one is right: **when
pdfium and ISO 32000-1 disagree, the standard wins.**  pdfium has known gaps
in its raster path (it drops a Type3 glyph whose fill colour is a shading
pattern, it ignores `/CalRGB` for image samples even though `GetRGB` converts
fill colours, and it drops the constant alpha of a tiling-pattern fill).  Implement the
spec, add a test, and record the page as a reference gap; do not copy the gap
to make a corpus row turn green.  pdf.js is the usual second opinion that
shows which of the two is wrong; PyMuPDF (`tools/oracle/pymupdf-raster.py`)
is the third for the cases pdfium does not draw at all (pattern strokes,
background compositing) - treat it as one voice with mutool, since both are
MuPDF, and remember it has its own mistakes (it anchors an inherited pattern
to the fill-time CTM).

pdfcraft is a behavioural reference only.  It was produced by another agent and
its constants may be overfitted; never cite it as a rule source
(`crates/torcular-layout/src/flow.rs` marks its values as compatibility
values).

## Method

- Fix gaps by porting the reference *rule* (file + line + threshold meaning)
  and adding a regression test.  Do not tune coefficients until a corpus gate
  turns green; the historical 0.72 line-height factor is the counter-example.
- When the corpus lacks a case, construct a PDF (see
  `tools/pdfium-writing-cases.py`) and compare against a live oracle.
- Attribute raster differences with `tools/raster-live-diff.py` and its block
  grid, not page MAE alone: page averages hid the `1m_diff_lsjdf` text
  substitution, the CalRGB quadrant of `3_interpolate_image`, and the Off-state
  widget on `check_box_no_color` (page 0.0030 while one 32 px block was 0.746).
  `--types` labels each block from `torcular render --type-map` by the content
  under its differing pixels (`text`, `image`, `vector`, `tiling`, `shading`),
  which is also the vocabulary to use when deciding what a translation layer
  may touch.  `torcular layout regions` is the vector counterpart for layout:
  item-layer text lines plus merged graphic regions and their overlaps
  (`docs/notes/layout-regions.md`).
- Translation write-back deletes at **show-operator** granularity, never per
  text object: `strip_text_spans_in_place` removes a `Tj TJ ' "` span only when
  its page-space box is at least 50% covered by a source line rectangle, so an
  object holding translated and untranslated rows keeps the latter.  Region
  geometry comes from one `torcular_content::page_regions` call shared with
  `torcular layout regions`; a show op whose box cannot be resolved (unknown
  font, vertical mode, clip render mode) stays and is counted in the report.
  Details and the fixture numbers: `docs/notes/translate-gaps.md` T-REGION-1.
- Annotation text is not part of the layout: `translate` walks `/Annots`
  after the page pass, so a v2 segment already consumed by a page line is not
  reused for an annotation.  `/FreeText` rebuilds `/AP /N` from its own
  `/DA`, `/C`, `/Q`, `/BS` and `/Rect` with standard Helvetica (a CJK AP
  font is still open); `/Text` and markup update `/Contents` only; widgets
  are reported as skipped until P3-ANN-2.  Details:
  `docs/notes/p3-gaps.md` P3-ANN-1.
- Path coordinates are user space: paint a path with the CTM in force at the
  painting operator, not the one at construction (`bug_cm_rotate.pdf`; pdfium,
  MuPDF, Ghostscript and pdf.js all rotate a path after a later `cm`).
- Remaining render work is tracked in `docs/notes/render-gaps.md`; dispatch
  from that register, not from chat.  An item closes only with its recorded
  A/B and the raster gate green.  Translation/write-back work uses
  `docs/notes/translate-gaps.md` with the same closure rule.
- **Tagged write-back follows ISO 32000-1 §9.6/§14.8, not pdfium quotas.**
  An MCID identifies one marked-content sequence and must be unique within
  the page's concatenated streams.  A mono surgical overlay may re-use a
  source MCID only when every source line carrying it is translated: the
  emptied BDC/EMC pair is spliced out first (`scan_marked_content_spans`),
  and the overlay re-emits one `/P <</MCID m>> BDC … EMC`.  Never emit a
  second sequence for a live MCID, and never leave a structure tree with
  `/Pg` pages that were deleted by dual→mono.  Design and fixtures:
  `docs/notes/tagged-writeback-design.md`.
- Keep the reference trees under `refs/` read-only; move pins only through
  `tools/refresh-refs.sh` / `refs.lock`.
- Damaged-stream recovery is bounded: a stream with a missing or wrong
  `/Length` is recovered only from the single EOL-framed `endstream` +
  `endobj` fence (ISO 32000-1 7.3.8.2 makes `/Length` required, so this is
  recovery, not an arbitrary scan).  Zero or multiple candidate fences keep
  the old empty-stream fallback instead of guessing.  Test:
  `stream_without_length_recovers_from_endstream_fence` in the lopdf fork.

## Oracle caveats (measured, do not re-litigate)

- **Embedded fonts**: the pdf.js render oracle cannot map many embedded
  subsets.  `page.getOperatorList()` reports 23-53% of glyphs with
  `isInFont: false` on `ch_9_android`, `en_14_foxit_products`, `en_fqa2`,
  `quick_start_guide` and the other `fx/text` Foxit pages, and it paints
  .notdef rectangles for them.  pdfium is the raster reference there:
  Torcular matches pdfium to MAE 0.0000-0.0029 on all 27 `fx/text` fixtures
  while pdf.js differs by 0.011-0.055 on 19 of them.  pdf.js stays the
  reference for text extraction and ordering.
- **Generated Line/PolyLine/Polygon APs**: the reference build builds the
  appearance and then paints nothing (`tools/pdfium-annot-shapes.py`: a Square
  in the same file draws, these three stay blank, /Rect padded or not; a
  stored /AP still draws).  Behavioural parity therefore means no generated
  appearance for them; the source's GenerateLineAP and friends are
  deliberately not ported.
- **The native pdfium oracle is upstream, not the fork.** `tools/oracle/pdfium-dump`
  is built from bblanchon's b8125 binaries, which have no
  `CPDF_RichTextParser`: a FreeText annotation is painted from /Contents and
  /RC is ignored.  A fitz fixture also carries a stored /AP (generated from
  /Contents), so a pixel oracle that does not delete /AP grades that
  appearance and never touches /RC.  The RTL oracles delete /AP and use the
  fork-built tools/oracle/pdfium-dump-fork when it exists (build it with
  tools/oracle/link-native-dump.sh); /DA faces must be in AcroForm /DR,
  because that is where the reference font map resolves them.  Only the
  prebuilt upstream oracle is skipped.

- **Font substitution order** (CFX_FontMapper::FindSubstFace): a standard-14
  name — including the Arial, CourierNew and TimesNewRoman spellings — draws
  with pdfium's built-in face; any other name asks the installed faces for
  that *exact* family and otherwise takes a generic built-in face, Chrome
  Serif when the descriptor's /Flags carry the Serif bit and Chrome Sans
  otherwise.  The pitch family comes from /Flags alone, never from the name,
  so "AGaramond" with /Flags 33 is sans.  Both generics are Type 1 multiple
  masters: their glyphs are addressed by name (FT_Get_Name_Index), and the
  design vector is set per glyph — weight from the requested weight, width
  solved so the advance matches the declared one
  (cfx_face.cpp:2095-2130 AdjustVariationParams).
- **Resources are a scope stack, never a merged dictionary.** A content
  stream resolves names against one dictionary only: the page's (inherited
  whole from the Pages tree), or a form's own /Resources, or - when a form
  has none - the resources of the stream that invoked it
  (ISO 32000-1 7.8.3; pdfium chooses one dict per form,
  CPDF_Form::ChooseResourcesDict, cpdf_form.cpp:32-40, and RebindFormStream,
  :335-338, replaces rather than merges).  Never merge the caller's names
  in: an outer /X0 image must not shadow an inner form's /X0 form
  (a_form_with_its_own_resources_shadows_the_callers_image), and a form
  whose dictionary lacks a name must not fall back to the caller's.  Do not
  add a per-category fallback to the page either.  pdfium has one
  (CPDF_Form::ChooseResourcesOfType, cpdf_form.cpp:45-59, through
  FindResourceHolder, cpdf_streamcontentparser.cpp:1357-1361): a form whose
  /Resources omits /XObject still sees the page's XObjects.  ISO 32000-1
  7.8.3 says the dictionary shall list every resource the stream uses, and
  pdf.js honours that (nothing painted), so we do too
  (a_form_resource_dictionary_is_authoritative; recorded in
  docs/known-differences.md).  Tiling pattern cells, soft-mask forms and
  annotation appearances are scopes too; a soft-mask form without
  /Resources takes the page's, not the caller's (ISO 32000-1 7.8.3; pdfium
  LoadSMask builds the CPDF_Form with the page resources,
  cpdf_renderstatus.cpp:1509-1511; a_soft_mask_form_falls_back_to_the_page_resources).
  A Type3 CharProc runs in the font's own /Resources when the font has
  them, and in the caller's when it does not.  pdf.js is the reference here:
  `loadType3Data` passes `dict.get("Resources") || resources`
  (pdf.worker.mjs) and ISO 32000-1 7.8.3 makes the font's dictionary the
  complete list for its charprocs.  pdfium paints no CharProc image out of
  the font dictionary at all (GlyphsUseContentResources only chooses the
  form's page resources, cpdf_type3font.cpp:157-160), so a probe that puts
  /Im1 only in the font's /Resources is blue in pdf.js and blank in pdfium;
  we follow pdf.js (a_type3_charproc_reads_its_font_resources).  Such a
  CharProc image is often a black bitmap under a text-shaped /SMask.  A
  sheared masked image is composited in a device-space layer: draw it, knock
  the mask into the alpha with DestinationIn at the same resolution, then
  blit (pdf.js does destination-in on an offscreen canvas); the stretch-based
  exact path remains for axis-aligned destinations.  A rotated image's
  sub-pixel snap must measure the transformed PIXEL RECTANGLE: measuring the
  unit square makes every image whose source pixels are larger than device
  pixels look sub-pixel and inflates it by the reciprocal
  (a_rotated_image_keeps_its_device_size).
- **A TrueType subset without a cmap resolves through its post names.**
  Apple/Keynote exports strip the cmap and keep MacRomanEncoding, so a code
  has no glyph through the charmap; pdfium resolves the encoding's glyph
  name in the face (cpdf_truetypefont.cpp:60-113).  Match the encoded
  character's Unicode against the font's post names, then ask FreeType for
  the name - without it every glyph falls back to the layout box, which is
  what KernelRecipes, Data Quality and paiva did at 72 dpi (0.0138 / 0.0177
  / 0.0130 against pdfium, 0.0001 after the fix).
- **ExtGState is per key**: a `gs` sets only the parameters its dictionary
  carries; an absent /BM, /ca or /CA leaves the current value, and an absent
  /SMask keeps the current mask (ISO 32000-1 Table 58,
  CPDF_AllStates::ProcessExtGS).  xfermodes3 applies a mask-only state after
  /Multiply and expects the multiply to stay.
- **Page objects are the unit for masks and blends**: a path, a text run,
  an image, a shading, a tiling pattern and a whole form each are one page
  object.  pdfium walks that list and applies the graphics-state soft mask
  per object — buffer, multiply the alpha, composite
  (cpdf_renderstatus.cpp:773-804) — and pdf.js wraps a form's whole
  operator list in beginGroup/endGroup (evaluator.js:567-582).  A mark's
  masked result composites Normal (its blend applies inside the buffer); a
  form object composites with the blend in force at `Do`.  Do not mask a
  span of the graphics state instead: that blends the span's objects
  against each other inside the buffer (xfermodes2/3).
- **A group's content never inherits the blend**: whatever a form's /Group
  says about isolation, its content starts at Normal / alpha 1 / no soft
  mask (pdfium resets the state in cpdf_contentparser.cpp:129-133; pdf.js
  sets BM source-over, canvas.js:3646-3651), and the group as a whole
  composites with the blend mode in force at `Do`, which pdfium copies
  onto the form object (SetGraphicStates, cpdf_streamcontentparser.cpp:628)
  and reads back for CompositeDIBitmap (cpdf_renderstatus.cpp:680,804).
  Isolation only decides whether the group's backdrop is captured at all
  (cpdf_renderstatus.cpp:724-741).  The old "non-isolated groups blend
  their marks and composite Normal" rule happened to agree only because
  the corpus case was a /Screen form over white, where a lost blend is
  invisible; the Gartner cover page needs the real rule.
- **A non-isolated group's buffer still starts empty.**  pdfium wires the
  captured backdrop bitmap into the group device only for knockout
  (cfx_agg_devicedriver.cpp:1513) and pdf.js documents non-isolated
  non-knockout groups as unsupported (canvas.js:3440-3442); pdfium, pdf.js
  and MuPDF all paint an inner /Multiply mark against transparency, not
  against the page.  Seeding the buffer with a copy of the backdrop made
  the second and later marks blend with the running result instead.
- **ICC colour lives in-tree; pdfium delegates to lcms.**  pdfium's only
  ICC code is a thin wrapper around bundled lcms, always targeting sRGB with
  its intent hardcoded (core/fxcodec/icc/icc_transform.cpp:80,117).  lcms
  receives flags = 0, but that does *not* mean "no BPC": _cmsLinkProfiles
  forces BPC when the conversion's *target* (output) profile is v4 and the
  intent is perceptual or saturation, and clears it for absolute
  (cmscnvrt.c:1119-1135); ComputeConversion then reads BPC[i] for the output
  profile (cmscnvrt.c:610-618).  pdfium's target is always a v4 sRGB profile,
  so its observable default is BPC-on for intent 0/2 regardless of the
  source's version, and off for intent 1/3.  We model that with
  `render::Bpc`: `Default` applies the lcms rule, `On`/`Off` are explicit
  overrides.  `Bpc::enabled(target_version, intent)` takes the *target*
  version; the sRGB target is `SRGB_TARGET_VERSION`.  The old boolean
  `apply_with_options(..., bpc)` remains the explicit On/Off form; the policy
  entry points are `apply_with_policy`, `to_pcs_with_policy`,
  `from_pcs_with_policy` and `link_with_policy`.  `link_with_policy` (and
  the f32 `link_f32_with_policy`) resolve Default from the destination
  profile's version, so a v2 source linked into a v4 profile compensates.  ExtGState parsing accepts PDF 1.7's boolean
  `/UseBlackPointCompensation` and PDF 2.0's name `/UseBlackPtComp`
  (ON/OFF/Default); /Default resets the policy, while an absent key keeps
  the current value.  The graphics state carries `Option<bool>`
  (None = Default) through q/Q and into `DrawOp::Image`/`CmykGroup`; the
  image cache key distinguishes Default/On/Off.  Black points are detected
  per cmsDetectBlackPoint with target sRGB black = 0; absolute intent adapts
  the media white point.  We parse in-tree: matrix/TRC
  and LUT RGB (mft1/mft2/mAB, A2B0/1/2 + B2A0/1/2), gray kTRC, and CMYK LUTs
  (mft1/mft2/mAB/mBA, A2B/B2A, mpet DToB/BToD float pipelines, which lcms
  prefers).  Deliberate divergences, all recorded here: (a) `ri` and
  ExtGState `/RI` select the intent for fills, images, shadings and the
  group combine (pdfium hardcodes perceptual); (b) `rg`/`g`/`k` resolve through the scoped
  /DefaultRGB/`/DefaultGray`/`/DefaultCMYK` per 8.6.4.3 - pdfium applies the
  defaults only to `cs` and images (cpdf_streamcontentparser.cpp:1081,1139,
  1218); (c) an /ICCBased space whose profile cannot be used falls back to
  /Alternate (Table 67) even when the profile stream is merely unreadable;
  pdfium only tries /Alternate after a successfully opened profile reports
  `IsSupported() == false`; (d) a JPEG APP2 or JPX `colr/icc` profile is used
  when the image has no /ColorSpace - pdfium never reads APP2 and discards
  the JPX profile (cjpx_decoder.cpp:542-556); with a /ColorSpace present the
  PDF one always wins (ISO 32000-1 Table 89); (e) default spaces are looked
  up per category across the resource-scope stack, nested Device names
  (Indexed base, Separation/DeviceN alternate, ICC /Alternate) resolve
  through that scope, 16-bpc raw CMYK/Gray samples reach the ICC curve
  before any 8-bit rounding, an Indexed CMYK palette is linked into a group
  whose profile differs, named image /ColorSpace entries resolve to their
  resource objects, and CalRGB images carry their parametric shaper.
  Inline images whose /ColorSpace names a resource space resolve through the
  same scope stack: Content::decode_with_inline_colorspaces takes a resolver
  that supplies the component count to the vendored reader (image_data_stream
  sizes the data before the interpreter sees the stream) and records the
  space per BI, which the handler re-applies to the decoded ImageData.  A
  direct /CS array (CalRGB/Lab/Indexed/Separation/DeviceN) is parsed from the
  inline dictionary itself, so a multi-component /DeviceN is sized correctly;
  an array holding an indirect reference is not consulted, because an inline
  dictionary carries direct objects only (ISO 32000-1 8.9.7).
  /OutputIntents define DeviceCMYK/Gray when no scope default exists
  (Acrobat's behaviour; pdfium ignores them): the first /DestOutputProfile
  seeds the root resource scope and the paint-time default lookup.
  ps_cmyk.icc intent-1 black-point detection matches lcms: the perceptual
  round trip first applies the v4 BPC layer (cmscnvrt.c:1129-1134), which
  shifts the B2A0 input to XYZ≈0.00168, then replays the lut16Type curves
  and CLUT with the same 16-bit code lcms uses (cmsEvalToneCurve16,
  TetrahedralInterp16 at cmsintrp.c:721) through Lut::eval_u16_fixed.  The
  detected point is 0.003325031 0.003448487 0.002844657 XYZ against lcms
  0.003325030 0.003448486 0.002844656 (Δ<4e-9).  Byte-level link/BPC output
  still matches lcms within ±1.  See cmyk_icc.rs
  `xyz_pcs_black_point_matches_lcms_roundtrip`.
  The Lab PCS goes through the same 16-bit replay.  lcms normalises the Lab
  connection space as L/100 and (ab+128)/255, and for a lut16Type tag it
  brackets the pipeline with the LabV4ToV2/V2ToV4 matrices (cmsio1.c:375-379,
  631-636) while an output LUT on a Lab PCS is switched to TrilinearInterp16
  (cmsio1.c:518-534).  roundtrip_lab therefore encodes the Lab end with
  `encode_pcs` (the v2 coding for mft1/mft2, `lab_v4` selects the v4 coding
  for mAB/mBA) and replays the tables with Lut::eval_u16_fixed, which
  implements TrilinearInterp16 next to TetrahedralInterp16.  For the v2
  default_cmyk.icc this makes cmsDetectDestinationBlackPoint match lcms:
  intent 0/2 gives 0.02052407 0.02128611 0.01755891 XYZ (Lab 16.14820793 0 0)
  and intent 1 gives 0.02120764 0.02199506 0.01814373 (Δ<1e-7).  The source
  point (BlackPointAsDarkerColorant through A2B) still uses the float eval and
  is unchanged.  See `destination_black_point_matches_lcms_adobe_fit`.
  Colours that depend on the state are converted at paint time: fills,
  images and a CMYK group combine use the intent/BPC in force at the mark;
  a shading of a policy-sensitive ICC space (ICCBased Gray, RGB-LUT or CMYK,
  including through Separation/DeviceN/Indexed) keeps its source components
  in `ShadingSource` and re-converts its stops/`pixels` and `/Background`
  when `sh` or a shading pattern is emitted, before the ink pass complements
  them.  An axial/radial shading keeps one quadruple per stop; a type 1 or
  mesh (types 4-7) shading keeps a 4-byte source texture next to its RGBA
  one (the mesh fills both in the same rasterisation pass, so subdivision
  and coverage agree).  A texture above `SHADING_SOURCE_PIXEL_LIMIT`
  (1<<20 texels) keeps only its parse-time conversion; the current caps
  (513x513) never reach that limit, so it exists for future raster sizes.
  An /Indexed image whose base is an ICC RGB profile does the same for its
  palette: `palette` holds the parse-time conversion and
  `palette_icc`/`palette_src` let the renderer re-convert each entry under
  the paint-time intent/BPC (the image cache key includes both).  An
  /Indexed CMYK palette keeps its existing `cmyk_palette_icc` per-pass
  treatment.  A matrix/TRC or Gray shaper has no LUT, but lcms still
  derives a black point with BlackPointAsDarkerColorant (device black through
  the shaper, L* clamped to 0..50); sRGB/D50 shapers land on zero, so BPC is
  a no-op for ordinary profiles but not for one with a lifted TRC.  `apply`
  and `apply_rgba` keep the old flags-off semantics; `apply_with_policy` and
  `apply_rgba_with_policy` take the `Bpc` policy.  lcms keys the forced-v4
  BPC off the destination profile's version while `Bpc::enabled` uses the
  source's, so a v2 lifted shaper differs under Default (explicit On
  matches).  BPC does not apply to device-link profiles by definition
  (cmscnvrt.c:1119-1127).
- **A group's /CS applies only to isolated groups.**  A non-isolated group
  blends in its parent's space and its /CS is ignored (ISO 32000-2 Table
  145), so the /DeviceCMYK page and form groups on 125944523.pdf need no
  work at all.  pdfium ignores a group's /CS everywhere (it reads it only
  for a soft mask's /BC), pdf.js honours the one-component case with a
  Rec.709 grayscale pass, and MuPDF honours isolated groups with
  coefficients of its own.  Two isolated cases are implemented: a
  one-component /CS has its group buffer greyed before it composites
  (Rec.709 luma, pdf.js's answer), and a /DeviceCMYK group is recorded as
  two ink passes - complemented C/M/Y as R/G/B and complemented K as grey -
  which lets the RGB blend functions compute the subtractive blend of
  11.3.4/11.3.5.3 (`DrawOp::CmykGroup`, `combine_cmyk`); a mark without a CMYK
  tint makes the group fall back to being drawn as before.  Other /CS values
  are ignored.  The page group is isolated by definition - its backdrop is the
  paper - so its /CS applies whatever /I says (pdfium sets a page isolated
  unconditionally, cpdf_page.cpp:63; MuPDF greys a page with no /I), and
  run_page wraps the whole page: grey groups take the finished display list,
  CMYK pages record their content as two ink passes; the annotation
  appearances painted afterwards stay outside the page group (pdf.js and
  MuPDF both paint them after it) while an appearance's own /Group is honoured
  like any form's.  A page whose marks have no CMYK tint skips the extra
  passes and is drawn as before.  docs/notes/group-colour-space.md holds the
  measurements and the validation against MuPDF.
- **The page is an isolated group over the paper**: its raster starts
  transparent and is flattened onto white at the end (ISO 32000-1 11.4.7;
  pdf.js renders onto a transparent canvas).  This is what a group's blend
  sees when it reaches bare paper - /Screen over unpainted paper yields the
  source colour, not white.  Materialising the paper first made the Gartner
  cover's masked /Multiply /ca 0.58 group paint the fill instead of
  backdrop x fill.
- **A transparency group takes the invocation alpha once.**  The /ca in
  force at `Do` belongs to the group; its content starts at fill alpha 1
  (pdfium resets the initial fill alpha of a form before rendering it,
  cpdf_renderstatus.cpp:443-445, and applies `group_alpha` once when the
  buffer is composited, :793-795).  Pushing the invocation alpha into the
  marks as well squares it: tcpdf/example_062 paints one XObject at
  scales 1/3..4/3 under /ca 0.4, 0.6, 0.8 and 1, and the 0.8 copy came
  out at 0.64 until the content started at 1.  An inner `/ca` still
  applies per mark, so two overlapping marks at 0.5 stack to 0.75 in the
  buffer and the group fades that to 0.375.
- **Widget appearances**: pdfium generates one for a widget without /AP
  whatever /NeedAppearances says (cpdf_appearancegenerator_forms.cpp), so
  the generator runs after the stored /AP lookup and covers /Tx, /Btn
  (check box, radio, push) and /Ch (combo, list).  The field text goes
  through emit_widget_text, which follows CPVT: a single line is centred
  vertically, MultiLine starts at the top, a comb field centres one
  character per MaxLen cell on one line, a password shows asterisks, and
  /Q aligns each line.  MultiLine sets AutoReturn, so lines break by
  CPVT's division rules, not on spaces: Latin and digit runs stay whole,
  closing punctuation stays with the word before it, opening punctuation
  with the word after, connectives (comma, hyphen, dot, slash) never
  break, CJK breaks between characters, and the break rewinds to the
  last division point rather than splitting a word
  (NeedDivision, cpvt_section.cpp:124-174; SplitLines, :542-670).  tools/pdfium-widget-cases.py builds the fixtures
  the corpus lacks (only tcpdf/example_052 has a widget without /AP).
  The rows follow CPVT's line metrics: a line's ascent and descent are
  the font's, scaled by the size, and the next baseline sits
  ascent + leading - descent below the previous one, with leading zero
  (cpvt_section.cpp:560-660, cpvt_variabletext.cpp:660-692).  What the
  reference paints for a widget without /AP is the form-filler overlay,
  not the appearance stream, so its geometry is the overlay's: the text
  plate is the client rect, the widget rect deflated by the border width
  (CPWL_Wnd::GetClientRect, fpdfsdk/pwl/cpwl_wnd.cpp:466-477), not the
  twice-inset appearance body.  A comb field's cell separators are
  vertical lines at that rect's cell boundaries in the border colour and
  width, solid or 3-on/3-off (CPWL_Edit::DrawThisAppearance,
  fpdfsdk/pwl/cpwl_edit.cpp:149-197).  A combo's edit stops one unit
  left of its 13-unit button (fpdfsdk/pwl/cpwl_combo_box.cpp:185-204,
  285-296), which is a 220-grey fill inside a 2-unit beveled black
  border with a 6-unit triangle (cpwl_cbbutton.cpp:22-58, the bevel
  bands per cfx_renderdevice.cpp:1493-1555).  An embedded program is
  measured by its own face (hhea ascender and descender over unitsPerEm,
  ProgramMetrics in cpdf_annotfontmap.cpp:228-242), not by the
  descriptor's /Ascent and /Descent, which move nothing.  A field's
  Unicode value reaches the font through its reverse ToUnicode map and a
  composite font's line is emitted as a hex string.  tools/pdfium-widget-cases.py
  has a CJK field that embeds a subset of the bundled AR PL UMing face;
  the reference resolves some full-width punctuation through a fallback
  face in this build, so compare that field's breaks, not its pixels.
  A stored /AP is left
  alone: the reference draws no overlay for it.
- **Non-separable blends scale, they do not clamp.**  Hue, Saturation,
  Color and Luminosity run through SetLum/ClipColor: when the shifted
  colour falls outside [0,1] every channel is re-scaled around the
  luminance so the luminosity the mode promises survives (`clip_color`,
  Skia `SkRasterPipeline_opts.h:2313`; pdfium `ClipColor`,
  `core/fxge/dib/cfx_scanlinecompositor.cpp:49-64`).  A plain per-channel
  clamp keeps the hue but loses the luminance: pdfium renders
  Luminosity green-over-magenta as (0,139,71) where a clamp gives
  (0,181,54).  Our rasteriser delegates these modes to the vendored
  tiny-skia, whose `clip_color` tested `mx >= 0` where Skia tests
  `mn >= 0`, so the low clip never ran.  The fork is fixed and pinned by
  `pipeline::blend_tests::luminosity_clips_below_zero`; xfermodes2 was the only
  corpus page that needed it.
- **A filled rectangle is snapped, not antialiased.**  pdfium takes a path that
  is a rectangle (`CFX_Path::GetRect`) and fills the integer rect around it,
  giving one pixel back on whichever edge has the larger slack, so each edge
  rounds to the nearest whole pixel while the size stays `ceil(w) x ceil(h)`
  (cfx_renderdevice.cpp:656-716).  The branch needs a filled, unstroked path and
  `fill_options.rect_aa` clear, which is the default render option.  Glyph
  outlines are exempt because pdfium rasterises text from glyph bitmaps, and a
  Type3 CharProc is exempt explicitly: pdfium renders that form with
  `bRectAA = true` (cpdf_renderstatus.cpp:1043).  `DrawOp::Path::rect_aa`
  carries that flag, and the renderer snaps only when it is clear and the path
  is not a glyph.  This is the single broadest rule in the corpus: 76 pages
  moved, p99 0.00620 -> 0.00551, and "differ from both" 12 -> 7.
- **CJK substitution**: the charset comes from the font's /Encoding and CID
  ordering (GBK -> GB2312, Shift-JIS, Big5, Hangul), not from its name — a
  simple TrueType font named "MicrosoftYaHeiUI" with /WinAnsiEncoding is
  ANSI.  For a CJK charset pdfium tries its per-language Linux table before
  any style scoring (fx_linux_impl.cpp:36-40,92-143): a GB font takes
  AR PL UMing CN Light, so that face and WenQuanYi Micro Hei are bundled.
- **A Type 1C face is rasterised, not outlined.**  A /Type1 font whose
  outlines are a bare CFF (/FontFile3) has no sfnt tables, so skrifa
  cannot open it and the glyph must go to FreeType instead - unhinted,
  addressed through the CFF charset (cfx_face.cpp; render_face +
  cff_glyph_index).  Painting it as an outline skips the text gamma and
  leaves every stem about 1.5% light; the tell is an ink gap that closes
  with resolution.  The name comes from the CFF charset for a /Type1C and
  from the program's built-in encoding when the PDF has no /Encoding
  /Differences (pdfium cpdf_type1font.cpp); both are needed - 3bigpreview
  0.0132 -> 0.0054 and example_065 0.00725 -> 0.00025.
- **Text larger than 50 device units** is drawn as outlines, not glyph
  bitmaps (cfx_renderdevice.cpp:1184-1194: |char2device.a| + |b| over 50
  falls back to DrawTextPath), which also skips hinting and the text gamma.
- **Below that, glyph bitmaps are rasterised in the page's frame.**  The
  em->FreeType matrix must not carry the page rotation: the /Rotate 90 and
  270 display matrices are transposes (negative determinant), so a matrix
  built straight from text->device mirrors every glyph - text on those
  pages came out flipped and, on a line, backwards.  `glyph_bitmap_matrix`
  (cpu.rs) swaps the two off-diagonal terms for those pages, which is
  exactly undoing the transpose, and is pinned by
  `cpu::tests::a_rotated_page_rasterises_glyphs_upright`.  /Rotate 0 and 180
  have diagonal display matrices and are unaffected; text at 50 device
  units or more never reaches this path (above).
- **Type 1 substitutes in the outline path**: the generic Chrome faces are
  multiple masters whose charstrings need blending, which our own Type 1
  interpreter cannot do; their outline comes from FreeType by glyph name
  instead.
- **CCITT fax images are decoded, not passed through.**  `CCITTFaxDecode`
  is a terminal image filter, so `image_data` hands the renderer the bytes
  left after the earlier filters and `ImageFilter::Ccitt` decodes them
  (vendored `fax` 0.2.6, `vendor/fax`).  Two rules matter for the
  parameters: an array-form `/DecodeParms` lines up with `/Filter`, so the
  fax dictionary sits at the `CCITTFaxDecode` position (`[null <<...>>]` for
  `[/ASCII85Decode /CCITTFaxDecode]`, `interp::ccitt_params`), and `/Columns`
  overrides the image width (FaxModule::CreateDecoder, faxmodule.cpp:712).
  Reading the compressed payload as 1-bit rows is what made 3bigpreview's
  tiling stencil a solid block: its 8x8 mask is 17 fax bytes, and pdfium's
  fax module, libtiff and `fax` all decode the same rows from them.
  Only Group 4 (`/K` < 0) is decoded today; a Group 3 stream draws nothing.
- **A pattern keeps the coordinate system of the stream that named it.**
  `/Matrix` maps pattern space to the CTM at the start of the content
  stream where `SCN`/`scn` ran (ISO 32000-1 8.7.3.1; pdfium
  `SetCTMAtBeginningOfContent`, cpdf_streamcontentparser.cpp:1398-1405).
  A Type3 CharProc or a form that *inherits* the fill therefore paints the
  pattern in the page's space, not in its own: composing it with the
  CharProc's glyph-space CTM shrinks a 128-unit gradient into a few pixels
  and flattens it (`bug_743`).  `fill_pattern_ctm`/`stroke_pattern_ctm`
  record the anchor at selection time and every emit path takes it as a
  parameter; `a_type3_charproc_inherits_a_pattern_fill` pins it by painting
  the same glyph at 12 pt and 36 pt and demanding one identical shading
  matrix.
  Where pdfium paints nothing (a `/PatternType 2` stroke) pdf.js is the
  reference and it agrees with us on `gradient_pattern_stroke_order.pdf`
  (MAE 0.00016), but it is wrong about the anchor: a form that *inherits* a
  stroke pattern scaled by `2 0 0 2 0 0` compresses the gradient to half
  its page-space extent in pdf.js (measured: t = x/200 instead of x/100),
  because it composes the pattern with the fill-time CTM.  The spec's
  parent stream is the one that named the pattern, so we keep x/100.
- **Tiling cells**: an uncoloured (/PaintType 2) cell inherits the painting
  path object's graphic state (cpdf_rendertiling.cpp:154-159), whose fill
  colour is the pattern, so its text is painted through the *outline* path
  (cpdf_renderstatus.cpp:953-957) — not the FreeType glyph bitmap.  Building
  those cells with `ft_text` off is what makes 2_uncolor_tiling match; do not
  "unify" it with coloured cells.
  A tile sits at its **own** pattern-space origin: `(col * XStep,
  row * YStep)` transformed and rounded to the pixel
  (`tile_origin`, cpdf_rendertiling.cpp:187-235 in the fork).  pdfium 8125
  and the corpus goldens instead advance each aligned cell by the cell
  width rounded up, so a 7.68 px step lands at 0, 8, 16, 24 and drifts a
  fraction of a pixel per cell - upstream fixed that as a bug, and ISO
  32000-1 8.7.3.1 wants multiples of /XStep, so do not "align" the step to
  match the golden (a 576 dpi A/B: exact 0.103 -> stepped 0.0234, origins
  identical).  Same on 3bigpreview, whose pattern region stays ~0.09 against
  both references for this reason.
  pdfium also drops the object's constant alpha on a tiling-pattern fill:
  the cell is rasterised in a fresh context with no states
  (`DrawPatternBitmap`, cpdf_rendertiling.cpp:39-80, 196-205) and the tiled
  screen is composited with `alpha=1.0` and Normal
  (cpdf_renderstatus.cpp:1304-1306), so `/ca` on the fill is lost.  pdf.js
  applies it and the spec says to (ISO 32000-1 11.6.4.4), so we apply it:
  xfermodes3's remaining 0.0045 against pdfium is exactly this, and it is
  the only page that needs the distinction.
- **Text fixtures that assert on the op kind must clear the 50-unit line.**
  Text at or below 50 device units is drawn from a glyph bitmap (`DrawOp::Glyph`,
  |a|+|b| <= 50, cfx_renderdevice.cpp:1184-1194) and above it from outlines; a
  fixture that sits on the boundary flips with whatever warmed the bitmap
  pipeline first.  The .notdef fixture therefore uses 60 pt and the glyph
  tests 9-14 pt, and no fixture in the crate uses 49-51.
- **A missing glyph follows the font type.**  ISO 32000-1 9.6.6 gives a
  *simple* font a .notdef fallback: a code with no glyph paints the face's
  glyph 0, so the character shows as a box instead of vanishing (font.rs
  outline_to, after the Type3 path).  A composite (CID) font has no such
  rule and pdfium paints nothing there, which is what we do;
  TORCULAR_NOTDEF=1 opts into the mark for that case.  Do not widen it to
  CID by default: measured 0.0336 MAE against the oracle when the box is
  painted where pdfium leaves the page blank.
- **A shading pattern is anchored at the stream start, not at the fill.**  A
  `/PatternType 2` fill paints its `/Shading` with
  `pattern_to_form * mtObj2Device` (cpdf_renderstatus.cpp:1256), where
  `pattern_to_form = /Matrix * parent_matrix` (cpdf_pattern.cpp:36) and
  `parent_matrix` is the CTM the content stream began with, fixed once by
  `SetCTMAtBeginningOfContent` (cpdf_streamcontentparser.cpp:1398-1405) and
  never updated by `cm`.  A `cm` therefore moves the filled path but not the
  gradient, which is what ISO 32000-1 8.7.3.1 says too (the pattern matrix
  maps pattern space to the page default space).  Inside a form the anchor is
  the form matrix, so a soft mask whose /G form contains no `cm` gets the
  /SMask-time CTM exactly once.
  The recorded matrix then composes *before* the page->device transform: this
  tiny-skia fork's `pre_concat` applies its argument first
  (path/src/transform.rs:231-240), so `post_concat` is the one that means
  shading then viewport.  The wrong order is invisible on a horizontal
  gradient (the error lands in the y translation) and collapses a vertical
  one into a step; that was example_058's entire residual.
- **Mesh rasterisation**: a Gouraud mesh (shading types 4/5) follows
  `DrawGouraud` (cpdf_rendershading.cpp:357-456) — integer scanlines, spans
  from floor(left) to ceil(right), colour interpolated along the row's two
  edges then across the span.  Types 6/7 follow `PatchDrawer`
  (cpdf_rendershading.cpp:700-840): subdivide until the corner colours
  differ by under four levels (or the patch is under two device units),
  then fill that patch's cubic boundary as a path in the corner colour.
  That fill is a full-cover one, so a pixel the span only touches is
  painted, and the silhouette is a pixel wider than a centre test.
- **Blend mode names**: pdfium's table (cpdf_generalstate.cpp:33-71) ends at
  Luminosity; /BM /Modulate and every other spelling fall back to Normal.
  Skia has kModulate and tiny-skia does not, and adding it would move us away
  from the reference — the Modulate swatches in xfermodes3 are drawn with
  /BM /Normal anyway.
- **Damaged-file recovery order**: `1m_same_xxxx` and `1m_diff_lsjdf` hold the
  same two copies of a content object (first "lsjdf", then an appended
  "XXXX") and differ only in where a line breaks.  The reference renders
  "XXXX" for the first and "lsjdf" for the second, so its choice depends on
  a byte offset inside the damaged tail rather than on any rule we can
  reproduce.  We keep the later copy (the `1m_same_xxxx` answer, 0.0006) and
  therefore stay 0.0106 off on `1m_diff_lsjdf`; do not flip the rebuild to
  first-wins, it just swaps which of the two is wrong.
- **Sampled shading row order**: a type 1 function shading's pixmap is
  filled bottom-up (row 0 = the domain's y minimum) and pdfium fills its
  bitmap top-down in device space, so the rows follow the sign of the
  shading /Matrix composed with the *pattern* matrix (a /PatternType 2) or
  the content CTM (`sh`) — not the page flip, which the shading bitmap
  carries as well.  Meshes rasterise top-down and keep the CTM rule.
  Getting this backwards flips the shading (2_shading_type1).
- **Annotation goldens**: `pdfium/annots/*` is the gate for generated
  appearances — the checked-in golden agrees with live pdfium on every one
  of them (<= 0.0002).  The widget fixtures are the exception:
  `fx/form/calcorderindex_test` and `fx/js/widget_javascript` set their
  field text in unembedded SimSun/Helvetica, and the golden was rendered
  with a different font stack, so golden-vs-live (0.021-0.023) is larger
  than our gap to live pdfium (0.005-0.007).  Judge those two against the
  live oracle, not the golden.
- **Reading the corpus survey**: the four counts use a hard 0.005
  threshold against two references, so they saturate.  706 of 829 pages
  are already <= 0.001, and the 166 "golden-only" pages are ones where the
  checked-in golden and live pdfium differ from each other by 0.006-0.0095
  (text anti-aliasing across pdfium versions), so no renderer can be
  within 0.005 of both.  Judge a round by p90/p99 and by the page's own
  numbers; only the 14 "differ from both" pages can move a count.
  docs/notes/raster-parity.md "Reading the survey" has the measurements.
- **Unembedded CJK**: a Japan1/Korea1/GB1/CNS1 CID font is requested as
  `MS Mincho`/`Batang`/`SimSun`/`MingLiU` (font.rs), and pdfium's Linux
  backend then walks its per-language alias table before any generic face
  (`core/fxge/linux/fx_linux_impl.cpp:36-57,91-138`).  Mirror that order
  (`substitute.rs` `linux_cjk_aliases`) — without it a Japanese name lands
  on a Latin serif and the run paints nothing (`3bigpreview`).
- **Unembedded fonts**: follow pdf.js's selection instead of name heuristics.
  The serif class is `/Flags` bit 2 plus (only with a descriptor) the
  `getSerifFonts()` table after the std/non-std aliases; that table has no CJK
  families, so `SimSun`/`STKaiti` land on the generic sans-serif
  (`ch_1.pdf` matches the pdf.js oracle to 0.0029 this way).
- **Goldens vs live pdfium**: the checked-in PNGs were rendered into
  `int(page_size * scale)` pixels (a 595.276 x 841.89 page becomes 595 x 841)
  while `torcular render` and pdfium-dump use `ceil` (596 x 842).  The page
  scale is part of the display matrix, so the content shifts by a pixel; the
  gate crops the extra row/column and defers to a live pdfium render.  Do not
  change the transform to match a golden.
- The golden gate runs with `TORCULAR_SYSTEM_FONTS=0` for determinism, so
  `ch_1.pdf` falls back to the bundled Noto Serif CJK there and stays the
  single `tools/golden-known.toml` entry.

## Verification

Always use the release binary (the gates default to
`target/release/torcular`):

```sh
cargo test --release --workspace
tools/perf-lint.sh   # performance lint gate (strict tier, ratcheted baseline)

# Canonical full gate: T2 + item corpus + raster, encrypted PDFs INCLUDED.
# An unsupported security handler is a failure (only a user password skips).
tools/full-corpus-gate.sh
tools/with-memory-limit.sh tools/golden-corpus.py --corpus ../refs/engines/pdfium/testing/corpus --limit 100000
python3 tools/pdfium-text-order.py --corpus ../refs/engines/pdfium/testing/corpus
python3 tools/text-corpus.py --corpus ../refs/engines/pdfium/testing/corpus
python3 tools/pdfium-vertical-order.py --corpus ../refs/engines/pdfium/testing/corpus
python3 tools/pdfium-writing-cases.py --corpus ../refs/engines/pdfium/testing/corpus
```

Performance lint: `perf-lint.toml` classifies every workspace member into
`strict` (torcular-syntax/content/layout/render — the parse/interpreter/layout/
raster hot path), `relaxed` and `excluded` (the GPUI shell).  The gate is
ratcheted: `perf-lint-baseline.json` freezes today's 181 strict findings, so
only new violations (or re-tiering/baseline edits, which the policy guard
rejects) fail.  Fix a finding by interning with `perf_guard`/`FxHash` rather
than swapping the container type; the rules are class-unified on purpose.

Live oracles: `tools/oracle/pdfium-dump --ppm out.ppm --dpi 72 <pdf> 1` and
`node tools/oracle/pdfjs-render.mjs <pdf> 1 out.png 72`.  Compare with
`tools/pixel-diff.py` or `tools/golden-corpus.py`'s `compare()`.

## Status and detail

**Text measurement vs painting (2026-11-29).**  Reflow measures per-character
advances by default (`measure_text_width`), which is what the writer paints:
Type0/Identity-H show operators advance by `hmtx`.  `translate
--shaped-measure` (opt-in, default OFF) switches
`wrap_text`/`reflow_draw_box`/`plan_reflow` to rustybuzz shaped advances
(`torcular-write/src/shaping.rs`) and sets `OverlayText::shaped`, which makes
the writer emit `[<gid> adj ...] TJ` so the ink matches the measurement on
plain one-to-one runs (T-TYPE-1b2).  A run the shaper substitutes (a Latin
`fi`/`fl`/`ffi` ligature) is painted from its shaped glyph ids when the guard
in `shaping::shape_ligature_run` holds: strictly increasing clusters, one
glyph per cluster, zero placement offsets, at least one non-charmap glyph.
`create_subset_font_with_glyphs` subsets those ids and the ToUnicode entry for
each gid carries the whole cluster (`0066 0069` for `fi`, allowed by
ISO 32000-1 §9.10.3).  Joined Arabic and anything needing bidi or mark
reordering still declines the guard and paints unshaped, measurement only
(slice B).  The flag stays off by default, and flag-off output is
byte-identical to the unshaped writer (`docs/notes/p3-gaps.md` P3-TYPE-1 /
T-TYPE-1b2, `docs/notes/shaped-gid-design.md`).

**GPUI shell input (2026-12-04).** Typed keys only reach
`crates/torcular-gui` when the listener sits on the element that owns the focus
handle (`div().track_focus(handle).on_key_down(...)`): `window.on_key_event` called
inside a `canvas` paint registers on the canvas node, while the focus node is the
tracked root, so the focus dispatch path never visits it.  Under GNOME Wayland
the shell must use gpui's `wayland` feature (both backends compiled, selected when
`WAYLAND_DISPLAY` is set); on X11 mutter drops `_NET_ACTIVE_WINDOW` requests carrying
`CurrentTime` (gpui's default), so `x11_focus::activate` re-sends them with a real
server timestamp.  Committed field edits are saved to
`$XDG_DATA_HOME/torcular/edits/<stem>.edited.pdf` so they survive a restart.

`GPT.md` (workspace root) is the task handoff; `docs/02-acceptance.md` holds
the accepted numbers; `docs/notes/text-reference-alignment.md` records the
text/layout alignment evidence and `docs/notes/raster-parity.md` the
corpus-wide render survey (which pages still differ, and why).
