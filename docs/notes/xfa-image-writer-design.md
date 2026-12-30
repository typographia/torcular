# XFA image writer — slice C+ (inline base64 JPEG)

Decision: implement only the writer side of XFA images, plus the minimal
layout data transport needed to produce an Image item.  The required first
slice accepts an inline base64 JPEG in the template's <value><image>.  PNG,
href/network sources and form-packet runtime images are optional hooks rather
than hard exclusions:

- Image bytes and their container format are separate (XfaImageSource +
  XfaImageFormat), so a provider can return any supported format.
- XfaImageSource::Inline is the only variant layout fills from the template;
  XfaImageSource::Href carries href/usehref for an optional ImageProvider.
- The core writer ships only InlineImageProvider (no I/O).  A native HTTP
  provider (reserved feature name image-http-reqwest), a wasm host-JS callback,
  or a form-runtime image store can implement ImageProvider without changing
  the writer.  No network provider is enabled by default.
- PNG is behind the image-png Cargo feature; no PNG code or dependency is
  compiled by default.
- The painter draws an inline JPEG image item (see the renderer slice below);
  rendering a written page remains the end-to-end acceptance path.

Why: layout currently never constructs XfaItemKind::Image, so the writer's
Image warning is unreachable; the only verifiable XFA image fixture/golden in
the tree is the pdfium JPEG case (xfa_image_edit.pdf + xfa_image_edit_agg.png).
PNG has no fixture and needs alpha/SMask; href uses the XFAImages name tree,
not page resources.  Form-packet runtime images were added later (see the
final section).

## Layout

- Add XfaImageAspect { Fit, Height, Width, None, Actual } and XfaImage {
  data: Arc<Vec<u8>>, content_type: String, aspect: XfaImageAspect }.
- XfaItem gains image: Option<XfaImage>; initialize at every construction.
- In layout_leaf, before text resolution, detect value/image.  Read
  contentType, transferEncoding (default base64), aspect (default Fit) and
  text.  Decode base64 after dropping non-base64/whitespace characters
  (pdfium cxfa_node.cpp:396-493).  Emit Image only for Fit; warn and skip for
  href/usehref, decode failure, or other aspects.  The template packet is the
  fallback source; the form packet's runtime image is handled in the final
  section.
- Preserve the existing page geometry conversion (content box -> PDF rect).

## Writer

- ItemPlan::Image(ImagePlan) with resource name and rect.
- write_page plan loop calls plan_image instead of the dead warning.
- Accept JPEG magic FF D8 FF; read header with jpeg-decoder 0.3 (already in
  the lock via render).  Accept RGB/Gray; skip CMYK with a warning.
- Add an Image XObject:
  Type XObject, Subtype Image, Width/Height, ColorSpace DeviceRGB or
  DeviceGray, BitsPerComponent 8, Filter DCTDecode, stream = original JPEG
  bytes (no re-encode, no Flate).
- Add it under the page's Resources/XObject as XFI{n}, choosing an unused key;
  factor the existing font-resource helper into a generic named-resource
  helper if practical.
- Content: q, clip to the frame, w 0 0 h x y cm, /XFI{n} Do, Q.  Fit keeps
  the aspect ratio; the pdfium fixture maps 120x120 into 80x80 at (18,18),
  PDF bottom y = 792 - 18 - 80 = 694.

## Fixture and acceptance

- Use refs/engines/pdfium/testing/resources/xfa/xfa_image_edit.pdf (14 KB,
  inline base64 mona_lisa.jpg, 120x120 JFIF RGB) and
  embedder_tests/xfa_image_edit_agg.png as the oracle.  The fixture page has
  no /Contents; add a Please wait... content stream in the test fixture (or a
  copied fixture), do not relax the global is_fallback_content predicate
  unless the 829 gate proves no change.
- Structural: exactly one /Subtype /Image, Width 120, Height 120, 8 bpc,
  DeviceRGB, DCTDecode, stream length 6167, bytes equal to the decoded JPEG.
- Geometry: 80 0 0 80 18 694 cm and Do; rendered non-white bbox
  (18,18)-(97,97); compare the crop and the page MAE against the golden.
- No regression: 13-page strict MAE unchanged (no image in the 35 XFA pages),
  35-page mean 0.00524692, raster gate 829/808/21/0; existing text extraction
  unchanged; new XObject named XFI0 so it cannot collide with XF0 fonts.
- Failures warn and skip only the image, never fail the whole write.

## Provider hooks

