# Raster parity with pdfium and pdf.js

Survey method: `tools/raster-survey.py` renders every corpus page (829
`*_expected.pdf.0.png` pairs) with `torcular render` and with the live
pdfium raster oracle (`tools/oracle/pdfium-dump --ppm`) at the golden's own
resolution, then computes MAE between all three images.  `TORCULAR_SYSTEM_FONTS=0`
keeps the font choice deterministic.  The tool is the reference for these
numbers: the buckets use a hard 0.005 threshold and crop the three images to
their common extent, and both choices move a handful of pages that sit on the
line, so the counts are only comparable between runs of the same script.

## Current state

```text
pages                     829
median MAE (vs pdfium)    0.000030
mean MAE (vs pdfium)      0.00096
p90 / p99 / max           0.00133 / 0.00458 / 0.3607
agree with both oracles   636   (MAE <= 0.005 against pdfium and the golden)
match pdfium, not golden  188   (the two references' own AA differs; see below)
match golden, not pdfium    2   (pdfium-version difference, see below)
differ from both            3
```

The 649/166 split recorded two rounds ago came from an ad-hoc run whose
canvas convention was not captured; the same engine measured with
`tools/raster-survey.py` gave 634/181 with no rendering change, so that
difference is a convention and not a regression.  The step from 634/181 to
635/185/"differ from both 12 -> 7" is the rectangle-snap round below,
635/187/2/5 the shading-pattern round, 635/188/2/4 the transparency-
group one and 636/188/2/3 the group-compositing round.

## Reading the survey

The four counts are a hard threshold, which makes them a coarse and
saturating signal: a page agrees only when its MAE is at or below 0.005
against *both* the checked-in golden PNG and the live pdfium raster.  Most
work therefore cannot move them.

* **719 of the 829 pages are already at or below 0.001**, and 45 more sit
  in [0.004, 0.005).  A fix that takes a page from 0.004 to 0.0005 crosses
  no threshold; it shows up in p90/p99 and in that page's own number.
* **185 pages cannot reach "both"**: on those pages the two references
  disagree with each other (median MAE(P,G) 0.012, 0.006-0.0095 on the
  FRC_8.2.2 set, more where there is more text).  The images
  are visually identical; the residual is text anti-aliasing and weight,
  i.e. a pdfium-version difference between the checked-in goldens and this
  build.  A page with ~5% text coverage and a 50-level per-pixel
  difference lands at 0.05 * 50 / 255 = 0.01, which is why such small
  rendering differences cross the 0.005 line.  101 of the 180 pages in
  the two tail buckets also differ by one pixel of canvas (the golden is
  `int(size)` at 595x841, the live oracle `ceil` at 596x842), but
  comparing on either grid gives the same residual (0.0074 vs 0.0076), so
  the canvas is not the cause.
  Our own MAE against the live raster is 0.0000 on several of them.
  `tcpdf/example_052`, the corpus's only widget without /AP, is one: 0.0003
  against live, 0.0066 against the golden.
* **The 3 "differ from both" pages are the real backlog**: there the two
  references agree and we are the outlier.  They are listed under
  "Remaining, classified" below: bug_743's Type3 gradient (a pdfium gap we do
  not copy), 3bigpreview's stencil pattern plus its substituted Japanese run,
  and `1m_diff_lsjdf`'s corrupt-file recovery.

So a round that fixes something outside those 9 pages shows up as a
lower p90/p99 and a lower per-page MAE, not as a higher count.  The last
rounds changed literally no corpus page: they touched widget appearance,
and no corpus page needs it (every corpus widget has an /AP, and
`example_052` is already at 0.0003 against the live raster).

## Closed this round

