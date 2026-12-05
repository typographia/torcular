
# A group's /CS: what it does, who implements it, what Torcular would need

This note is behind AGENTS.md's rule that a group's /CS applies only to
isolated groups, and records the scope of implementing it.  It exists because
125944523.pdf was first blamed on a missing CMYK page group; that page's /CS
turns out to be non-isolated, and the real defect there was the CMYK Darken
emulation (auto-raster2.md R12).

## The rule

A transparency group dictionary may carry /CS, the colour space in which the
group's elements blend (ISO 32000-1 11.4.7, ISO 32000-2 11.3.4).  Subtractive
spaces are complemented before the blend function and complemented back after
it; 11.3.5.3 gives the nonseparable modes their C, M, Y as complemented R, G,
B.  The entry belongs to isolated groups: a non-isolated group blends in its
parent's space and its /CS is ignored (ISO 32000-2 Table 145, as read by
hayro's patch; pdf.js applies its gray case there anyway).

The page is a group of its own and it is isolated: its backdrop is the paper,
not an enclosing group, so its /CS applies whatever /I says.  pdfium marks a
page's transparency isolated unconditionally (cpdf_page.cpp:63) and MuPDF greys
a page under /CS /DeviceGray with no /I at all (measured: blue in, (69,69,69)
out).  A form group needs /I true for the same effect.

## What the renderers do

Probe: a 200x100 page painted red, a 100x100 form XObject group over it whose
content paints one full-coverage mark; the pixel inside the group is sampled at
72 dpi.

| group | pdfium | MuPDF | pdf.js | Torcular |
|---|---|---|---|---|
| /I true /CS /DeviceGray, blue fill | (0,0,255) | (69,69,69) | (18,18,18) | (18,18,18) |
| /I true /CS /DeviceRGB, blue fill | (0,0,255) | (0,0,255) | (0,0,255) | (0,0,255) |
| /CS /DeviceGray (non-isolated), blue fill | (0,0,255) | (0,0,255) | (18,18,18) | (0,0,255) |
| /I true /CS /DeviceCMYK, magenta fill | (237,2,140) | (236,0,140) | (251,49,153) | (237,2,140) |

* pdfium ignores /CS everywhere.  CPDF_PageObjectHolder::LoadTransparencyInfo
  reads only /S and /I (cpdf_pageobjectholder.cpp:444-460), and the one reader
  of a group's /CS is GetBackgroundColor, for a soft mask's /BC
  (cpdf_renderstatus.cpp:1617-1640).
* pdf.js honours the one-component case (groupOptions.isGray, evaluator.js:531-546)
  by converting the finished group canvas with the CSS grayscale(1) filter,
  i.e. Rec.709 luma 0.2126/0.7152/0.0722 (canvas.js:3816-3845, issue 7998).
  It does so for non-isolated groups too, which the table says to ignore.
* MuPDF honours isolated groups with a conversion of its own (blue -> 69).
* Rewriting a page group's /CS to /DeviceRGB or null leaves pdfium and pdf.js
  pixel-identical on the corpus file that started this, so neither oracle
  composites in the group space there.

Corpus population (973 files scanned): /CS is common.  133 files of the
829-page pdfium corpus use /DeviceRGB (a no-op) and 8 use /DeviceGray; the test
corpus adds isolated /DeviceGray groups (823779531-Gartner-Reprint-MDM.pdf,
Hype_Cycle_for_ERP__811154_ndx.pdf).  Non-isolated /CS groups are the majority
in print artwork, and those are the ones the table says to ignore.

## How PdfCraft does it (a design template, not a rule source)

PdfCraft's vendored hayro is patched for exactly this: cmyk_group.rs (100
lines) in hayro-interpret, plus InkState / ink_pass / draw_isolated_cmyk_group
(about 150 lines) in hayro/src/renderer.rs, plus Color::ink_tints() and
cmyk_to_srgb8.

It engages only for an ISOLATED, NON-KNOCKOUT form group whose /CS is
/DeviceCMYK, and it declines (drawing the group the old way) when an element
has no CMYK tints - an RGB colour, an image, a pattern - when the group is
nested inside another CMYK pass, inside a knockout erase pass, when reading
colours are on, or above 2^24 device pixels.