```text
XfaImage { source: XfaImageSource, format: XfaImageFormat, content_type, aspect }
XfaImageSource::Inline(Arc<Vec<u8>>)   // template content, already decoded
XfaImageSource::Href(String)           // href/usehref, never fetched by layout

trait ImageProvider { fn resolve(&self, source: &XfaImageSource) -> Result<Arc<Vec<u8>>, String>; }
```

`write_xfa_pages` uses `InlineImageProvider`; `write_xfa_pages_with_provider`
accepts any implementation.  Tests use in-memory bytes, never the network.
The signature is synchronous and source-keyed so a native blocking client, a
wasm JS callback, or a form-runtime store can all implement it; adding async
or caching stays inside the provider.

## Out of scope for the first slice (not architectural exclusions)

- PNG is optional via `image-png` (RGB/Gray/RGBA/GrayAlpha embed; indexed
  still warns and skips).
- href/XFAImages needs an explicit provider; the default one rejects it.
- Network fetching needs an explicit provider feature; none is enabled.
- Non-Fit aspects, painter image support, encryption and scripts.

## Status — slice C+ merged (2026-12-01)

Commit f486d6e, merged into deps/parity-audit.  Layout now emits an Image item
for template value/image (base64, Fit) and keeps href/usehref as
XfaImageSource::Href; the writer embeds inline JPEG as a DCTDecode Image
XObject named XFI0 and appends q / clip / cm / Do / Q.  The pdfium fixture
produces exactly one 120x120 DeviceRGB Image, 8 bpc, stream 6167 bytes equal
to the decoded mona_lisa.jpg; content has 80 0 0 80 18 694 cm; rendered bbox
is (18,18)-(97,97); full-page MAE 0.000012249, crop MAE 0.00092770.

PNG is behind the image-png Cargo feature (png optional; RGB/Gray/RGBA/
GrayAlpha embed, indexed warns and skips).  The core provider trait is ImageProvider { resolve(&XfaImageSource)
-> Result<Arc<Vec<u8>>, String> }; write_xfa_pages uses InlineImageProvider,
write_xfa_pages_with_provider accepts a host provider.  No network client is
linked by default; a native reqwest provider or a wasm JS callback provider is
a later feature.  Form-runtime images can use the same trait later.

Tests: xfa 105, content 449, write 196, CLI 54 (1 ignored); cargo check
-p torcular-write --features image-png passes; 13-page strict unchanged,
35-page mean 0.00524692, raster gate 829/808/21/0.

Limits: Fit only, hAlign/vAlign fixed top-left; PNG alpha/SMask missing;
href needs a provider.  Non-Fit aspects are parsed but warn and skip.
Form-packet runtime images were added afterwards; see the final section.

### PNG writer coverage (2026-12-01)

Commit ba1482b adds the image-png test path.  A 4x4 8-bit RGB PNG (top two
rows red, bottom two blue, 48 raw bytes) is embedded inline in a minimal XFA
field; with image-png the writer emits one FlateDecode Image XObject named
XFI0, width/height 4, 8 bpc, DeviceRGB, and the decompressed stream matches
the 48 source bytes exactly; the content still has the Fit matrix and Do.
Without the feature the same image warns "requires the image-png feature" and
no XObject is written.  Indexed PNGs warned and skipped at this point (the
palette limit is removed in the normalisation section below).  One
source-level fix was needed then: png 0.18 EXPAND turns an 8-bit indexed image
into RGB, so indexed was detected from the source colour type before EXPAND.
Tests:
write 197 default / 198 with image-png (1 ignored); 13/35 unchanged and raster
gate 829/808/21/0.

## Painter / renderer slice (2026-12-01)

`torcular_content` now draws an `XfaItemKind::Image` item for the un-written
dynamic-XFA PDF, not just for the written one.  `paint_image` accepts only
`XfaImageSource::Inline` + `XfaImageFormat::Jpeg` + `aspect="fit"`; it reads
the frame size from the JPEG SOF marker (no new dependency) and pushes a
`DrawOp::Image` through `Interpreter::draw_xfa_image` with
`ImageData { 8 bpc, Rgb|Gray, Dct, interpolate: false }` and the writer's Fit
rectangle (top-left anchored: `x = frame.left`,
`y = frame.top - draw_height`, clip to the frame).  The renderer's existing
DCT path decodes the original bytes; nothing is re-encoded.

Fixture: `crates/torcular-content/tests/fixtures/xfa_image_edit.pdf` (a copy
of the writer fixture; the test adds the "Please wait..." /Contents at runtime
instead of relaxing `page_is_xfa_fallback`).  Rendered at 72 dpi the non-white
bbox is exactly (18,18)-(97,97); the display list bbox is
(18, 694)-(98, 774) in PDF points; ImageData is 120x120, 6167 bytes.  Against
`embedder_tests/xfa_image_edit_agg.png`: full-page MAE 0.00001225, crop MAE
0.00092770, identical to the written page.  href, PNG, CMYK/other component
counts, non-8-bit JPEG, other aspects and a malformed SOF warn and skip only
the image.  No scripts, layout, fonts or text are touched.