| Symptom | Rule | Result |
| --- | --- | --- |
| Type 1 text came out about 1.5% light, and the gap closed with resolution | pdfium rasterises a Type 1 face through FreeType with FT_LOAD_NO_HINTING and applies its text gamma, addressing the glyph by a name: the CFF charset for a /Type1C, the program's built-in encoding when the PDF has no /Encoding /Differences (cfx_face.cpp, cpdf_type1font.cpp).  Both cases were falling back to outlines here - a bare CFF has no sfnt tables for skrifa to open, and the name lookup only consulted the PDF side | 3bigpreview 0.0132 -> 0.0054 vs pdfium (0.0132 -> 0.0055 vs golden), example_065 0.00725 -> 0.00025, FRC_10_8.2.4_View_C 0.0020 -> 0.0014; 635 / 188 / 2 / 4 -> 635 / 189 / 2 / 3, p90 0.00143, p99 0.00458 |
| A group XObject painted under `/ca` came out too transparent | The invocation alpha belongs to the group as a whole: pdfium resets a form initial fill alpha to 1 before rendering its content (cpdf_renderstatus.cpp:443-445) and applies `group_alpha` once when the buffer is composited (:793-795), so a mark without an alpha of its own stays opaque inside the buffer.  We were also giving every mark the invocation alpha, which squares it; the 0.8 copy of example_062's XObject came out at 0.64 in every channel.  An inner `/ca` still applies per mark | example_062 0.0057 -> 0.0010 (pdfium is 0.0108 from the golden, we 0.0108: the page is reference noise from here on); no other page moved, p90 0.00155 -> 0.00150, p99 0.00476 -> 0.00467, differ-from-both 5 -> 4 |
| A soft mask over a shading came out flat (tcpdf/example_058) | Two rules, one per layer.  The mask form itself is painted at the CTM in force when `/SMask` was set (pdfium records it in CPDF_AllStates, cpdf_allstates.cpp:113-114) - that part was already right.  Inside it, a `/PatternType 2` fill anchors its `/Shading` at the CTM the *content stream began with*, not at the live CTM: pdfium `CPDF_Pattern::pattern_to_form = /Matrix * parent_matrix` (cpdf_pattern.cpp:36) with `parent_matrix` fixed by `SetCTMAtBeginningOfContent` (cpdf_streamcontentparser.cpp:1398-1405), and ISO 32000-1 8.7.3.1 says the same (the pattern matrix maps pattern space to the page default space).  Finally that matrix composes *before* the page->device transform; the renderer used `Transform::pre_concat`, which in this tiny-skia applies its argument first, so the viewport y translation was folded into shading space and every gradient with a vertical component collapsed into a step | example_058 0.0062 -> 0.0014 (its mask now ramps 0.651 -> 0 over the object and matches pdfium to 4e-5), bug_883026 0.0022 -> 0.0001; no page worse, p99 0.00493 -> 0.00476, differ-from-both 6 -> 5 |
| Text mirrored on a /Rotate 90 or 270 page | pdfium never folds the page rotation into the glyph bitmap matrix: it rasterises the glyph in the page's own frame and lets the rotated device place it.  The /Rotate 90/270 display matrix is a *transpose* (pdfium's display matrix has a negative determinant there), so an em->FreeType matrix built straight from it maps the glyph the wrong way round.  `glyph_bitmap_matrix` swaps the two off-diagonal terms for those pages, which is exactly undoing the transpose; /Rotate 0 and 180 are diagonal and untouched | a 200x100 page with `/Rotate 90`: its paths already agreed to 0.0000, its text came out mirrored (0.0212); now 0.0000.  tcpdf/example_060 0.0062 -> 0.0023 and the only page of the 829 that moved, p99 0.00551 -> 0.00493, "differ from both" 7 -> 6 |
| A filled rectangle with fractional edges came out antialiased | pdfium does not antialias a rectangle that is filled and not stroked: `CFX_RenderDevice::DrawPath` takes the rect out of the path (`CFX_Path::GetRect`) and fills the integer rect around it, giving back one pixel on whichever edge has the larger slack, i.e. each edge rounds to the nearest whole pixel while the size stays `ceil(w) x ceil(h)` (cfx_renderdevice.cpp:656-716, taken when `fill_options.rect_aa` is clear, which is the default render option).  Glyph outlines stay antialiased because pdfium rasterises text from glyph bitmaps, and a Type3 CharProc is exempt explicitly: pdfium renders that form with `bRectAA = true` (cpdf_renderstatus.cpp:1043) | example_027 0.0218 -> 0.0013, example_050 0.0187 -> 0.0012, example_049 0.0063 -> 0.0005, FRC_10_8.2.4_View_C 0.0052 -> 0.0020, zh_page 0.0030 -> 0.0002, appstoredescription3.1_en_updated 0.0015 -> 0.0000; 76 pages better and one worse by 0.00005, p90 0.00174 -> 0.00161, p99 0.00620 -> 0.00551, differ-from-both 12 -> 7 |
| `0.12 0 0 -0.12 cm 6 w` table border 6 px wide | pdfium splits object->device into an isotropic scale `S = max(|a|,|b|)` and a residual shape, strokes the outline in the isotropic space and then distorts it with the residual; the display list carries that residual (`StrokeStyle::residual`) and the renderer strokes in the isotropic space and maps the outline back (`cfx_agg_devicedriver.cpp:1656-1676`). Dashes keep `S`. | zh_file_structure 0.0215 -> 0.0006, path_7 0.4394 -> 0.0031, transformation 0.3189 -> 0.0044; 1_matrix 0.0063 -> 0.0005, path_10_jd 0.0043 -> 0.0001, 9_shapes 0.0085 -> 0.0005 |
| GB2312/GBK CID font drew with a serif CJK face (ch_1) | the CJK charset comes from the font's /Encoding and CID ordering, not its name, and pdfium's Linux GB table is tried before any style scoring: AR PL UMing CN Light, WenQuanYi Micro Hei, AR PL UKai CN (fx_linux_impl.cpp:36-40,92-143).  Both faces are bundled | ch_1 0.0968 -> 0.0009 |
| Text larger than 50 device units drew with glyph bitmaps | pdfium falls back to DrawTextPath when |char2device.a| + |char2device.b| exceeds 50 (cfx_renderdevice.cpp:1184-1194), which skips hinting and the text gamma | ch_1 0.0009, 2_color_tiling 0.0085 -> 0.0035, calcorderindex 0.0070 -> 0.0019, p90 0.0024 -> 0.0020 |
| A simple font named after a CJK family took the CJK path | the charset decides: a TrueType font with /WinAnsiEncoding is ANSI whatever its family is called (cfx_fontmapper.cpp GetCharset) | FRC_8.5_U_GoToR_NewWindow 0.0065 -> 0.0025 |
| Widgets without /AP painted nothing | pdfium generates a widget appearance from /FT, /V, /MK and /BS whatever /NeedAppearances says (cpdf_appearancegenerator_forms.cpp): /MK /BG fills the box, /BC strokes it inset by half the width, /Tx draws /V at the /DA size with /Q alignment, a single line centred vertically, MultiLine from the top, a comb field one character per MaxLen cell and a password one asterisk per character; /Btn draws the /MK /CA symbol (check, cross, star, circle, square, diamond), a radio as a circle plus a dot, a push button's caption centred; /Ch draws the value with a dropdown triangle or the option rows with the selected one on the dark blue bar | tools/pdfium-widget-cases.py: no /AP 0.0105 -> 0.0051, stored /AP 0.00073 -> 0.00021 |
| Non-separable blends clamped a negative channel instead of scaling it | Hue, Saturation, Color and Luminosity go through SetLum/ClipColor: when the shifted colour leaves [0,1] all three channels are re-scaled around the luminance, preserving it (`clip_color`, Skia `SkRasterPipeline_opts.h:2313`; pdfium `ClipColor`, `cfx_scanlinecompositor.cpp:49-64`).  The vendored tiny-skia tested `mx >= 0` instead of `mn >= 0`, so the low clip never ran; the fork is fixed and pinned by `pipeline::blend_tests::luminosity_clips_below_zero` | xfermodes2 0.0062 -> 0.0059 vs live pdfium, 0.0024 -> 0.0021 vs the golden; xfermodes3 0.0047 -> 0.0045 |
| Widget list rows and one-line centring sat a pixel off | a field's text is laid out by CPVT: each row is a line whose ascent and descent are the font's scaled by the size, the next baseline sits `ascent + leading - descent` lower with leading zero, and the block is one such advance per line (`cpvt_section.cpp:560-660`, `cpvt_variabletext.cpp:660-692`) | tools/pdfium-widget-cases.py 0.00510 -> 0.00263; the list rows now match pdfium row for row |
| A generated widget's overlay was off: text a pixel right, no comb separators, no combo button | a field without /AP is painted by the form-filler overlay, whose geometry differs from the appearance stream's.  The edit plate is the client rect, the widget rect deflated by the border width (`CPWL_Wnd::GetClientRect`, `fpdfsdk/pwl/cpwl_wnd.cpp:466-477`); a comb field strokes cell separators in the border colour and width, solid or 3-on/3-off (`CPWL_Edit::DrawThisAppearance`, `fpdfsdk/pwl/cpwl_edit.cpp:149-197`); a combo's edit stops one unit left of its 13-unit button (`fpdfsdk/pwl/cpwl_combo_box.cpp:185-204`, `285-296`), which is a 220-grey fill inside a 2-unit beveled black border with a 6-unit triangle (`cpwl_cbbutton.cpp:22-58`, bevel bands per `core/fxge/cfx_renderdevice.cpp:1493-1555`).  A stored /AP gets no overlay | tools/pdfium-widget-cases.py 0.00263 -> 0.00145; text extents, comb separators and the button match pixel for pixel |
| Multi-line widget text wrapped on spaces | a MultiLine field sets AutoReturn, so CPVT fills lines by its division rules: Latin and digit runs stay whole, closing punctuation stays with the preceding word, opening punctuation with the following one, connectives (comma, hyphen, dot, slash) never break, CJK breaks between characters, and a break rewinds to the last division point instead of splitting a word (`NeedDivision`, `cpvt_section.cpp:124-174`; `SplitLines`, `:542-670`) | the punctuation fixture now breaks line for line with the reference (0.00274 -> 0.00173) |
| A generated widget with an embedded font sat a pixel high, and its CJK text would not have been encodable | pdfium measures an embedded program by its own face, not by the descriptor: `ProgramMetrics` takes the hhea ascender and descender over unitsPerEm (`cpdf_annotfontmap.cpp:228-242`), and the descriptor's /Ascent moves nothing.  A field's Unicode value is encoded through the font's reverse ToUnicode map and a composite font's line is written as a hex string of its codes | tools/pdfium-widget-cases.py `--text 一\r一\r一`: the bar rows match at 288 dpi; the CJK field's breaks match line for line |
| A button widget with a stream /AP /N drew the stream | a button's /AP /N is a dictionary of states (ISO 32000-1 12.5.5); the fixture now writes /Off and the on state, and the stored appearance matches | stored-AP fixture 0.00073 -> 0.00021 |
| Unembedded non-standard names drew with a system metric-compatible face | CFX_FontMapper::FindSubstFace: a standard-14 name draws with pdfium's built-in face; any other name asks the installed faces for that exact family and otherwise takes Chrome Serif (descriptor /Flags Serif bit) or Chrome Sans, both Type 1 multiple masters whose glyphs are addressed by name and whose design vector is solved per glyph (weight, and width from the advance; cfx_face.cpp:2095-2130) | 5.5_simple_font 0.0170 -> 0.0081, bookmark 0.0041 -> 0.0007, the widget fixtures -0.001 each, p90 0.0026 -> 0.0024 |
| Uncoloured (`/PaintType 2`) pattern cells drew their text as FreeType bitmaps | pdfium gives an uncoloured cell the *painting path object's* graphic state (`cpdf_rendertiling.cpp:154-159`); that state's fill colour is the pattern, and text painted with a pattern colour takes the outline path (`cpdf_renderstatus.cpp:953-957`), so the cell's coverage is a path fill, not a glyph bitmap | 2_uncolor_tiling 0.0107 -> 0.0041, path_5_pattern 0.0012 -> 0.0006 |
| Type 6/7 patch meshes sat on a fixed sampling grid (2_shading_type_6_001) | `DrawCoonPatchMeshes` subdivides a patch until its corner colours differ by less than four levels along every side (or it is under two device units), then fills the patch's cubic boundary as a path in the corner's flat colour (`PatchDrawer`, cpdf_rendershading.cpp:700-840).  The fill is `full_cover`: every pixel its span touches is painted at full coverage, which is what makes the reference's silhouette a pixel wider than a centre test | 2_shading_type_6_001 0.0054 -> 0.0033, 2_shading_type_6_00 0.0044 -> 0.0026 |
| Coons patch fills missed cells the boundary only crossed (2_shading_type_6_001) | `PatchDrawer` fills the boundary path with `fill_options.full_cover = true`, so a cell the path crosses is painted even when its centre is outside.  The span fill keeps the centre test and additionally walks every cell each flattened boundary segment crosses (Liang-Barsky rejects a zero-length corner touch), which widens each patch to the reference's silhouette | 2_shading_type_6_001 0.0033 -> 0.0014 (240 -> 8 pixels over 8); 2_shading_type_6_00 0.0026 -> 0.0029, level-only on cells already painted by a neighbour, with no pixel flips |
| Mesh shading edges were a pixel inside the reference (2_shading_type5_h, 2_shading_type4_h) | pdfium rasterises a Gouraud mesh (types 4/5) with `DrawGouraud` (`cpdf_rendershading.cpp:357-456`): one span per integer scanline from `floor(left)` to `ceil(right)`, colour interpolated along the two edges and then across the span with truncating quantisation, so the silhouette reaches a pixel further out. Types 6/7 draw each patch as a path instead, and keep the centre-sampled fill (the scanline rule leaves a one-pixel seam between patch rows) | type5_h 0.0026 -> 0.0005, type4_h 0.0003 -> 0.0001, type_6_001 0.0059 -> 0.0054 |
| Type 1 function shading painted upside down (2_shading_type1) | the pixmap holds the domain bottom-up, so its rows follow the sign of the shading /Matrix composed with the pattern matrix — not the content CTM, whose flip the shading bitmap carries too (`cpdf_rendershading.cpp:277-330`); meshes rasterise top-down and keep the CTM rule | 2_shading_type1 0.0091 -> 0.0003, 2_shading_type1_sc_ 0.0046 -> 0.0002 |
| `[] 0 d` left the previous dash in place | an empty array is a valid pattern meaning solid: `CPDF_AllStates::SetLineDash` stores what the array holds (`cpdf_allstates.cpp:34-37`) | 9_shapes 0.0085 -> 0.0005 |
| 11-entry dash array drew solid | tiny-skia rejects odd arrays; ISO 32000-1 8.4.3.6 repeats the array once | path_7 0.0114 -> 0.0031 |
| Indexed palette in a stream ignored | ISO 32000-1 Table 92 allows a stream; read its plain content | colorspace*.pdf 0.0216 -> 0.0001 |
| 5100x6600 page image missing | decode cap 32M px was below the 256 MB byte budget; cap now 64M px | bug_898443 0.0475 -> 0.0000 |
| Screen form group over white stayed white | a form's transparency group composites with the *form object's* blend (unset -> Normal); /BM applies to the marks inside it | group_xobject 0.0089 -> 0.0004 |
| /Separation image painted black | fold the tint transform into a 256-entry palette and draw through the Indexed path | 1.pdf 0.0146 -> 0.0000 |
| Adobe CMYK JPEG painted black | Adobe CMYK samples are stored inverted; undo before CMYK->RGB | 1.pdf 0.0146 -> 0.0000 |
| Type3 CharProc colours ignored | execute the CharProc as a content stream with the text object's state (pdfium ProcessType3Text) | type3 0.0090 -> 0.0004, 5.5_simple_font 0.0200 -> 0.0156 |
| Square/Circle annotation without /AP stayed blank | generate the appearance from /IC, /C and the border style (pdfium CPDF_AppearanceGenerator, cpdf_appearancegenerator_shapes.cpp:812-864) | ocg 0.0113 -> 0.0000 |
| Ink annotation without /AP stayed blank | stroke every /InkList path with round caps/joins and the /Border width (GenerateInkAP, cpdf_appearancegenerator_shapes.cpp:748-793; the frame is the points grown by half the width, MeasurePaintedBox) | annotation_ink_multiple 0.0044 -> 0.0015, annotation_ink 0.0005 -> 0.0001 |
| Ellipse annotations on a flipped page stayed blank | annotation appearances start from the default graphics state, not the page content's leftover CTM (cpdf_annot.cpp:1109-1160); a Word export's `1 0 0 -1 0 792 cm` leaked into every appearance | annotation_ellipse_fill 0.0039 -> 0.0000, annotation_ellipse 0.0008 -> 0.0000, annotation_square_fill_negative_border 0.0012 -> 0.0000 |
| Generated appearances ignored /CA | emit the `/GS` ExtGState with /CA = /ca = the annotation's /CA (cpdf_appearancegenerator_common.cpp:569-586) | annotation_square_fill_opacity 0.0002 -> 0.0001, circle_fill_opacity likewise |
| FreeText without /AP stayed blank | parse /DA (page resources -> AcroForm /DR -> synthesised Helvetica), draw the /C background and the /BS border style in the /DA colour (solid ring, dash, beveled/inset shades, underline; none when /DA has no colour), collapse /Contents to one unwrapped line in the text plate (/Rect deflated by twice the border width), centre it vertically, apply /Q and search CPVT's ladder for a /DA size of 0 (cpdf_appearancegenerator_freetext.cpp:251-272, cpdf_appearancegenerator_common.cpp:411-503) | annotation_freetext 0.0021 -> 0.0005; tools/pdfium-annot-freetext.py 0.0236 -> 0.0039 |
| Highlight/Underline/Squiggly/StrikeOut without /AP stayed blank | fill or stroke every /QuadPoints quad, as an oriented frame when its data is consistent and as its rectangle otherwise, with /C and Highlight's Multiply blend (cpdf_appearancegenerator_markup.cpp:152-345) | annotation_highlight 0.0003 -> 0.0000, underline/strikeout/squiggly likewise |