The trick avoids a four-channel compositor: the group's contents are
interpreted TWICE into two RGB canvases - one painting the complement of C, M,
Y as R, G, B, one painting the complement of K as grey - so the ordinary RGB
blend functions compute 11.3.4's subtractive blend 1 - B(1 - cb, 1 - cs).  The
two passes' premultiplied pixels are un-premultiplied, complemented and
combined into CMYK tints, converted to sRGB, re-premultiplied by the CMY pass's
alpha, and painted into the group's layer, which composites with the group's
opacity, soft mask and blend mode as before.  It is cited against the standard
sections, not against another renderer, which is what makes it usable: PdfCraft
itself is not a rule source.

## What Torcular would need

The blocker is architectural, not the blend math: torcular-content resolves
every colour to RGBA when it builds the display list, so at raster time the
CMYK components are gone (cmyk::to_rgb_f32 is many-to-one and cannot be
inverted).  Two ways out:

1. Carry ink tints per op.  When the interpreter is inside a group whose /CS
   is a non-RGB space, record the device CMYK/Gray components on each painting
   op; the rasteriser then renders the group buffer in the group space.  That
   is a proper four-channel compositor: 16 blend modes x 4 components x alpha,
   plus images and shadings converted into the space.
2. Two ink passes, like hayro.  Re-run the group's content twice with the
   interpreter in a tint mode and combine the two RGBA buffers.  Cheaper
   rasteriser work, but it needs a second display list per such group and a new
   op to combine them, and every non-solid paint (image, shading, pattern) has
   to decline or be tint-encoded.

Stage the work by colour space:

* DeviceGray first (implemented, see Status).  A gray group is the
  same buffer with all components forced equal, so stage 1 is "paint
  the group content in grey, composite the grey result" (pdf.js does
  exactly this to the finished canvas).  MuPDF disagrees on the
  coefficients, so the choice is deliberate: Rec.709 luma, pdf.js's,
  with MuPDF's values registered as the other reference gap.
* DeviceCMYK second (implemented, see Status).  Only the hayro two-pass (or option 1) reproduces
  11.3.4/11.3.5.3 for blend modes.  Without a CMYK group, magenta under black
  with /Difference comes out magenta instead of green - the case PdfCraft's
  test pins.

## Gate

pdfium cannot be the oracle for this feature: it ignores /CS, so a conforming
page deliberately diverges from it.  The gate has to be a synthetic set of
groups with the expected tint worked out from the standard (PdfCraft's
isolated_cmyk_groups.rs is a good model), plus pdf.js for the gray case.  The
829-page pdfium corpus stays as a must-not-move check for everything outside
such groups, and a page that does move gets a known-differences entry naming
pdfium's gap.

## Grayscale coefficients

Measured on a 100x100 page whose content paints one solid colour inside an
isolated /CS /DeviceGray group, and - for the luminosity column - as the /G
form of a /SMask /S /Luminosity (a black square over white, so the grey level
is 255 * (1 - luma)):

| colour | pdfium group | pdf.js group | Torcular group | MuPDF group | pdfium mask | Torcular mask |
|---|---|---|---|---|---|---|
| red (1,0,0) | 255,0,0 (ignored) | 54 | 54 | 129 | 179 | 179 |
| green (0,1,0) | 0,255,0 (ignored) | 182 | 182 | 220 | 105 | 105 |
| blue (0,0,1) | 0,0,255 (ignored) | 18 | 18 | 69 | 227 | 227 |
| (0.5,0.25,0.75) | 128,64,191 (ignored) | 87 | 87 | 95 | 158 | 158 |

* pdf.js applies the CSS grayscale filter to the encoded 8-bit values:
  0.2126 R + 0.7152 G + 0.0722 B + 0.5 (canvas.js:3816-3845).  Our
  gray_premultiplied uses the same weights and rounding, so the group columns
  are identical.