Gates after the painter slice: 13-page strict exit 0 (no page worse; 35-page
mean 0.00524692), raster gate 829 checked / 808 pass / 21 golden-only /
0 known / 0 fail; content 450, xfa 105, CLI 54 tests pass.

## Image providers (2026-12-01)

`crate::xfa_image` adds the two host hooks the trait was reserved for; the
writer's default path is untouched (`write_xfa_pages` still uses
`InlineImageProvider`, no CLI flag, no network).

- `CallbackImageProvider<F: Fn(&str) -> Result<Vec<u8>, String>>` hands the raw
  `href` string to the embedder.  wasm builds forward it to JS without a
  `wasm-bindgen` dependency; native hosts resolve names against their store.
- `ReqwestImageProvider` is native-only behind `image-http-reqwest` (off by
  default, `reqwest` optional with `blocking` + `rustls-tls`; default builds
  neither compile nor link it — `cargo tree` shows no reqwest).

Security invariants, shared by both:

- inline bytes always win; the provider is only consulted for `Href`;
- the scheme is parsed per RFC 3986 (`ALPHA *( ALPHA / DIGIT / "+" / "-" /
  "." ) ":"`, case-insensitive, single letters are drive letters); a relative
  reference is allowed, `file:`/`ftp:`/`data:` are errors;
- the HTTP provider needs an absolute `http`/`https` URL, refuses redirects to
  any other scheme, caps the body (default 16 MiB) and has a request timeout
  (default 10 s).  Errors are `String`s; the writer turns them into the usual
  per-item warning and skips only that image.

Tests (no network): callback vs inline precedence, relative/http passthrough,
rejected schemes (`file`/`ftp`/`data`/`jar`), forwarded callback error, the
reqwest provider's pre-request rejections, plus three writer tests — an href
template whose callback returns the fixture's JPEG embeds one DCTDecode XObject
(the bytes are copied verbatim, 120x120), the default provider warns
"needs an image provider" and leaves no /XObject, and a `file:` href is
refused before the host callback runs.  `cargo test -p torcular-write` 205
passed (1 ignored); with `--features image-http-reqwest` the reqwest test runs
too.  Gates: 13-page strict exit 0 (35-page mean 0.00524692) and raster gate
829 checked / 808 pass / 21 golden-only / 0 known / 0 fail.

## Image geometry and providers (2026-12-01)

Commit 039ffce adds the shared image_placement() in torcular-xfa: Fit, Height,
Width, None and Actual (JFIF dpi, 96 default), with left/center/right and
top/middle/bottom.  Writer and painter both consume it; the 120x120 image in
the 425x80 frame is 80x80 at (18,694) for Fit/Height, 425x425 at (18,349) for
Width, 120x120 at (18,654) for None, and 90x90 at (18,684) for Actual at the
fixture's 96 dpi fallback; out-of-frame placements get a clip.  Tests: xfa 115,
content 451, write 207, CLI 54; gate 829/808/21/0.

Commit 47ccf6c adds ImageProvider implementations in torcular-write/xfa_image:
CallbackImageProvider<F: Fn(&str)->Result<Vec<u8>,String>> for host callbacks
(wasm JS), and an optional image-http-reqwest feature (reqwest blocking +
rustls, 10 s / 16 MiB limits, http(s) only).  The default InlineImageProvider
still does no I/O; href is rejected before the callback for file/ftp/data/jar;
relative hrefs are passed through for the host to resolve.  Tests: write 207
default / 208 with image-http-reqwest; no real network; gate 829/808/21/0.

## PNG alpha / SMask (2026-12-02)

`image-png` now handles an alpha channel instead of skipping the image.  The
writer decodes RGBA/GrayAlpha (and an RGB/Gray tRNS key expanded to alpha) on
the 8-bit path, keeps the colour samples in the base Flate image, and writes
the alpha strip as a separate 8-bit DeviceGray image XObject referenced by
`/SMask`.  Both streams are force-compressed with flate2 (`Stream::compress`
only compresses when it saves 19 bytes, so a tiny mask would otherwise stay
raw).  A fully opaque alpha channel is dropped, so the base image carries no
/SMask.  Indexed PNGs still warned and skipped here; the next section removes
that limit.