## Remaining, classified

* **Font substitution (not a raster bug).** `ch_1` 0.0968 (unembedded GBK
  CID; pdf.js's sans-serif choice is implemented, the golden picked another
  face); `5.5_simple_font` 0.0170 (AGaramond/MinionMM/Batang: pdfium and
  pdf.js differ from each other by 0.0105, so no common answer exists);
  `example_027` 0.0217 and `example_050` 0.0186 show the same three-way
  spread (pdfium vs pdf.js 0.029/0.028, us in between).  Unembedded
  Japanese and Korean names now walk pdfium's Linux alias table
  (`MS Mincho -> TakaoMincho, IPAMincho, ...`) and reach a JP face before
  the Chinese ones; the bundled package ships no CJK face at all, so under
  the gate `3bigpreview` gains (0.0142 -> 0.0132) while `5.5_simple_font`
  gives up the Latin face it used to borrow (0.0156 -> 0.0170).
  The page has two residuals and neither is a rule.  The HonMincho-M run
  (128 glyphs, 6.15pt, the only non-embedded font) sits at 0.048 inside its
  77x79 box.  The gate already resolves it to the right family: its glyphs
  are pixel-identical to forcing Noto Serif CJK JP Regular, and at 288 dpi
  the two engines put the same glyph in the same columns with the same
  outlines - pdfium just draws the stems a pixel thicker (1443 ink against
  981 in the box).  A face sweep confirms that weight is what matters:
  forcing one candidate at a time
  (TORCULAR_FONT_DIRS + SYSTEM/BUNDLED=0, MAE measured in that box against
  pdfium's own raster) gives Noto Serif CJK JP Regular 0.0480 (ink 981),
  Serif Medium 0.0372 (1116), Serif SemiBold 0.0264 (1263), Sans Regular
  0.0436 (1338), Sans Medium 0.0446 (1565), WenQuanYi Zen Hei 0.0641 (1197),
  against pdfium's 1443 ink, with the error falling monotonically as the
  face gets heavier.  Toggling TORCULAR_HINTING or TORCULAR_NO_FREETYPE, or
  turning system/bundled fonts on or off, does not move any of these
  numbers, so the weight is in the glyph rasterisation, not in the choice.
  Nothing in ISO 32000-1 fixes the weight of a substitute, so this is a
  quality choice on pdfium's side (emboldening or a heavier face), not a
  rule to port.
  One loose end from that sweep: Droid Sans Fallback is not rejected by the
  loader.  It is registered (the scan reports family Droid Sans Fallback)
  and it resolves glyph ids in layout, but its cmap carries no Latin at all
  (U+0041 is absent), so a directory holding only it renders a Latin fixture
  correctly empty - which is what the earlier note misread as a load
  failure.  For the Japanese run it is not selected either: the CJK scorer
  wants a Japanese family for a Japanese request, and a Chinese-classified
  face is passed over with nothing drawn in its place.  That is a fallback
  gap, not a load failure, and it needs a decision (draw with whatever face
  covers the code points, or keep refusing) before any code changes.
  That decision is now settled by the render: the HonMincho-M run
  ("オンラインガイドのプリント", non-embedded) *is* drawn - our region matches
  the reference's glyph positions - but the substitute is a much lighter
  face (ink coverage 0.137 vs 0.211, region MAE 0.0428, ~0.0005 of the
  page).  pdfium's GetJapanesePreference matches "Mincho" as a substring
  (fx_linux_impl.cpp:64-77) and then falls to its folder scan, which finds a
  system CJK face; Torcular prefers the bundled AR PL UMing Light when no
  JP Mincho is installed, and TORCULAR_SYSTEM_FONTS=1 changes nothing
  because the candidate list decides before the directory.  Matching the
  reference here would mean copying a fontconfig-dependent tie-break, so it
  is recorded rather than fitted.
  The near-white field is located: it is **tiling pattern 215**, a BBox
  8x8 cell with /XStep 8 under /Matrix [.96001 0 0 .96001 0 -.06], so the
  step is 7.68 px.  The cell paints an 8x8 one-bit /ImageMask (Im7, CCITT
  K=-1) under /GS2 in a CMYK fill, i.e. a stencil resampled at 0.96 - a
  ratio where one output pixel covers 1.04 source bits, so the sampling
  threshold turns tiny weight differences into whole on/off flips.  That
  region measures 0.199 locally, but it is only 1.5% of the page: emptying
  the pattern stream drops the page from 0.0158 to 0.0127 and the region
  to 0.0002.  The other 0.0127 was text, and it is fixed: the page's 35
  embedded Type1C subsets were being painted as outlines because a bare CFF
  has no sfnt tables for skrifa to open, so no text gamma applied; routing
  them through FreeType (render_face + cff_glyph_index, FT_LOAD_NO_HINTING)
  took the page from 0.0132 to 0.0054 against pdfium and 0.0132 to 0.0055
  against the golden.  The tell was that the ink gap closed with resolution
  (1.5% at 72 dpi, 0.4% at 288, 0.1% at 400).
  The stencil is a separate story and it now reproduces in 64x64 px:
  tools/pdfium-tiling-fraction.py builds an 8-unit cell with /XStep 8 under a
  0.96 matrix (7.68 px) and the engines disagree by MAE 0.42 there - the same
  phenomenon in seconds instead of a whole page.  Careful with the numbers
  here: the 0.199 that this page used to show in the pattern region is 0.1428
  on the current engine, and flipping interpolate for image masks is a no-op
  on both the page and the fixture (A/B renders identical), so that flag does
  not reach the cell's mask at all.  Reading the source rules out two
  candidates: DrawPatternBitmap stretches the cell into the ceil-sized bitmap
  with MatchRect (cpdf_rendertiling.cpp:39-90), which is what we do, and each
  tile is placed at the rounded position of the fractional origin (:225-233),
  which is also what we do.  What differs is inside the cell, and tracing bForceHalftone settles what it
  is: the flag only sets FXDIB_ResampleOptions::bHalftone
  (cpdf_imagerenderer.cpp:130-132), which makes HasAnyOptions() true
  (fx_dib.cpp:50-52) so the device takes the stretch path instead of a plain
  copy, and stops the huge-image bilinear promotion (:442-445).  There is no
  halftone sampler: a 1bpp source is Expand1BppRow()-ed to 8bpp and stretched
  with the same one-or-two-tap weighted kernel as any other image
  (cstretchengine.cpp:421-441 - "1bpp sources take the k8BppTo8Bpp arm, on the
  row Expand1BppRow() produces").  So at the cell's 8-to-8.33 magnification the
  reference averages two taps per axis, while our image path samples nearest
  (interpolate=false), which is why its 2-row band comes out 3 px and ours 6.
  A vector cell (two rects instead of the stencil) reproduces the same defect
  (MAE 0.239), so it is not the image path at all: our cell content comes out
  scaled ~1.25 where the reference uses 0.96 (a 4 px band becomes 5) and sits
  one row lower.  The suspect is the cell transform: the tiling arm builds
  cell_transform from the page->device matrix and hands it to
  draw_ops_sub_canvas, which also carries the viewport, so the page transform
  is applied twice - visible only when the pattern matrix is not the identity.
  Next step: pass a page-space cell matrix (pattern * translate * scale) to the
  sub-canvas and let it apply the viewport once.
  Before that transform is touched, one larger cause fell out of the cell
  dump: the cell ops never contained the outer fill (a 64x64 fixture and the
  corpus page both report `cell_ops = 1`, a Clip(BBox) around the 8x8
  stencil), and the stencil itself was never decoded.  `CCITTFaxDecode` was
  filed as a terminal filter with no decoder, so the 17 compressed bytes went
  to the 1-bit reader as pixel rows - a solid peach block instead of the
  lattice.  pdfium's fax module, libtiff and MuPDF all decode the same 8 rows
  from those bytes (checked by rendering an 8x8 page holding only object 212
  through `pdfium-dump`: `####.... / .####... / ..#..#.. / .#....#. /
  #....### / .....### / ....#.#. / ...#...#`).  With `ImageFilter::Ccitt`
  (vendored `fax`) the page goes 0.00544 -> 0.00505 against pdfium and the
  pattern region 0.113 -> 0.090 (0.120 -> 0.093 against the golden), so the
  tile stretch above is still open on top of the decode.
  The placement question is now settled by measurement.  At 576 dpi on the
  64x64 fixture the reference's tile origins are 23, 85, 147, 209, ... - a
  constant 62 px stride, while ours are 23, 84, 146, 207, ... -
  round(61.44 * k).  62 is ceil(7.68 * 8), i.e. the release pdfium (and the
  golden, whose 72 dpi period is exactly 8 px) steps each aligned cell by
  the cell width **rounded up**, so every cell sits a further
  0.56 px from the pattern origin.  Emulating that rule in the tiling loop
  takes the fixture from MAE 0.103 to 0.0234 (origins then match exactly),
  so the drift is the whole of that difference - and it is a reference
  defect, not ours: the checked-in pdfium branch replaced the stepping with
  `FXSYS_roundf(original + left_offset)` per cell
  (cpdf_rendertiling.cpp:187-235, "every cell is placed at its own
  position ... the tiling drifted, by an amount that changed with every
  zoom"), and ISO 32000-1 8.7.3.1 replicates at multiples of /XStep.  We
  keep the exact position; `cpu::tests::a_fractional_step_places_every_tile_at_its_own_origin`
  pins it (0, 8, 15, 23 rather than 0, 8, 16, 24).  The 0.0234 that remains
  under the stepped rule is the cell's 8-to-8.33 stretch, not placement.
* **pdfium-version difference.** `gradient_many_stops` 0.3607 live vs 0.0006
  golden: the checked-in golden and pdf.js agree with our exact
  per-pixel stitching-function evaluation, the current pdfium binary does
  not (it table-samples).  `xfermodes2` joins it for a different reason: its
  ColorDodge/ColorBurn swatches differ between the golden and this pdfium
  build, and we follow the golden (see the soft-mask entry).
* **Function-based (Type 1) shading is closed.**  The pixmap is bottom-up
  and its rows follow the sign of the shading /Matrix composed with the
  pattern matrix, not the content CTM (`2_shading_type1` 0.0091 -> 0.0003,
  `2_shading_type1_sc_` 0.0046 -> 0.0002).  What remains on
  `2_shading_type_6_001` (0.0014) is eight cells where the reference's
  full-cover rasteriser and our span walk disagree by one pixel.
* **Line/PolyLine/Polygon paint nothing without /AP, by design here.** The
  reference build builds their appearance (cpdf_appearancegenerator.cpp:
  93-97) but never paints it: a Square in the same file draws, these three
  do not, with the /Rect matching their own geometry or padded
  (`tools/pdfium-annot-shapes.py` reproduces it).  A stored /AP on the same
  annotation still draws.  We match the behaviour, so these subtypes paint
  only from a stored form.

* **FreeText, plain boxes only.** Ported, matching the reference build
  behaviourally: /DA font (page resources, AcroForm /DR, then a synthesised
  Helvetica), the /C background, every /BS border style (solid ring, dash,
  beveled and inset shades, underline) painted in the **/DA colour** and
  skipped when /DA names none, /Contents collapsed to **one unwrapped line**
  in the text plate (/Rect deflated by twice the border width), /Q
  alignment, a vertically **centred** block and the auto-size ladder for a
  /DA size of 0.  The source's CR splitting
  (cpdf_richtextparser.cpp:1173-1195) and word wrap
  (cpdf_richtextlayout.cpp:837-870) and its kTop default are *not* what the
  reference paints; `tools/pdfium-annot-freetext.py` is the fixture set that
  pins the observed behaviour.  `/RC` is now selected when present
  (cpdf_richtextparser.cpp:1322 CPDF_RichTextParser::FromAnnotation) and its
  `<p>`/`<br>` breaks and XML entities are kept, each paragraph drawing as
  its own `/DA` line.  Callouts are ported: `/IT FreeTextCallout` with a
  4/6-number `/CL` draws the leader (extended by half the border into the
  box), every `/LE` ending (open/closed arrows and their reversed forms,
  circle, square, diamond, butt, slash) and the box as one fill/stroke
  rectangle, matching AppendCalloutEnvelope.  Styled /RC runs now carry
  font-size (pt/px/em), color (#rgb/#rrggbb/rgb()) and underline, each run
  drawn with its own Tf/Tm/Tj and the underline stroked after ET.  The
  annotation /DS default style seeds the run cascade (the font shorthand
  `font: bold Times 20pt` included), and the RC body/span declarations
  override it.  The plain /Contents path takes /DS size, colour and face
  (added to the resources as DS0) and every paragraph property: each
  /Contents line is its own paragraph, so text-indent applies to each and
  margins collapse between them.
  Paragraph properties from /DS, <body>, <p> or any span reach
  the paragraph: every /RC body goes through the rich layout even without
  style deltas (the legacy one-line path is only for /Contents); text-align
  (left/center/right/justify; justify widens every
  space on a line that broke by width and leaves a segment's last line
  natural), margin-* (top/bottom collapse to the larger one), text-indent
  (first line only) and line-height (the line box, not the ascent).  A /DA
  (and /DS) size of 0 searches the 144→4 pt CPVT ladder for a document with
  no run size/script override, measuring each run with its own face (mixed
  families stay on the ladder); the block is placed by the /EMBD_Metadata
  VerticalAlignment value
  (0 top, 1 middle, 2 bottom; absent means top), <p dir="rtl"> forces the
  bidi base level, an empty line keeps the box of the style in force at its
  hard break, and a recorded /EMBD_Metadata Rotation turns the box about the
  centre of UnrotatedRect.  Wrapped
  lines keep their trailing spaces (the reference's RunsFor does); ink width,
  centring and right alignment ignore them, and justification widens the
  break space as well.  Rich
  paragraphs wrap at UAX #14 break opportunities: the class table of every
  BMP codepoint and the 38x38 pair table are generated from the pinned
  pdfium (core/fxcrt/fx_ucddata.inc, core/fxcrt/fx_linebreak.cpp) by
  tools/gen-rich-break-tables.py, and rich_break.rs ports
  BreakOpportunities' LB7/LB8/LB9/LB18 context rules
  (cpdf_richtextlayout.cpp:231-291).  A line keeps the furthest opportunity
  whose ink fits, so Latin breaks after spaces and hyphens, ideographs
  break between each other, and CJK closing/opening punctuation stays on
  its side of the break; only a word wider than the plate falls back to a
  grapheme boundary.  Trailing spaces do not count towards the plate width
  (Acrobat measures and centres without them), and NBSP breaks like a space
  because the reference IsSpace says so.  Per-run font-family resolves through
  the same substitution search as /DA (generic sans/serif/mono map to
  Helvetica/Times/Courier), and font-weight/font-style become the standard
  base-font suffixes (-Bold/-Italic/-BoldItalic); each face is added to the
  appearance resources under its own alias.  vertical-align super/sub uses
  the reference's 0.66 size scale, +0.31 / -0.15 parent-size rise,
  letter-spacing is emitted as Tc and included in the run advance, and
  xfa-font-horizontal-scale is emitted as Tz with the advance and ink width
  scaled by it.  Each
  visual line is then reordered by unicode_bidi's UAX#9 levels (character
  runs at each level are reversed, styles travel with their characters);
  glyph shaping is still the font pipeline's job.  Any HarfBuzz shaping backend is gated behind
  the optional `harfbuzz` feature (off by default); the backend lives in the
  separate `torcular-harfbuzz` crate because the content crate forbids unsafe
  code, and the wasm build stays pure Rust.  Appearance text is encoded
  through the face: a composite /DA font (Type0/Identity-H, the usual
  embedded font) is written as hex codes, because a literal string would be
  read as one-byte codes and paint notdef; a simple font keeps the literal
  form.  Combo/list option rows go through the same helper.  Widget
  appearance generation reads /V, not /RV: /RV only feeds the reference's
  rich-text JSON API.
  `tools/rtl-freetext-oracle.py` and `tools/mixed-rtl-oracle.py` build
  Hebrew /RC fixtures, delete the fitz /AP, and put the /DA face in AcroForm
  /DR because the reference font map resolves it there (a page-resource-only
  face falls back to a standard face and a non-Latin run paints nothing).
  When the fork-built tools/oracle/pdfium-dump-fork is present they use it:
  RTL FreeText MAE 0.000030, mixed direction MAE 0.001127.  The prebuilt
  upstream oracle cannot judge /RC; the scripts still skip when only it is
  installed.
* **Annotations without /`AP`, remaining subtypes.** Square, Circle, Ink,
  the four markup kinds and plain FreeText are generated now; Line,
  PolyLine and Polygon stay blank because the reference does (above), and
  the widget appearances (check box, radio, push button, text field, combo
  and list) are generated in the form-filler's geometry without a stored
  form.  Every other `pdfium/annots` fixture
  is at the AA floor.
  The two corpus pages that used to be blamed here are not this at all:
  `calcorderindex_test` 0.0070 and `widget_javascript` 0.0052 both carry
  /APs for every field, and their text is set in non-embedded SimSun and
  Helvetica, so they sit in the font-substitution spread (golden and live
  pdfium differ by more than we do).
* **Type3 text with a pattern fill: a pdfium gap we do not copy.**
  `bug_743` 0.0239.  The page fills a Type3 glyph with a `PatternType 2`
  axial gradient.  pdfium paints nothing: `ProcessType3Text` reduces the text
  fill colour to an ARGB (`SetFillColor`, cpdf_renderstatus.cpp:994-996,
  1081-1090) and `GetFillArgbForType3` returns 0 for a pattern, because
  `GetFillColorRef()` has no solid colour to report (:524-533).  ISO 32000-1
  9.6.5 paints the glyph description in the graphics state in force, and
  8.6.8 lets that fill colour be a pattern; pdf.js does exactly that (it
  paints the gradient, and differs from pdfium by 0.0238 on this page).  We
  follow the   standard and keep the page in "differ from both": copying
  pdfium here would mean silently dropping gradient text, so the row stays
  red on purpose.  A CharProc that sets its own colour still paints, which is
  what `type3_charproc_paints_with_its_own_colour` pins.
  The glyph's gradient was also in the wrong place until the anchor fix: the
  pattern was composed with the CharProc's own stream CTM, which is glyph
  space (FontMatrix x size), so a 128-unit axis shrank into 6 px of the
  glyph and the fill came out flat magenta.  ISO 32000-1 8.7.3.1 anchors a
  pattern to the coordinate system of the content stream that *names* it,
  which here is the page, so the same gradient must look identical at 12 pt
  and at 36 pt.  `fill_pattern_ctm` now records that CTM at `scn` and the
  Cell/CharProc inherits it; the page matches mutool (MAE 0.00047) and
  `a_type3_charproc_inherits_a_pattern_fill` compares the two sizes.
* **A missing glyph: .notdef for a simple font, nothing for a CID one.**
  ISO 32000-1 9.6.6 routes a *simple* font's unknown code to its .notdef
  glyph, so `outline_to` now falls back to glyph 0 and the character shows as
  the face's box (a 1.9 KB subset of Droid Sans Fallback in the crate's
  test data pins it: 10 segments with two closed contours for the box, and
  19 for U+65E5 when /ToUnicode maps the code to a glyph the face has).  A
  composite font has no such rule: a Type0/Identity-H font whose /ToUnicode
  maps to U+E000 draws 0
  ink px in pdfium, and we now do the same - painting the box there cost
  0.0336 MAE against the oracle.  TORCULAR_NOTDEF=1 asks for the mark in the
  composite case as well, for products that would rather show a symbol than
  drop the character.
* **Tiling pattern cells: verified, edge AA only.** With the ink mask dilated
  by two pixels the *interior* difference of `2_color_tiling` (0.0035) and
  `2_uncolor_tiling` (0.0041) is exactly 0, and per-tile centroids agree to
  within 0.1 px: the cell content is placed and scaled correctly, cells are
  blitted at rounded integer positions like `CPDF_RenderTiling::Draw`, and
  the remaining difference is per-edge coverage (mean 1.9 levels) on the
  Dingbats glyphs and the circle contours.  Do not look for a phase error
  here: a synthetic cell (solid rectangle, antialiased circle, Helvetica at
  25.6pt) reproduces the reference bit for bit.
* **Corrupt-file recovery: `1m_diff_lsjdf` / `1m_same_xxxx`.** The two
  fixtures differ by one CRLF inside the garbage region (`/Resources 57a
  ((` versus `/Resources 57a \r\n((`), and the engines answer differently:
  pdfium keeps the *first* body (lsjdf) when the pair is split by a line
  break and the *second* (XXXX) when it is not, while pdf.js finds the
  later `8 0 obj` in both.  Our scanner treats an unterminated `(` as
  damage and keeps scanning (the `an_unterminated_string_does_not_hide_...`
  test), so we match pdfium on `1m_same_xxxx` (0.0001) and pdf.js on
  `1m_diff_lsjdf` (0.0105).  Porting pdfium's answer needs its nested
  strict parse of the enclosing object, which decides where the scan
  resumes; that trades one page for the other, so it is not done.
* **Soft masks are per page object (`xfermodes2`, `xfermodes3`).**  The
  mask used to cover a span of the graphics state; both references apply it
  to one page object at a time — pdfium buffers the object, multiplies its
  alpha by the mask and composites it (`cpdf_renderstatus.cpp:773-804`),
  and pdf.js wraps a form's whole operator list in beginGroup/endGroup
  (`evaluator.js:567-582`).  A mark now carries the mask on its own op and a
  form lifts the mask for its content and attaches it to the form's frame.
  The composite stays Normal for a mark (its blend applies inside the
  buffer); a form object composites with the blend in force at `Do`.
  xfermodes2 0.0071 -> 0.0062 -> 0.0059, xfermodes3 0.0058 -> 0.0047 ->
  0.0045, xfermodes 0.0027 -> 0.0014.
  What was left on xfermodes2 was the Luminosity swatch, and it was not the
  mask placement: its two pattern cells (solid green and magenta behind
  alpha ramps) blend to a colour whose red goes negative, and our backend
  clipped that channel by clamping it to zero instead of by the
  luminance-preserving scale.  The fault was in the vendored tiny-skia:
  `clip_color` gated the low clip on `mx >= 0` where Skia gates
  it on `mn >= 0` (`SkRasterPipeline_opts.h:2313`), so the clip never ran
  and only a trailing `max(0)` remained.  With `mn` the swatch matches the golden
  to the level.  What is left of the page is not ours: the
  ColorDodge/ColorBurn row is where the live pdfium build and the
  checked-in golden disagree outright (0.060 page MAE in that band, and we
  follow the golden to 0.0012), plus the label text's AA.
  xfermodes3's residual is pdfium's own gap, not ours: every swatch there
  fills a tiling pattern under `/ca 0.502`, and pdfium composites the
  tiled screen with `alpha=1.0` and Normal whatever the state says
  (`CompositeDIBitmap(..., 1.0f, kNormal)`, cpdf_renderstatus.cpp:1304-1306)
  after rendering the cell in a fresh context that inherits no states
  (`DrawPatternBitmap`, cpdf_rendertiling.cpp:39-80 and 196-205).  pdf.js
  applies the constant alpha and so do we: on a 4x4 crop of the blob the
  pixel is 218/211/211 in pdfium, 236/233/233 in pdf.js and 236/233/233 in
  ours.  The page's 0.0045 against pdfium is that alpha, and the two
  references disagree with each other by 0.0032 on it.  Pinned by
  `a_tiling_pattern_fill_keeps_the_constant_alpha`, which fails if the op is
  ever forced back to 1.0 to match the reference.
* **Resources are scoped per content stream, never merged (`xfermodes`,
  annotation appearances).**  ISO 32000-1 7.8.3: a content stream resolves
  names in its own resource dictionary; a form with `/Resources` uses that
  dictionary alone, and a form without one uses the dictionary of the stream
  that invoked it.  pdfium keeps exactly one dictionary per form
  (`CPDF_Form::ChooseResourcesDict`, cpdf_form.cpp:32-40;
  `RebindFormStream` replaces, :335-338) and hands a nested form the
  caller's dictionary as its fallback (:82).  The interpreter used to merge
  the caller's maps name by name, so an outer `/X0` image shadowed an inner
  form's `/X0` form: the page image painted and the form never ran
  (`a_form_with_its_own_resources_shadows_the_callers_image`).  A separate
  name -> is-an-image map was a second source of truth, and the two form
  entry points each pushed it while popping once, so a returned form's
  classification outranked the page and `xfermodes` painted swatch rows
  blank (0.0286 MAE; `a_form_scope_does_not_outlive_the_form`).  Both are
  gone: `resource_scopes` is a stack of complete `ResourceMaps`, pushed once
  per form (its own dictionary or the caller's), with lookups reading only
  the top entry.  Tiling cells, soft-mask forms and annotation appearances
  push the same way; a Type3 CharProc uses the page's resources plus the
  font's `/Font` (pdfium `GlyphsUseContentResources`,
  cpdf_type3font.cpp:157-160).  The 829-page pdfium corpus is pixel-identical
  before and after the switch (636/188/2/3, mean 0.00096), because no
  fixture relied on the merge.  pdfium's extra leniency is deliberately not
  copied: when a form's dictionary lacks a category it falls back to the
  page's sub-dictionary (`ChooseResourcesOfType`, cpdf_form.cpp:45-59), so a
  form with `/Resources <<>>` paints a page image; ISO 32000-1 7.8.3 requires
  the form's dictionary to list every resource it uses and pdf.js paints
  nothing, so we paint nothing too (probe: ours and pdf.js white, pdfium
  red; `a_form_resource_dictionary_is_authoritative`).  A Type3 CharProc
  runs in the font's own /Resources when the font has them, else in the
  caller's (`loadType3Data` passes `dict.get("Resources") || resources`,
  pdf.worker.mjs; ISO 32000-1 7.8.3).  pdfium paints no CharProc image out of
  the font dictionary, so that one probe is blue in pdf.js and blank in
  pdfium; we paint it (a_type3_charproc_reads_its_font_resources).  A
  CharProc image is often a black bitmap under a text-shaped /SMask (the
  Matplotlib figure 2501.18096v1 draws its labels that way).  A sheared one
  is composited in a device-space layer with DestinationIn, the way pdf.js
  masks on an offscreen canvas.  Masking was not the visible problem: the
  rotated-image sub-pixel snap measured the UNIT square (one source pixel)
  instead of the pixel rectangle, so an image larger than one device pixel
  per source pixel always looked sub-pixel and was inflated by the
  reciprocal - the 67x67 icon drawn 12.65 px wide came out 67 px wide and
  covered the plot bar behind it.  Measuring the pixel rectangle fixes the
  size: 2501.18096v1 goes 0.00190 -> 0.00031 against pdfium (better than
  before the Type3 scope change), and ER2003PT1Dori, the long-standing
  0.1388 outlier at 72 dpi, is the same bug on its rotated images and falls
  to 0.0137 - near the 0.0106 two-engine floor.  Pinned by
  a_rotated_image_keeps_its_device_size.
  A soft-mask form without /Resources does take the page's (pdfium LoadSMask,
  cpdf_renderstatus.cpp:1509-1511; a_soft_mask_form_falls_back_to_the_page_resources).
* **A cmap-less TrueType subset draws boxes without a name fallback.**
  Three test-corpus pages (KernelRecipes_Perf_Events, the Data Quality guide
  and paiva) are Keynote exports whose ArialMT subset has a /MacRomanEncoding,
  no cmap and a post table FreeType reads.  The code then has no glyph: the
  charmap lookup fails and every glyph became a layout box, which read as
  "text AA" at 0.0130-0.0177 against pdfium.  Matching the encoded
  character's Unicode against the post names (pdfium resolves the encoding's
  glyph name, cpdf_truetypefont.cpp:60-113) drops those pages to 0.00003 /
  0.00008 / 0.00006.  The 829-page pdfium corpus has no such font and is
  unchanged.