* MuPDF converts in linear light and re-encodes: the measured 129/220/69 are
  sRGB encodes of linear weights 0.2196 / 0.7159 / 0.0590 (its sRGB-to-Gray
  profile), which also reproduces the mixed colour.  A grey group therefore
  comes out much darker in Torcular than in MuPDF - the largest gap of the
  whole feature.
* pdfium has no group-space rule, so the third column is the untouched colour.
  Its grey rule elsewhere is FXRGB2GRAY, (30 R + 59 G + 11 B) / 100 in
  integers (fx_dib.h:210), used for gray rendering and for the luminosity
  mask.  The mask columns show exactly that: red 76 -> 179, green 150 -> 105,
  blue 28 -> 227, and Torcular's luminance_mask reproduces it.

So the two conversions answer different questions: a luminosity mask is an
alpha (pdfium's Rec.601, which we match), and a gray group is a colour space
(pdf.js's Rec.709 on encoded values, which is the only implementation of that
rule - MuPDF's linear-light variant is registered as the reference gap).

## Status

**DeviceGray isolated groups are implemented.**  The content of such a group
is rendered into its buffer as before and the buffer is converted to grey
before it composites (gray_premultiplied, Rec.709 luma, alpha preserved); the
group alpha, blend and soft mask apply afterwards, as for any group.  The flag
comes from /Group /CS when the group is isolated and the space has one
component (parse_color_space(...).components() == 1, so DeviceGray, CalGray and
a one-channel ICCBased all count).

**DeviceCMYK isolated groups are implemented.**  The content is recorded three
times: the normal frame - which keeps the text page's glyphs and is the
fallback - and then two ink passes, one painting the complement of C, M and Y
as R, G and B and one painting the complement of K as grey.  The ordinary RGB
blend functions then compute ISO 32000-1 11.3.4's subtractive blend
1 - B(1 - cb, 1 - cs), and 11.3.5.3's K rule falls out of the grey pass: a
grey blend keeps the backdrop's grey for Hue, Saturation and Color and takes
the source's for Luminosity.  The renderer combines the passes per pixel
(combine_cmyk): un-premultiply, complement back to tints, convert with
the group's /ICCBased profile when /CS is one (otherwise cmyk::to_rgb),
premultiply by the CMY pass's alpha (both passes agree on it)
and composite with the group's alpha and blend.  This is hayro's two-pass
design (PdfCraft patch 70/27), restated against the ISO sections.

An /ICCBased group /CS makes that profile the blend space (ISO 32000-1
11.6.6 Table 147, 8.6.5.5): a mark whose own /ICCBased space is a different
profile is linked image-profile A2B -> PCS -> group-profile B2A before its
tints enter a pass, and an image is linked per sample while decoding.  A
group profile with no B2A table cannot be a destination, so those marks
decline the passes and the group falls back to one frame.  A shading whose
/ICCBased space is a different profile is linked into the group through the
PCS (A2B then B2A) before its stops, background and pixels are complemented;
a shading whose group has no B2A declines the passes and falls back.

Any mark without a CMYK tint - a DeviceRGB or DeviceGray colour, a shading, a
soft mask, a nested grey group, an image whose samples cannot be read as
tints, or a tiling pattern whose cell contains one of those - makes the
passes unusable and the normal frame is emitted instead, so the fallback is
exactly the old rendering.  Three kinds of content are tints rather than
converted samples and join the passes: an 8-bit DeviceCMYK image from a raw
or JPEG stream (the sample's C/M/Y/K are complemented per pass), a tiling
cell whose marks are all CMYK (the cell is content, so it is recorded under
each pass and the two tiled layers combine into the same tints), and a
DeviceCMYK shading - axial/radial stops, a type 1 function texture, or a
type 4-7 mesh (its source components are kept alongside the RGB samples and
complemented when the op is emitted; a mesh writes both buffers in one
rasterisation pass so the two group buffers agree pixel for pixel).  A /SMask is an alpha plane and rides along with the pass
(the base samples still decode as CMYK); an image with /Matte, a /Mask
stencil, a per-image ICC profile, a palette or another filter still declines,
because those paths composite or convert in RGB (an ICCBased group /CS is
different: its profile is applied once when the two passes are combined).  Knockout CMYK groups fall back as well (their elements
composite against the initial backdrop, which the passes cannot represent).

Validation: a 200x100 page with two full-cover marks in an isolated /CS
/DeviceCMYK group, compared against the same tint painted directly (no group,
so no blend) and against MuPDF:

| blend | tint from 11.3.4 / 11.3.5.3 | group | direct | MuPDF |
|---|---|---|---|---|
| Difference | (1, 0, 1, 0) | (0,165,79) | (0,165,79) | (0,166,80) |
| Multiply | (0, 0.5, 1, 0) | (247,147,29) | (247,147,29) | - |
| Hue | (0.645, 0.145, 0.145, 0.3) | (56,131,154) | (56,131,154) | (60,132,154) |
| Luminosity | (0, 0.6949, 0, 0) | (241,115,172) | (241,115,172) | (241,116,172) |
| Color | by hand, tint A=(0,0,1,0.2) B=(1,0.5,0,0.4) | (169,180,200) | - | (169,181,200) |

The Hue and Luminosity tints are the ones PdfCraft's isolated_cmyk_groups.rs
derives by hand from 11.3.5.3; MuPDF agrees within four levels on its own.
pdfium and pdf.js ignore a CMYK group entirely, so they are not used here.

Evidence: a_cmyk_group_records_two_ink_passes (content),
a_cmyk_group_combines_its_ink_passes_in_cmyk (raster), and the probe table.

**The page's own /CS is handled.**  run_page reads the page /Group: a
one-component space wraps the page content in a grey group, and a /DeviceCMYK
page records its content as two ink passes.  The annotation appearances
painted afterwards stay outside the page group and keep the device space -
pdf.js draws annotations on a canvas of their own and MuPDF paints them after
the page group (measured: a blue appearance over a grey page group comes out
(0,0,255) in both, and an appearance with /Difference under a /DeviceCMYK page
comes out at pdfium's RGB (202,29,108)).  An appearance stream's *own* /Group
is honoured like any form's, grey and CMYK alike.

Verified on a 200x200 page with a /CS /DeviceGray page group, a blue page and
a red /Square appearance over the middle (inside / page corner):

| case | pdfium | MuPDF | pdf.js | Torcular |
|---|---|---|---|---|
| appearance, no own group | red / (0,0,255) | red / (69,69,69) | red / (0,0,255) | red / (18,18,18) |
| appearance with its own /CS /DeviceGray | (255,0,0) | (129,129,129) | (255,0,0) | (54,54,54) |
| appearance /Multiply over the page | (0,0,0) | (69,0,0) | (0,0,0) | (18,0,0) |
| appearance painting DeviceCMYK | (237,2,140) | (236,0,139) | (251,49,153) | (237,2,140) |

The appearance is red in every engine while the page outside it takes the
page group's grey, so all four paint it after the group.  Each engine's
/Multiply is consistent with its own grey: Torcular multiplies with 18, MuPDF
with 69, pdfium with the ungrouped blue.  pdfium and pdf.js ignore an
appearance's own /CS; MuPDF and Torcular honour it, with their different grey
coefficients (54 vs 129 for red).  The two extra
interpretations only run when every page mark has a CMYK tint - a page with a
shading, an unsupported image or a DeviceGray or RGB colour skips them and is
drawn as before - so 125944523.pdf, whose page group is /DeviceCMYK but whose
content starts with an image that cannot be read as tints, still falls back
and stays at 0.00061 against pdfium.

Limits: images whose samples are not plain 8-bit DeviceCMYK still fall back
(CCITT output, anything with an ICC profile or a palette), and a shading
in a non-DeviceCMYK space has nothing to complement.  Neither corpus has an isolated DeviceCMYK page or form group, so
neither moves (829-page pdfium gate unchanged at 636/188/2/3, mean 0.00096;
the runs after the tiling-cell, CMYK-image, CMYK-shading and mesh extensions
moved zero pages page-for-page).  A pattern cell that contains one of those
unsupported images or an RGB/grey colour still declines the passes.