The painter mirrors this: with `image-png` it decodes RGB/Gray/RGBA/GrayAlpha
to `ImageData { Raw }` and passes the alpha plane as a Gray `ImageData`
smask, so the renderer composites it exactly like a PDF /SMask.  Without the
feature both sides keep the old "requires the image-png feature" warning.
`torcular-cli` forwards `image-png` to torcular-content and torcular-write;
it stays off by default.

Tests: a 4x4 RGBA PNG (alpha 0/128/255) writes one RGB base + one Flate
DeviceGray /SMask with byte-exact planes; a 2x2 GrayAlpha keeps a gray base;
an all-opaque RGBA emits no /SMask; the painter asserts the Raw base/smask
planes and rasterises fully transparent (white), opaque (source colour) and
alpha-128 (half green over white) pixels.  `cargo test -p torcular-write
-p torcular-content -p torcular-cli` passes both default and
`--features image-png`; 13-page strict exit 0 (35-page mean 0.00524692) and
raster gate 829 checked / 808 pass / 21 golden-only / 0 known / 0 fail under
both feature sets.


## PNG normalisation: palette, sub-8-bit, 16-bit, pHYs (2026-12-02)

Both `decode_png_image` (painter) and `embed_png` (writer) now set
`png::Transformations::normalize_to_color8()` (`EXPAND | STRIP_16`) and match
the decoder's *output* colour type instead of pre-rejecting the source:

- an indexed PNG expands through PLTE to RGB, and a tRNS chunk becomes an
  alpha plane (RGB base + DeviceGray /SMask in the writer, Gray `ImageData`
  smask in the painter);
- 1/2/4-bit grayscale and palette indices expand to 8 bits;
- a 16-bit RGB/Gray/RGBA stream keeps the high byte of every sample.

`torcular_xfa::image::png_dpi` reads the pHYs chunk (pixels per metre, unit 1)
and `aspect="actual"` uses it like the JFIF density: a 4 px image at
3937 px/m (99.9998 dpi) is 2.88 pt instead of the 96 dpi default's 3 pt.
Unit 0 (aspect ratio only), a zero density and a missing pHYs keep 96 dpi.

Tests: an indexed 2x2 expands to red/green with no /SMask; indexed + tRNS
emits a 0/255 alpha mask in both writer and painter; a 4-bit gray 2x2 expands
to 0/255/136/136; a 16-bit RGB 2x2 keeps 255/0/0, 0/255/0, 0/0/255, 128/128/128;
pHYs 300 dpi is a unit test and a written `aspect="actual"` page checks the
2.88 pt matrix.  xfa 120, content 453 default / 455 with image-png, write 208
default / 214 with image-png, CLI 54; 13-page strict exit 0 (35-page mean
0.00524692), raster gate 829 checked / 808 pass / 20 golden-only / 1 known /
0 fail under default features.

## Form-packet runtime image (2026-12-02)

Layout now prefers a `<value><image>` in the `form` packet over the template
placeholder when the field's name (or dotted path suffix) matches.  pdfium
reads the *form* node's value for image painting
(`CXFA_ImageLayoutData::LoadImageData`, `xfa/fxfa/parser/cxfa_node.cpp:891-906`,
via `GetFormValueIfExists()` at cxfa_node.cpp:2465), and only `ResetData`
falls back to the template default (cxfa_node.cpp:3246-3257).  The form
packet is added to `PACKET_NAMES` so a single XDP stream is split; the layout
parses it lazily on the first image leaf and caches the result.  A missing,
mismatched, non-base64 or undecodable form image warns and falls back to the
template placeholder.  No href resolution, script/FormCalc execution,
geometry, alpha or provider changes: the form and template images go through
the same `build_image` (base64 filter, format detection, aspect and para
alignment) and the same `image_placement` rectangle.

Fixture: a minimal XFA with a 2x2 red JPEG in the template field `Photo` and
the same field carrying a 4x4 blue JPEG in a separate `form` packet (both
634-byte DCT streams, distinguished by their SOF dimensions).  The writer
emits one DCTDecode XObject with Width/Height 4 whose stream is byte-for-byte
the form JPEG; the painter's `DrawOp::Image` is 4x4 with the same bytes, and
the rasterised centre is blue rather than the template's red.  Name-mismatch
and non-base64 form images fall back to the template's "hello" bytes.
Tests: xfa 119, content 455, write 208 (1 ignored), CLI 54.  Gates: 13-page
strict exit 0 (35-page mean 0.00524692), raster gate 829 checked / 808 pass /
21 golden-only / 0 known / 0 fail.

Limits: the form image is matched by field name/suffix, not by a full SOM
path with repeated-instance indices; repeated subforms with the same field
name take the first matching entry.  `href` in a form image is left to the
existing provider path.