* **A masked Multiply group over an image backdrop (Gartner page 1).**
  The slide paints a full-page JPEG, then a form whose /Group is
  non-isolated, entered with /BM /Multiply and /ca 0.58, whose content is a
  fill of the same dark blue under a luminosity gradient mask.  At 72 dpi
  all three references agree on the left band (pdfium 0,4,14; pdf.js 0,5,15;
  MuPDF 0,1,10) while we used to give 0,27,60 (0.0232 on that band alone).

  The mask was not the problem: our mask bitmap is the right gradient
  (252..8 across the page).  With /ca forced to 1.0 the references give
  backdrop x fill (0,1,8 - a multiply of the image by the fill), while we
  gave the fill itself (0,40,85): the group's blend belongs on the group's
  composite, not on its marks.

  Fixed by applying the group's blend at `Do` and starting every group's
  content at Normal (pdfium SetGraphicStates copies the /BM onto the form
  object, cpdf_streamcontentparser.cpp:628; cpdf_renderstatus.cpp:680,804
  composites with it; the content state is reset at
  cpdf_contentparser.cpp:129-133).  Page 1 drops 0.0232 -> 0.0001 and the
  test-corpus mean goes 0.00096 -> 0.00081.

* **A page or form group /CS is not a blend space here.**  125944523.pdf
  carries `/Group << /CS /DeviceCMYK /S /Transparency >>` on the page and on
  two nested forms.  Rewriting the page group's `/CS` to `/DeviceRGB` or
  null leaves pdfium and pdf.js pixel-identical and moves MuPDF by a few
  levels, so neither oracle composites in the group's colour space: pdfium
  reads a group `/CS` only to convert a soft mask's `/BC`
  (cpdf_renderstatus.cpp:1617-1622).  Implementing it would be spec work
  with no oracle behind it and would desaturate the eight `/DeviceGray`
  group pages that currently match pdfium.  The one-component case is now
  implemented for isolated groups (docs/notes/group-colour-space.md): the
  group buffer is greyed with Rec.709 luma, pdf.js's rule, and a
  /DeviceCMYK group is recorded as two ink passes and combined in CMYK
  (11.3.4/11.3.5.3), which tracks MuPDF within four levels where pdfium
  and pdf.js ignore the group entirely.  Neither corpus moves because
  their isolated grey groups carry no colour and neither has an isolated
  DeviceCMYK group.  A page's own /Group /CS applies too: the page group is
  always isolated, so a grey page group greys the finished page (annotations
  included) and a CMYK one records the page content twice, leaving the
  annotation appearances in the device space.

  The page did have a real defect: our CMYK image path forced pdfium's
  Darken hint (cpdf_imagerenderer.cpp:177-184) whenever a DeviceCMYK image
  had unit alpha and a Normal blend, but pdfium's device paints such an
  image with its own blend.  The white logo over the cover's text went
  (0,0,255) instead of (255,255,255).  Dropping the emulation takes the
  page from 0.00195 to 0.00061 and `guidelines_a4E.pdf` from 0.00096 to
  0.00033, with no other page moving on either corpus; see
  `docs/notes/auto-raster2.md` R12.

* **A group's blend applies at its composite, whatever /I says.**
  group_xobject.pdf is the case that used to pin the opposite rule: a
  `/BM /Screen` form over white paints its own colour at /ca 0.75
  (64,255,255).  That is not "the blend stayed inside the group"; it is
  "Screen against transparent is the source colour" - the page raster is a
  transparent isolated group, and the paper is only materialised at the
  end.  The same page with a white rectangle painted underneath paints
  white, because then the blend has a backdrop to work with.  Measured
  against live pdfium, pdf.js and MuPDF: bare paper gives 64,255,255 and a
  painted white backdrop gives 255,255,255 in all three.  xfermodes2/3
  (isolated groups) and the knockout pages are unchanged.

  The page raster therefore starts transparent and `render`/`render_tile`
  flatten it onto white (ISO 32000-1 11.4.7: the page is an isolated
  group).  Across the 829-page pdfium corpus the largest change is
  group_xobject 0.00042 -> 0.00001; the largest regression is +0.00004.
* **CJK widget punctuation.** tools/pdfium-widget-cases.py's CJK field
  wraps like the reference line for line, but the reference resolves some
  full-width punctuation (：（）) through a fallback face in this build, so
  its line ascent and those glyphs differ from the embedded font's.  We draw
  every character with the embedded font; compare the breaks, not the pixels.