## Form runtime images (2026-12-01)

Commit 4d684aa, merged after the CJK no-bundle decision.  Following pdfium
CXFA_ImageLayoutData (form GetFormValueIfExists before template fallback),
the form packet's value/image for a matching field overrides the template
placeholder.  The template decoder (base64, format, aspect, alignment) is
shared via build_image; form packets are parsed lazily only when a template
field carries value/image.  Fixture: a 2x2 red template JPEG replaced by a
4x4 blue form JPEG; writer emits one DCTDecode XObject of 4x4 form bytes and
the painter's DrawOp Image is the same 4x4 payload (blue center pixel).
No corpus form packet has an image, so 13/35 are unchanged.  Tests: xfa 119,
content 453, write 208, CLI 54; final gate after CJK no-bundle: 829 checked /
808 pass / 20 golden-only / 1 known (ch_1) / 0 fail.

## BMP / GIF / TIFF (2026-12-02)

`XfaImageFormat` gains `Bmp`, `Gif` and `Tiff`; `image_format` recognises
`BM`, `GIF87a`/`GIF89a`, and little/big-endian classic/BigTIFF headers.  The
painter and writer both call `torcular_content::xfa_image_decode`, so inline
and `/XFAImages`-resolved containers produce one `DecodedImage` (8-bit RGB or
Gray plus optional 8-bit alpha).  The writer caches that decode in `ImagePlan`
and does not decode a second time.

Codecs are vendored image-rs crates behind independent, default-off features:
`image-bmp` uses `image` 0.25.10's `BmpDecoder` (the codec pdfium's
`core/fxcodec/bmp/rust_bmp_ffi.rs` calls); `image-gif` uses `gif` 0.14.2 with
`ColorOutput::RGBA` (first frame, transparent logical screen); `image-tiff`
uses `tiff` 0.11.3 (`deflate`, `fax`, `jpeg`, `lzw`; zune-jpeg).  The `image` fork
drops the upstream feature graph and leaves `moxcms` off; the `tiff` fork
restores RGB palette support that 0.11 removed (indices still arrive
bit-packed below 8 bps, so the caller expands and drops padding).

Normalisation matches the PNG slice: 16-bit TIFF keeps the high byte, gray
1/2/4-bit expands to 8 bits, GrayA/RGBA split into a gray alpha plane,
CMYK/CMYKA convert with libtiff's floor arithmetic (the CMYKA alpha sample is
ignored, since libtiff only installs CMYK put routines), YCbCr goes through
libtiff's `TIFFYCbCrToRGBInit` tables (uncompressed 4:2:0/4:2:2 strips and
tiles are split into MCUs and chroma is replicated across each block; LZW,
PackBits and Deflate chunks are decompressed first), CIELab (8/16-bit) goes through
`TIFFCIELabToRGBInit` with the WhitePoint tag, ICCLab reuses those tables
with the PCS 128/32768 offset, ITULAB 8/12-bit applies its Decode tag before
the same tables, and palette TIFF expands through `/ColorMap` (1/2/4/8-bit
and 16-bit indices).  JPEG-in-TIFF (including YCbCr JPEG) decodes through the
tiff crate's zune-jpeg path.  `aspect="actual"` uses
BMP pixels-per-metre and TIFF `XResolution`/`ResolutionUnit`; GIF has no
density and stays at 96 dpi.  A non-opaque plane becomes a DeviceGray /SMask;
a fully opaque mask is omitted.  The writer embeds a FlateDecode image
XObject exactly like the PNG base plane.

Tests: content decode fixtures (24-bit BMP; plain/LZW/PackBits RGB, palette,
16-bit gray, 4-bit gray, Group4 bilevel, CMYK, CMYKA, YCbCr 1:1 and
4:2:0, CIELab 8/16, ICCLab 8/16, ITULAB 8/12, RGB JPEG, YCbCr JPEG and
bilevel TransparencyMask TIFF; transparent GIF), painter parity for BMP and
GIF, writer XObject assertions for BMP, GIF+SMask and palette TIFF.  Content
511 with features, write 218 with features, CLI 54; strict 13 exit 0 (35-page
mean 0.00524692), raster gate 829/808/20/1/0 unchanged.  A single-sample
1-bit TransparencyMask shows as black with alpha (1 bit transparent, 0 opaque);
other mask shapes are rejected.  Limits: TIFF planar/predicted
chroma-subsampled YCbCr and rasters above 1 GiB (256 MiB on wasm) warn and
skip; multi-page TIFF and animated GIF render the first frame.