* **Small residuals.** `2_uncolor_tiling` 0.0041 and `2_color_tiling`
  0.0035 are close to pdfium while pdf.js differs by 0.13-0.18 (pdf.js is
  the outlier); `1m_diff_lsjdf` 0.0106 matches pdf.js to 0.0025;
  `9_shapes` 0.0005, `1_matrix` 0.0005 and the tcpdf examples at
  0.002-0.008 are sub-percent edge differences.


## 2026-11-27 dependency audit

See `docs/notes/dependency-parity.md`.  A three-way comparison (us,
checked-in golden, live pdfium-dump) shows that the earlier font-substitution
figures were measured against stale goldens: `ch_1` is 0.00093 against live
pdfium (not 0.0968), and the TCPDF examples are 0.004-0.005 against live while
their goldens are ~0.08 away from both engines.  Bundling FreeType 2.14.3 made
example_017/027/050 and 3bigpreview worse than the system 2.14.2; the
freetype-sys version was not changed.  The real residuals are tiny-skia path
AA (`1m_diff_lsjdf` 0.0105), bilinear image resampling
(`3_interpolate_image` 0.0091) and tiling stencil sampling
(`3bigpreview` 0.0075).  `gradient_many_stops` is an oracle split: our
output matches its golden (us-golden 0.0006) while live pdfium differs from
both (0.36).
