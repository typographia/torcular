# WebAssembly / browser performance baseline

> 2026-12-20.  Measured pass on the wasm display and data-processing paths.
> Reference peers: PdfCraft's web build (`.cargo/config.toml` enables
> `+simd128` for wasm) and Darkline/hayro (runtime SIMD dispatch in the image
> decoders).  The clip change is shared with native.  Every change below is
> raster- or adapter-side; layout geometry and text extraction are unchanged,
> which is what layout-preserving translation depends on.

## Method

`tools/bench-wasm.sh` builds `torcular-web` for
`wasm32-unknown-unknown`, emits Node bindings with `wasm-bindgen --target
nodejs`, and runs `tools/bench-wasm.mjs`.  Node executes the same wasm module
the browser loads, so the measured CPU paths (parse, display list, raster,
text extraction, search, thumbnails) are the browser's paths without a DOM or
a headless browser.  `render` is one cold 96-dpi full-page raster; `warm` is
the same page again against the display/raster caches.

## weird-silicon neural-shading stress baseline

Pinned reference: `refs/misc/weird-silicon` @ `ebcce89e15776bab8c2f66d53dfe10059afea678`
(`misc/weird-silicon`, MITNC-1.0; reference fixture only, no code copied).
Run:

```bash
tools/bench-weird-silicon.sh          # CASE_TIMEOUT=60 by default
tools/bench-weird-silicon.sh --build  # rebuild the Node wasm bindings first
```

The two `07-kilo-pdf/dist` files are 6.98 KB / 48.93 KB, 512x512 pages whose
pixels are evaluated by ISO 32000 `/FunctionType 4` PostScript shadings.  They
are deliberately a **pathological shading stress corpus**, not ordinary PDFs.

| fixture | open | page size | 120 px thumbnail | 8-dpi render |
|---|---:|---:|---:|---:|
| `kilo_3d_sdf.pdf` | 12.2 ms | 512x512 | **>60 s (timeout)** | not reached |
| `kilo_siren_image.pdf` | 16.4 ms | 512x512 | **>60 s (timeout)** | not reached |

Current status: **open/parse is fast, but shading evaluation in the thumbnail
or full-page path does not finish within 60 s.**  `tools/bench-weird-silicon.sh`
reports the exact stage and exits with a timeout result rather than hanging;
this is the baseline that a future Type-4/shading fast path must move.  Do not
use these two PDFs as a pass/fail raster gate until the shading VM has a
bounded/evaluated fast path.

Corpus (five shapes; first eight pages each):

| file | shape |
|---|---|
| `1710.02187.pdf` | text-heavy academic paper, 5 pages |
| `10228056.pdf` | figure-heavy survey; page 5 has 12,306 tiny images |
| `125944523.pdf` | CMYK / vector cover, 5 pages |
| `2303.17568.pdf` | 21 MB, 30 pages, large mixed content |
| `gpt-llm-latest.pdf` | translated sample, 14 pages |

## Results

One representative run, medians per file, milliseconds (repeated runs stay
within ±8%; the 12k-image page dominates the variance):

| metric | scalar baseline | current | change |
|---|---:|---:|---:|
| mean page render (5 files) | 203 | 80 | **−61%** |
| `1710.02187` render | 210 | 81 | −61% |
| `10228056` render | 348 | 121 | −65% |
| `125944523` render | 189 | 88 | −53% |
| `2303.17568` render | 146 | 73 | −50% |
| `gpt-llm-latest` render | 123 | 38 | −69% |
| cold render, `10228056` page 5 | 17.4 s | 1.2 s | **14×** |
| zoom re-render, `10228056` page 5 (110-130 dpi) | 3.5-3.9 s | 0.41-0.52 s | **~8×** |
| open / text / search / thumb | — | — | unchanged within noise |

The pathological page (12,306 separate 3–6 px images, 25,548 clips) is where
both changes matter most: SIMD accelerates the tiny decode/composite kernels,
and the clip change removes a page-sized mask per clip.  Ordinary pages move
by 20–42%.

Text-layer parity: `page_text_items` JSON is byte-identical between the
scalar baseline and the current build on every tested page (1710, 125944523,
10228056; three more documents under the native A/B).  Raster parity:
`10228056` page 5 differs from the pre-clip renderer by MAE 0.000091 (max
channel 5, no pixel above 8) from crop-edge rounding; seven other documents
are byte-identical.  The native corpus gates are untouched because
`.cargo/config.toml` only adds `+simd128` for `wasm32-unknown-unknown`.

Bundle size is unchanged within build noise (about 12.2 MB after the existing
`wasm-opt -Oz` step); `-O3` measured only ~3% faster than `-Oz`, so the size
default stays.

## What changed

1. **`.cargo/config.toml` enables `+simd128` for wasm.**  tiny-skia already
   has a `simd128` implementation, but it is behind
   `cfg(target_feature = "simd128")` and was never compiled in.  Browser
   WebAssembly has no runtime feature detection, so this has to be a build
   flag.  PdfCraft's web build does the same.
2. **The web adapter consumes the finished pixmap instead of copying it.**
   `render()` already flattens onto white, so every pixel is opaque;
   `straight_alpha` was allocating a second page-sized vector and scanning it
   to un-premultiply a no-op.  `straight_alpha_owned` takes the pixmap's
   buffer (`torcular_render::Pixmap` is re-exported for this) and only runs
   the un-premultiply loop if a non-opaque pixel appears.
3. **Worker uploads a page once.**  A page that fits one raster (≤ 48 MB and
   ≤ 4096 px per side) is rendered and uploaded in a single call; on WebGL it
   is one texture upload instead of one per 256 px tile, which also removes
   seams from `LINEAR` filtering across tile edges.  Larger pages keep the
   bounded tile loop.  The `Uint8Array` returned by wasm-bindgen is wrapped in
   a view for `ImageData` and passed to `texImage2D` directly, removing the
   second per-tile copy.
4. **Clip masks are bounded by the clip region (native + wasm).**  The
   renderer allocated a page-sized `Mask` for every clip (and a second one to
   combine with a parent), so 25,548 clips on page 5 walked the page 25,548
   times.  A clip whose subtree is one normal-blend paint is now rendered into
   a pixmap sized to the clip bounds and composited back with SourceOver
   (associative, so exact); an integral rectangular clip needs no mask, and a
   full-canvas rectangle is a no-op.  See `performance-hot-paths.md` #105.
5. **hayro's JBIG2/JPEG 2000 SIMD is enabled.**  The workspace MSRV moved to
   1.89 to compile `fearless_simd`; scanned documents now reach the vector
   decoders on both native and wasm.
6. **Image-cache hits are O(1).**  A hit rewrote the LRU order with an
   `order.retain` over every cached image, so a page with 12,304 images spent
   seconds there on each zoom re-render.  Hits now leave the order alone
   (FIFO eviction); page 5 zoom re-render drops from 3.5-3.9 s to 0.41-0.52 s.
   See `performance-hot-paths.md` #106.
7. **Large documents open without reserving every page bitmap.**  The
   continuous viewer created a full-size `<canvas>` per page at build time; a
   1000-page document reserved gigabytes before the first paint.  Page
   canvases now start at 1x1 (the CSS box carries the final size) and the
   worker sizes the bitmap when it renders; `.page` also uses
   `content-visibility: auto` so offscreen pages skip layout and paint.
8. **sRGB OutputIntent images use their bytes directly.**  The embedded
   profile round-trips every 8-bit sRGB value to itself, so the per-pixel
   TRC/matrix/encode chain is skipped.  Page 5's raster drops 1.88 s -> 0.76 s
   with identical pixels (see `performance-hot-paths.md` #107).
9. **Stretch weight tables are cached.**  `pdfium_stretch` rebuilt its
   weight table per image placement; a bounded cache keyed by
   (dest, source, interpolate) is 1.9x faster on a synthetic 12k-placement
   workload with repeated sizes (no pixel change).
10. **Clip paths are compact f32 (`performance-hot-paths.md` #110).**
    Display list 41.3 -> 36.2 MB on page 5, wasm memory 90 -> 85.5 MB,
    pixels identical.
11. **Item-level text layers are cached per page.**  `page_text_items`
    rebuilt the layout and thousands of JS objects on every zoom/rotate
    rebuild; a 4-page cache (cleared with `clearCache("text")`/`forgetPage`)
    turns a repeat call from ~48-73 ms into ~0.03 ms.
12. **Fill-only glyph raster cache** (`performance-hot-paths.md` #111).
    Glyphs whose outline hash matches reuse a device-space pixmap at the
    snapped origin; text pages drop ~16% (103 -> 87 ms) with text edges
    within 1-2 8-bit steps.
13. **Shared normalised glyph outlines** (`performance-hot-paths.md` #112).
    Fill-only glyphs share one `Arc<GlyphOutline>` per (font, glyph, size,
    transform); `1710` page 1 display list 5.39 -> 0.79 MB (-85%), build
    128 -> 95 ms, pixels within 1 step.
14. **`tools/check-wasm.sh` knows the module's features.**  `strip = true`
   removes the `target_features` section, so binaryen cannot infer SIMD /
   bulk-memory / saturating-float; the bundle step now passes the matching
   `--enable-*` flags and accepts `TORCULAR_WASM_OPT_LEVEL` (default `-Oz`).
15. **Rect clips are simplified to the bbox rectangle.**  A non-zero clip
   path that contains a rectangle subpath covering the whole bbox (plus
   zero-area subpaths or same-winding shapes inside it) clips to that
   rectangle; opposite-winding inner paths are kept as holes.  On
   `10228056` page 5 this collapses 10,099 `re` + stray-`m` clip paths to the
   rect fast path (no mask).  Pixels vs the previous renderer: MAE 0.000141,
   0.09% of pixels >8 on the hard rect edges; MuPDF MAE moves slightly closer
   (0.025893 -> 0.025786).
16. **Image sample buffers are shared across pages.**  A weak, bounded
   content-keyed store interns `ImageData.data`; pages that repeat an image
   XObject share one `Arc<Vec<u8>>`, so the renderer's pointer-keyed decoded
   image cache hits instead of re-decoding and display-list bytes count once.
17. **Heavy pages stream in horizontal bands.**  `renderRegion(page, dpi,
   x, y, w, h)` rasterises a region without touching the full-page raster
   cache; `worker.js` calls `preparePage` and, when the display list is
   >= 4 MB or the bitmap >= 2 MPx, renders 96 px bands (4-16) and
   uploads each as it finishes.  `10228056` page 5 at 96 dpi: display build
   ~500 ms, full render ~650 ms; banded first paint at ~700 ms, all bands
   ~1.1 s, so first paint is ~2x earlier for some extra total work.  Ordinary
   pages keep the single render/upload path.
18. **Glyph bitmaps are shared across colours as coverage masks.**  Unclipped
   fill-only glyphs cache a 1-byte-per-pixel coverage `Mask` keyed by shape
   hash and device scale (no fill colour), instead of a pre-tinted RGBA
   pixmap: the same raster is reused for every colour and page, the 8 MB
   glyph budget holds ~4x as many glyphs, and tint blending matches the old
   pixmap within 1 step on semi-transparent fills (byte-identical renders on
   the checked corpus).  Clipped glyphs keep the pre-tinted pixmap path so the
   outer clip mask still applies.
19. **Glyph cache hits skip path construction.**  The cache lookup now happens
   before `build_path`/`build_clip_path_segments`, so a repeated glyph blits
   its cached mask without rebuilding the tiny-skia path; glyph-run shift
   lookup is a cursor instead of an O(n^2) position scan.  Five-file wasm mean
   render 120 -> 112 ms; `1710` page 1 cold render 131 -> 115 ms.
20. **Display-list vectors no longer over-allocate.**  The first push into an
   empty frame allocated four `DrawOp`s (672 bytes); figure-heavy pages nest
   ~20k one-op clip frames.  Frames now reserve exactly one op, are shrunk
   when closed, and the top-level list is shrunk at finish.  `10228056`
   page 5 display bytes 30.9 -> 16.9 MB (−45%), display build ~540 -> ~500 ms,
   pixels byte-identical.
21. **Redundant nested clips are dropped.**  A rectangular clip around one
   clip child whose path bbox is inside the rectangle adds no restriction
   (the inner clip already confines every mark to its bbox).  `10228056`
   page 5 loses 8,996 outer `re W n` frames
   (15.9 MB display list) and saves an intermediate clipped buffer per cell;
   checked pages stay byte-identical.
22. **Glyph shape hashes are computed once per interned outline.**  The
   `GlyphOutline` carries its normalised hash; text emission no longer
   re-hashes every occurrence of the same glyph/size nor computes a snap for
   pattern-filled text.
23. **Allocation-free clip-plate checks and path bbox.**  `path_bbox` and the
   rectangle-covering clip simplification scan min/max and subpath orientation
   without temporary point/subpath vectors, removing several allocations per
   clip and path during display-list construction; glyph mask blits also take
   an opaque-pixel fast path.  Checked pages stay byte-identical.
24. **Compact `ClipPath` command stream.**  Clip paths store a byte command
   stream (`move`/`line`/`cubic`/`close`) plus a padded-free `f32` point list
   instead of `PathSegment` values (28 B per segment).  `10228056` page 5
   display bytes 15.9 -> 13.9 MB (−2.0 MB, −55% vs the original 30.9 MB);
   render/GPU/SVG consumers iterate the compact form directly and checked
   pages stay byte-identical.
25. **Clip scratch buffers are pooled.**  Single-leaf clips reuse a
   thread-local cropped pixmap and mask pair (zeroed in place, capped at eight
   entries and 1 MB each) instead of allocating and freeing ~24k pairs on
   `10228056` page 5; wasm raster drops to ~545–610 ms on the reference run
   and pixels stay byte-identical.
26. **`DrawOp` shrunk 168 -> 128 bytes.**  The `Path` variant's rare
   `Option<GlyphSnap>` is boxed (fill-only text uses `GlyphPath`; production
   `Path` ops always carry `None`), dropping the enum by 40 B per op.
   `10228056` page 5 display bytes 13.9 -> 13.0 MB (now −58% vs the original
   30.9 MB); checked pages stay byte-identical.
27. **Heavy-page bands start at the visible viewport.**  The viewer sends the
   visible slice of a page with its render request; `worker.js` plans 96 px
   bands with visible bands first (split at the visible top), a 48 px first
   band, the rest ordered outward from the viewport and later consecutive
   bands coalesced up to 192 px to cut repeated display-list walks.  Every
   band still covers the page exactly once, so the finished canvas is
   unchanged while a scrolled-to page begins painting at its visible slice.
   Oversized pages (>48 MB raster) use the same hint to order 256 px tiles by
   distance from the visible row range.
28. **Quarter-scale first frame before bands.**  For heavy pages the worker
   renders a full-page frame at 1/4 dpi (`renderRegion`) and uploads it
   stretched across the canvas (Canvas2D `drawImage` / WebGL full-viewport
   quad) before the high-resolution bands start.  The page layout is visible
   immediately; bands overwrite the preview with sharp pixels.  The preview
   also warms the decoded-image cache for the following bands.
29. **Clipped glyphs share the coverage-mask cache too.**  The tinted-pixmap
   glyph cache is gone: every cacheable fill-only glyph uses a 1-byte
   coverage mask, and an outer clip mask is multiplied in the same blit pass
   (two-stage quantisation matches the old draw path within 1 step; checked
   pages byte-identical).  Clipped/colour-varied text no longer allocates
   per-colour pixmaps and gains the full 8 MB mask budget.
30. **Nearest-neighbour image stretch uses a flat source-index table.**  The
   cached stretch table stores nearest source indices in one `u32` array and
   the magnify hot loop zips destination 4-byte pixels against source rows,
   avoiding nested `Vec` lookups per pixel.  Checked pages stay byte-identical.
31. **Raw 8-bit image decode writes fixed 4-byte pixels.**  The common
   no-mask/no-decode RGB, Gray, CMYK and Indexed paths fill a pre-sized RGBA
   buffer through `as_chunks_mut::<4>()` (and a palette LUT for indexed images
   larger than 256 pixels), removing per-pixel `extend_from_slice` calls;
   checked pages stay byte-identical.
32. **Image-data interner hashes 8 bytes per round.**  The weak cross-page
   image-buffer memo mixes `u64` words instead of single bytes and hashes
   buffers up to 8KB in one pass (previously first/last 4KB could overlap);
   full byte comparison still guards hits.  On `10228056` page 5 the reference
   wasm run is now display build ~365–480 ms and raster ~275–345 ms.
33. **Parsed image XObjects and fonts are reused across pages.**  A bounded
   (4 MB / 256 entries, FIFO) `ImageCache` in the content crate is keyed by
   `ObjectId` plus pinned default-colour-space profile identities, so pages
   sharing an image skip decompression/colour resolution and reuse one
   `Arc<ImageData>`; `TorcularDocument` owns the cache (cleared by
   `clearCache("images"/"all")`) and now also shares its `FontCache` across
   pages.  Cache misses fall back to normal parsing; resource-named colour
   spaces bypass the cache.
34. **Glyph masks live in one packed arena.**  The 8 MB glyph cache stores
   mask bytes consecutively in a single `Vec<u8>` and map entries are small
   `Copy` descriptors (offset/size/left/top), removing one heap allocation and
   an `Arc` refcount pair per cached glyph; clipped glyphs share the same
   arena.  Text page render stays byte-identical.
35. **`DrawOp` shrunk 128 -> 120 bytes.**  The `GlyphPath` variant duplicated
   the glyph origin already carried in its `GlyphSnap`; consumers now read
   `glyph.origin` directly.  `10228056` page 5 wasm display bytes drop
   13.0 -> 12.4 MB (total -60% vs the original 30.9 MB); checked pages stay
   pixel-identical.
36. **Image stretch keeps taps in registers.**  The 1-4 tap area-average
   vertical/horizontal passes use zipped source rows and no accumulator buffer
   read/write per destination row, and nearest magnification uses the flat
   index table.  Arithmetic is unchanged; checked pages stay within the pixel
   gate.
37. **Integer-translated images bypass the path-fill blitter.**  Resampled
   images placed at integral device coordinates go through tiny-skia's identity
   `fill_rect` path instead of constructing a translated path per image.  An
   opaque `SourceOver` image with no mask copies rows directly; small masked
   images (<=256 destination pixels) use a scalar fast path matching tiny-skia's
   high-precision pattern/mask/SourceOver math instead of compiling a raster
   pipeline for a 3x3-pixel tile (coverage 255 copies directly), small
   semitransparent cropped clip buffers use a scalar SourceOver fast path, and
   an opaque rect-clip buffer composites by copy; clip paths are built lazily
   so rectangular clips never construct a tiny-skia path.  All checked pages
   stay within the pixel gate (the 125944523 page-1
   maximum channel difference is 1 on a handful of pixels; the other five pages
   are byte-identical).
38. **Indexed palettes skip per-entry vectors.**  DeviceRGB/DeviceGray indexed
   lookup tables fill the palette directly from the lookup bytes (no `Vec<f32>`
   allocation per entry) and borrow the lookup string instead of copying it for
   every XObject; images are still byte-identical.
39. **Image-buffer interner prunes only when full.**  The weak `IMAGE_DATA_MEMO`
   ran a full-map dead-entry scan on every insert once it reached 2048 entries
   (O(n^2) on a page with thousands of unique images).  Pruning now runs only
   when the 4096-entry cap is reached; on `10228056` page 5 debug image parsing
   drops 2.7 -> 0.69 s and wasm display build drops from ~420 ms to ~320 ms.
   The vendored zlib path also reuses one `Inflate` state per header kind
   instead of constructing one for every stream.
40. **Small clip masks are cached by local device geometry.**  Both the
   single-leaf cropped clip path and the general path for small canvases
   (nested cells inside a cropped buffer) hash the clip path after mapping it
   into local device coordinates (plus canvas size, fill rule and transformed
   bbox) and reuse the rasterized 8-bit mask from a thread-local 8 MB /
   8192-entry FIFO cache; repeated cells skip path construction and exact-AA
   fill.  The cache key is the exact mapped geometry, so hits produce the same
   mask bytes; stroke clips and rectangular clips stay on their direct paths.
   Checked pages stay within the pixel gate (five byte-identical, one page max
   diff 1 as before).
41. **Adaptive follow-up bands.**  After the 48 px first band, `worker.js`
   keeps the remaining visible bands at a 192 px cap so the viewport updates in
   steps, while offscreen bands coalesce up to 768 px (merging adjacent bands
   from either direction) to cut the number of `renderRegion` display-list
   walks on tall heavy pages; the no-viewport path caps at 384 px.  Coverage
   stays exact-once over the page.
42. **Display-builder allocation and per-op bookkeeping cuts.**  `rectangle_path`
   fills a fixed `[Point; 4]` instead of allocating a `Vec` for every `re`
   operator, and `run_streaming` scans the content once for an inline-image
   `BI` token before running the resolver's per-operation `RefCell` check on
   ordinary content streams.  Display output is unchanged.
43. **Per-fill glyph source tables.**  `blit_glyph_mask` precomputes the 256
   coverage -> premultiplied source bytes for a fill colour once (thread-local
   cache of up to 64 fills, keyed by clamped fill value bits) instead of
   repeating four f32 multiply/add conversions for every glyph pixel.  The
   resulting bytes and SourceOver formulas are unchanged, so text raster output
   stays identical.  A glyph-cache hit also looks up the mask and blits inside
   one `GLYPH_CACHE` borrow instead of borrowing the TLS cell twice.
44. **Renderer caches use a small fast hasher.**  The decoded-image cache,
   glyph mask cache, clip mask cache and stretch-weight table key maps now use
   a renderer-local rotate/multiply hasher instead of std's SipHash default;
   these maps are probed for every image, glyph and clip draw, where the hash
   itself was measurable next to small blits.  Equality checks are unchanged,
   so rendering stays identical.
45. **Glyph-run snapping allocates two vectors instead of three.**
   `glyph_run_shifts` stores the unsnapped device origins in the output shift
   vector while snapping, holding only the snapped integer positions in one
   temporary `Vec`; the adjustment arithmetic is unchanged, so glyph positions
   stay byte-identical.
46. **WebGL textures are reused by block size.**  `worker.js` keeps one
   texture per uploaded `width x height` in the page surface and overwrites it
   with `texSubImage2D` on subsequent bands, tiles, previews and re-renders of
   that size instead of calling `texImage2D` every upload; the texture cache is
   released when the canvas is resized.  Output pixels and viewport placement
   are unchanged.
47. **Glyph mask blits walk contiguous row slices.**  `blit_glyph_mask`
   splits the unclipped and outer-masked cases into separate loops over row
   slices, removing per-pixel bounds checks and the per-pixel outer-mask branch
   for ordinary text; the source-over helper keeps the same arithmetic and
   rounding.
48. **Page flattening is one in-place pass.**  `flatten_over_white` no longer
   allocates a second full-page pixmap and composites the rendered result over
   white through tiny-skia's generic pattern pipeline for every page, tile and
   band.  It converts the premultiplied pixels to white-backed opaque pixels in
   place with the same high-precision SourceOver formula, normalization and
   round-ties-even store.  This removes one full-size allocation and one full
   raster pass per render/tile/band; checked pages stay byte-identical.
49. **Web pixel hand-off trusts the opaque flatten.**  Since `render` and
   `render_tile` flatten onto white, `torcular-web` now takes the pixmap
   buffer directly (`opaque_rgba_owned`) at render, region, thumbnail, tile and
   canvas call sites instead of scanning every pixel for alpha != 255 before
   optionally un-premultiplying.  The scan was a second full-page pass on every
   transfer to JavaScript; the general un-premultiply helper remains for tests
   and arbitrary premultiplied inputs.
50. **Stretch accumulator allocated only for rare wide filters.**  The 1-4 tap
   vertical resampling paths keep their sums in registers, so
   `pdfium_stretch` no longer allocates and zeroes a `src_w * 4` `u32` buffer
   for every image placement; the >4-tap fallback resizes it lazily.  This
   removes one allocation per stretched image on pages with thousands of tiny
   images (and up to a 32 KB zeroing pass per wide stretch).
51. **Small stretch intermediates reuse one thread-local buffer.**  The
   vertical-pass output buffer is taken from a thread-local scratch `Vec<u8>`
   and returned when its capacity stays under 256 KB, removing another
   allocation per image resample on image-dense pages; every destination row is
   fully overwritten so stale scratch bytes are never observed.
52. **Image buffer interner uses FxHashMap and a 16k weak-entry cap.**  The
   content thread-local `IMAGE_DATA_MEMO` now uses the crate's `FxHashMap`
   instead of SipHash, and holds up to 16384 weak keys before pruning/clearing;
   the previous 4096 cap cleared midway through p5's 9236-image display build,
   losing cross-page `Arc<ImageData>` reuse for the earlier images.
53. **Nested clip masks intersect in place.**  When the general clip path builds
   a fresh local mask and a parent mask exists, it now applies
   `local = min(local, parent)` directly instead of allocating a second
   full-canvas `Mask` and filling it; cached shared masks keep the copied
   combine path.  This removes one mask allocation and write pass per nested
   cell (e.g. p5's inner Clip -> Image units) with identical coverage bytes.
54. **General clip masks reuse a small thread-local pool.**  Standalone masks
   allocated by the general/nested clip path (and combined masks when the local
   mask came from the cache) are taken from and returned to a per-thread pool
   (up to 8 buffers, <= 256 KB each), mirroring the cropped clip buffer pool;
   this removes a `Mask` allocation per nested clip cell.  Masks are still
   zeroed before filling, and buffers are returned even when child drawing
   fails.
55. **Resource XObject name maps use FxHashMap.**  Per resource scope,
   `ResourceMaps.images` and `xobject_names` changed from `BTreeMap` to
   `FxHashMap`; p5 issues ~12k `Do` lookups with ~9k names in a page scope,
   replacing ordered tree comparisons with hashed lookup and faster hashing.
   Map ordering is not semantically observable here.
56. **`DrawOp` shrunk 120 -> 112 bytes and `ClipPath` 48 -> 32 bytes.**
   `ClipPath` now stores its command and point buffers as `Box<[u8]>` /
   `Box<[ClipPoint]>` (two fat pointers instead of two `Vec` headers), and
   `DrawOp::Path.stroke` is a boxed colour (`Option<Box<[f32; 4]>>`) so the
   rare stroked path pays an allocation while all ops lose 8 bytes.  On native
   targets every variant is <= 112 bytes and the enum discriminant sits in a
   pointer niche (measured `DrawOp=112`, `ClipPath=32`); wasm32's smaller
   pointer fields give a slightly different alignment, and p5's reported
   display bytes move 12,407,337 -> 12,400,223.  Display/render/content tests
   stay green and rendering is unchanged.
57. **Opaque image decoders skip the premultiply scan.**  `decode_image_base`
   and `decode_image` only walk the decoded RGBA buffer to premultiply when an
   alpha source can exist (SMask, stencil mask, `/Matte`, `/ImageMask`,
   `/Mask` ranges, or a JPX codestream with alpha).  Ordinary RGB/Gray/Indexed/
   CMYK raw, DCT, CCITT and JBIG2 images are already opaque (alpha 255), so
   their full pixel pass is skipped; image output is unchanged.
58. **Tile rasters compact in place.**  `render_tile` drew into a padded
   `width+2 x height+2` pixmap and then allocated and zeroed a second
   `width x height` tile to copy the bleed-free interior into.  It now
   compacts the rows inside the padded buffer (`Vec::copy_within`, forward
   order because every destination row starts before its source), truncates
   the vector and wraps it with `Pixmap::from_vec`, removing a full tile
   allocation, a full zeroing pass and the peak memory doubling on every
   band/tile render; pixel bytes are unchanged.
59. **preparePage reuses cached display byte estimates.**  `display_for_page`
   now returns the display list together with its cached `estimated_bytes`
   value instead of making `preparePage` re-walk the whole display list
   (including every nested op and image) on every call.  Repeated
   whole-page/preview/tile renders on a cached page now report the size in
   O(1); display output is unchanged.
60. **JBIG2 `/ImageMask` polarity and `Decode`.**  The JBIG2 decoder
   returned gray picture pixels for every image; an `/ImageMask true` image
   therefore had alpha 255 everywhere and tinted the whole clipped area with
   the fill colour (two formal-books pages rendered almost solid black:
   `复杂` p19 and `The NURBS Book` p5).  JBIG2 `black=true` maps to PDF sample
   0 (the painting sample under default `/Decode [0 1]`), and `/Decode`
   inversions flow through `decoded_fraction` like the raw path; both pages
   now match pdfium with max channel difference 1.
61. **Image outer rect snaps near-integer device edges.**  `render_tile` and
   `render_parallel` shift the transform by the 1 px bleed; f32 matrix
   round-off then put a page-aligned image edge at e.g. `983.00006`, whose
   `ceil` grew `dest_w` 982 -> 983 and bilinear-resampled a 1:1 scan
   (`《论语.汉法对照》` p174 differed on 5% of pixels).  Snapping within
   1e-3 px (`Viewport::pixel_width` uses the same tolerance) before floor/
   ceil keeps whole-page/tile renders byte-identical to the canonical page
   render (that page now matches pdfium exactly, max diff 0).
62. **Whole-page tiles no longer retain a second full-page raster.**  For a
   single tile covering the page (`render_tile(page, dpi, 0, 0, 4096)` in the
   web whole-page path), `render_tile_impl` now returns the rendered pixmap
   directly instead of storing it in the raster cache and copying a tile out;
   when a replacement raster is needed, the stale one is dropped before the
   new pixmap is allocated.  Parsed display lists, fonts, images and text
   remain cached (the expensive parse work), but the page-sized pixel copy is
   not pinned.  On `gpt-llm-latest.pdf` (14 pages, 96 dpi) wasm linear memory
   after all pages drops 24.19 -> 17.31 MB (-28%) and stops growing after
   page 2; cold per-page render stays ~27 ms.
63. **Font cache is byte-bounded.**  `FontCache` keeps cross-page parsed
   fonts (avoids re-decompressing/re-parsing font programs and CMaps) but now
   has an 8 MB byte budget in addition to the 256-entry count, estimating
   embedded program bytes plus widths/maps/Type3 charprocs; a single font
   larger than the budget is parsed but not retained.  `debugStats()` now
    so the wasm viewer can see whether font retention is material (on
   `gpt-llm-latest` the 19 fonts retain ~0.41 MB by the estimate, raw programs ~0.19 MB).
64. **Worker renders have a wall-clock deadline.**  `renderRegionWithDeadline`
   joins the existing tile deadline, and `worker.js` calls the deadline-aware
   tile/region/preview variants with a default 30 s budget
   (`message.deadlineMs` overrides it).  A pathological page now returns a
   cancelled render error to the viewer instead of pinning the single worker
   thread for queued pages; `render_tile_with_deadline` already checked
   cancellation in glyph/image/decode loops.

## Visual regression against the host libraries

`tools/random-visual-regression.py` samples random PDFs/pages from
`/home/nzinfo/Documents/formal.books` and the home tree, renders Torcular and
pdfium (gold standard) at 96 dpi, and writes per-mismatch evidence under
`docs/reports/visual-random-*/` (pdfium gold PNG, Torcular PNG, amplified
diff plus MuPDF/pdf.js opinions).  Batches on 2026-12-22 found the two bugs
above plus reference-level differences on CMYK/photo pages where MuPDF/pdf.js
also differ from pdfium (JPEG decode/color conversion/AA floor); all
mismatches are recorded with file, page and screenshots.

## Perceived latency ("instant")

Throughput numbers are not what a reader feels; these changes target the time
from open to first paint:

- The worker compiles the wasm module at load (`core()` is cached), so module
  compilation overlaps page setup and the file pick instead of starting on the
  first open message.
- CPU-heavy worker jobs (page raster, thumbnail, text extraction) are
  serialized by a queue.  The handlers are async and yield between tiles, so
  without the queue a sidebar thumbnail could run inside the first page's
  render and delay its paint.  Cancellation stays outside the queue and still
  lands immediately.
- A whole page is rendered and uploaded once when it fits, and the viewer no
  longer reserves a full-size canvas per page: page canvases start at 1x1 and
  are sized by the worker on first render, and `.page` uses
  `content-visibility: auto`.  Opening a long document now costs work
  proportional to the visible pages, not to page count.
- Heavy pages (display list >= 4 MB or bitmap >= 2 MPx) stream in horizontal
  bands through `renderRegion`: the first band paints as soon as the display
  list exists while later bands follow, roughly halving first-paint time on
  the 12k-image survey page.

## Reproduce

```sh
# current build (SIMD on)
tools/bench-wasm.sh ../test-corpus/*.pdf

# scalar baseline for an A/B
tools/bench-wasm.sh --no-simd ../test-corpus/*.pdf

# a single file, reusing an existing binding directory
TORCULAR_BENCH_BINDINGS=target/wasm-bench-node \
  node tools/bench-wasm.mjs /path/to/pkg file.pdf
```

Keep the harness in sync with the browser: if a new hot path is added to
`worker.js`, add its Rust entry point to `tools/bench-wasm.mjs` so the
baseline keeps covering it.

## Render profiling and page-jump latency (2026-12-26)

`worker.js` now reports a `profile` on every completed page render:

- `window.torcularViewer.renderProfile()` returns the last click-to-raster
  profile.  `renderMs` is the time until the page bitmap is visible,
  `textMs` is the later selectable-text-layer time, `timing` splits the
  worker queue wait from the active render, and `profile` carries the Rust
  breakdown.
- The wasm `TorcularDocument.renderProfile()` /
  `resetRenderProfile()` expose cumulative and last-call
  `displayBuildMs`, `displayMs`, `rasterMs`, `copyMs`, `totalMs` and
  pixels/bytes.  Reset it before a jump to isolate that page.
- The headless harness prints the same split for the worker path:
  `tools/bench-ps-page-jump.mjs --pdf FILE --target 175`.

Measured on `hitchhikersguide.pdf` page 175 (211 pages, headless Chrome,
canvas2d worker path; 3 runs): click-to-visible ~100.6 ms before these
changes, ~48.8-63.0 ms after; selectable text ~65-69 ms; display-list build
~30-36 ms and raster ~11-12 ms per page.  The page is cold (viewer caches
cleared) so the display-list build is included.

Changes behind it:

- **Display-list-only pages skip layout grouping.**  The raster path uses
  `Interpreter::finish_display_list()`; it no longer builds the translation
  `LayoutPage` line/run grouping (and disables the per-glyph paint side
  table), while the display list itself is unchanged.
- **Sidebar thumbnails are on demand.**  The eager all-page thumbnail sweep
  (`prefetchAllThumbnails`/`requestThumbnail`) is deleted; the intersection
  observer requests only visible thumbnails.  Current-page text/link layers
  use priority 1 instead of 15, so they are not delayed behind any
  speculative sidebar work.
Scanned-document open (331-page, 25 MB, 1600x2336 1-bit page images):
before the on-demand thumbnail change the PS page-content fetch waited
`20.5 s` behind the 331-thumbnail sweep (click-to-page `20.6 s`); after it
the same cold jump is `~0.25 s` (`fetch 81 ms`, restore 36 ms, render 87 ms)
and the worker raster path is `~84 ms`.  The first page paints while the
sidebar remains lazy.

- **Fewer copies.**  The WebGL page handoff draws the GPU canvas directly
  (the `createImageBitmap` full-page copy remains only as a driver fallback),
  WebGPU passes the returned `Uint8Array` to `writeTexture` without another
  array copy, and thumbnail/preview paths wrap the existing bytes instead of
  copying them into `Uint8ClampedArray`.  The unused eager thumbnail-prefetch
  helpers and their scheduler state were removed.

## Glyph outline cache before outline generation (2026-12-25)

Repeated glyphs now hit the page's interned outline cache before calling
`Font::outline_to`; previously every occurrence generated a fresh
Type1/TrueType/CFF outline and only then discarded it in favour of the cached
`Arc<GlyphOutline>`.  The cache also stores each outline's origin-relative
micro-point bounds, so a cached hit still constructs the exact `DrawOp::GlyphPath`
bbox used by region/tile culling.  The per-glyph sRGB fill conversion in
`show_code` was removed as well: the text run's `GlyphStyle` already carries the
encoded fill colour interned once per `Tj`/`TJ`.

Measured on `hitchhikersguide.pdf` page 175 (211 pages, 7 embedded Type1 fonts,
2471 text characters):

- Native debug display-build A/B (15 fresh documents each, same load window):
  median **116.3 ms -> 81.4 ms** when the outline lookup is enabled.
- Browser cold worker jump (3 runs while the machine was loaded): click-to-visible
  **34.6-45.6 ms**, text **50.2-64.8 ms**, `displayBuildMs` **21.3-28.6 ms**,
  `rasterMs` **11.0-14.0 ms**.  The previous recorded range on the same fixture
  was 48.8-63.0 ms with display build 30-36 ms.
- Scanned 331-page PDF page 2: click-to-visible **74.8 ms**, `displayBuildMs`
  1.0 ms, `rasterMs` 71.3 ms, PS page-content fetch 249.9 ms (unchanged
  on-demand/sidebar behaviour).

Remaining page-175 display build cost is dominated by parsing the page's seven
embedded Type1 programs (about 190 KB of PFA data) and the shared page-resource
setup rather than glyph outline generation; the raster path is a secondary
~11-14 ms.

## Lazy legacy-font parsing and content-addressed cache (2026-12-25)

Cold page-175 display build was dominated by `Font::from_dict_with_search`
parsing the seven embedded Type1 PFA programs (~190 KB) before the page ran.
The legacy Type1/CFF program cells are now lazy `OnceLock`s: page setup and
text-only/unused-font paths parse nothing, while encoding overlays, outline
generation and `render_face` resolve the program on first use.  Parsed
programs live in a bounded process-wide content-addressed cache keyed by
`kind + raw length + FxHasher64 + FNV-1a64` over the raw font bytes (64
entries / 4 MiB estimated, FIFO eviction); `clearCache("all")` and the new
`clear_legacy_font_cache()` clear it.  The Type1 hot path uses a byte-based
parser that avoids stet's repeated lossy full-header string conversions and
extra decrypt copy, falling back to stet for non-UTF-8 headers/errors and
verified field-for-field identical on bundled MM fixtures and all seven
page-175 PFA programs.

Native A/B on `hitchhikersguide.pdf` page 175 (interleaved 7 fresh-document
pairs, dev profile with `DEBUG=0`, `prepare_page(175)`):

- eager stet parse, no cache: median **58.15 ms**
- lazy + fast parser, cache cleared per sample: median **49.48 ms** (-8.7 ms,
  -14.9%)
- lazy + fast parser, shared process cache: median **41.17 ms** (-17.0 ms,
  -29.2%)

Cold `page_fonts_with_search` setup dropped from ~37-45 ms to ~17-22 ms
(only the two small fonts needing builtin encoding parse during setup), and
first parse of the four large hikers fonts dropped from ~18.9 ms to ~9.1 ms.
Browser cold jump on the integrated build (3 runs while the machine was
heavily loaded, load average ~24): click-to-visible **38.3-52.5 ms**, text
**51.6-66.6 ms**, `displayBuildMs` **24.4-35.1 ms**, `rasterMs`
**11.0-13.6 ms**; scanned page 2 was **87.9 ms** visible with 83.6 ms raster.
The browser run is load-noisy, so the native A/B above is the reliable
measurement of this change; the next cold-page display-build cost is still
page font/resource parsing under `clearCache("all")`.

## Tile cancellation and tiling-pattern screen crop (2026-12-25)

`render_cancelled()` is now checked at amortized row/chunk boundaries across
image decoding/output conversion, masks and matte compositing, stretch and
downscale passes, glyph/opaque/scalar blends, shading evaluation, tiling
replication, group/soft-mask/CMYK combines and path/clip construction.
`render_parallel` captures the caller's cancel handle and deadline into every
band worker and cancels siblings on the first failure; tests cover a single
large image, dense shading, tiling pattern and huge path deadline
(`cancellation_interrupts_*`, `parallel_render_propagates_cancel_and_deadline`).

`DrawOp::TilingPattern` now sizes its temporary screen to the clipped
device-space bbox of the fill instead of the full canvas (tile origins stay
anchored to the pattern matrix and the existing mask still clips output).  On
a 1600x1600 page with two masked pattern fills in a 100x100 bbox, 20 renders:
release **76.30 ms/render -> 43.48 ms/render** (~1.75x; debug 1201.84 ->
173.22 ms), while removing two full-page 10.24 MB temporary allocations per
render.

DCT staged/row-band IDCT remains unavailable through `jpeg-decoder` 0.3.2
(`scale()` is the only reduced decode path); codec-internal cancellation is
still atomic for JPEG/JPX/JBIG2/CCITT decode calls, though post-decode work and
JBIG2 output emission stop early.  A single tiny-skia scan-conversion call and
full-canvas soft/stencil/clip temporaries remain.

## Bbox-cropped render layers and shading borrow (2026-12-25)

`torcular-render` now bounds `Group`/`CmykGroup`/`SoftMask`/`StencilMask`
recursively in device space, intersects with the active `DeviceClip`/canvas,
renders cropped layers with an offset transform, composites only the
destination region using matching tiny-skia masks/blends, and copies raw
bytes back; regions covering >=90% of the canvas keep the full-canvas path.
General/stroked clip masks crop to their path/stroke-band bounds; knockout
children reuse marks/element/coverage buffers; sampled/mesh shading borrows
the texture slice instead of cloning a 4 MiB pixmap per draw.  An A/B test
switch proves byte-identical output across 11 new cases (120 render tests).

Temporary release microbenchmarks (1600x1200 canvas, single small target):
soft mask **32.14 -> 2.07 ms (15.6x)**, stencil mask **20.29 -> 1.82 ms
(11.1x)**, group **21.92 -> 1.71 ms (12.8x)**, general clip **2.93 -> 2.64 ms
(1.11x)**; sampled shading removes one 4 MiB texture clone (~0.145 ms/draw).
Remaining: DCT staged/row-band IDCT (codec limitation), codec-internal
cancellation, full-page temporaries for masks whose bbox is large, axial/radial
shading pixmaps per draw, per-glyph FreeType RGBA buffers, per-draw tiling
cells/tinted image clones, and unpooled small/stroke clip masks.

## Staged DCT, scratch pooling and native Windows build (2026-12-26)

- **Staged/row-band JPEG DCT**: `vendor/jpeg-decoder` (patched 0.3.2) adds
  `decode_with_bands(band_rows, sink)` and cancel callbacks polled at MCU
  rows/every 64 blocks/scan boundaries.  `torcular-render` uses 64-row bands
  for declared images ≥1M pixels, falling back to full decode on unsupported
  streams; byte-exact against `decode()` for baseline/progressive/multi-scan,
  sampling layouts and `scale()`.  A synthetic 4096x3072 4:2:0 baseline:
  full decode peak RSS delta ~55.3 MB / 49.5 ms release; staged ~0.6 MB /
  48.2 ms.  Progressive 2048x1536 release full 21.2 ms vs staged 13.3 ms;
  progressive and multi-scan streams still retain coefficient planes until
  EOI, and lossless staged decode rejects explicitly.  A 1 ms deadline on a
  4000x3000 grayscale JPEG cancels after ~1.06 ms release.
- **Thread-local scratch pool**: a 16 MB/buffer, 24 MB-retained (8 entries)
  `ScratchPixmap` pool feeds axial/radial shading rasters, FreeType glyph RGBA
  buffers (`GlyphBitmapRef` + `glyph_bitmap_mm_into`), tinted-image copies,
  tiling cells, soft-mask/group/CMYK/stencil/stroke-clip temporaries.
  Tests: render 123 default / 124 `freetype-text` + 12 DCT, freetype 8.
- **Browser latency** after rebuilding/deploying wasm (headless worker
  measurements during load ~9): page 175 cold click-to-visible **37.7 ms**
  (text 45.1 ms), worker render 32.6 ms = display build 20.2 ms + raster
  10.8 ms; scanned 331-page PDF page 2 visible **77.4 ms** (raster 71.3 ms).
  The `wasm-opt -Oz --converge` bundle (built with `--profile wasm-size`, `opt-level = "z"`) is **8.4 MB** (shaping/VM additions included; bundled fonts/CMaps and runtime JS are Brotli-compressed and decoded lazily; Adobe UCS2 tables are shared with lopdf).
- **Native Windows**: `cargo build --release --target
  x86_64-pc-windows-gnu -p torcular-cli --bin torcular` now links to a 21 MB
  PE32+ exe with a generated MinGW `libstdc++` import library (5933 exports
  from `libstdc++-6.dll`); CI native job builds the release CLI and runs
  content/render lib tests on `windows-latest`.  macOS is explicitly
  unsupported (no native build/SDK/CI job).

## Large-layer cropping and scratch mask/vector reuse (2026-12-26)

`bounded_layer_region`/`group_device_bounds` no longer expand regions above
90% of the canvas back to full canvas: only an exact full-canvas rectangle
skips translation, while large partial layers crop to their exact device
bbox.  Canvas-region copies and cropped masks use pooled `ScratchPixmap`/
`ScratchMask` buffers; stencil coverage, cropped stroke/general clip masks and
combined clip masks reuse `ScratchMask`, and glyph-run shift/coverage scratch
vectors are pooled thread-locally.  New pixel-parity tests compare cropped
output with forced full-canvas layers for large soft masks, general/stroke
clips, tinted SMask images, nested groups and knockout groups (render 129
default / 130 `freetype-text`, plus 12 DCT tests).  Remaining temporary
allocations: exact-full-canvas layers/clips necessarily allocate their buffer,
and tiny-skia scan conversion still owns its internal mask allocation.

## Wave 7: scaled DCT, ICC caches and VM frame reuse (2026-12-26)

- **Scaled DCT decode**: `vendor/jpeg-decoder` adds `DecodeScale`
  (`Full`/`Half`/`Quarter`/`Eighth`, ceil dimensions) and `scale_to_fit`;
  `torcular-render` uses it in `decode_jpeg` and staged `decode_jpeg_with_bands`
  when `with_image_decode_cap` is active, falling back to 1/8 plus the existing
  box post-pass when a cap is smaller than 1/8.  Uncapped/full-resolution
  pixels are unchanged.  A 4000x3000 4:2:0 photo at cap=1024: old `scale()`
  cover decode produced 2000x1500 RGB24 (9 MB; RGBA transient 12 MB, 26.5 ms
  best); `scale_to_fit` produces 1000x750 (RGBA 3 MB, 21.6 ms); uncapped
  path is 4000x3000 (48 MB RGBA, 108.9 ms).  Progressive/multi-scan streams
  still keep i16 coefficient planes until EOI; lossless scaling is rejected.
- **ICC caches**: `torcular-display::icc_cache` adds exact Gray 256-entry
  tables, shared Matrix/TRC linearization/matrix tables, allocation-free LUT
  evaluation and 4096-slot lock-free exact memo caches for 8-bit RGB/CMYK LUT
  transforms.  Release microbenchmarks: 1M repeated RGB LUT 415.0 -> 5.88 ms,
  Matrix/TRC 112.2 -> 27.2 ms, Gray 73.1 -> 1.48 ms, CMYK 200k repeated
  112.1 -> 17.4 ms; unique-colour RGB 200k 84.6 -> 77.6 ms (miss path gains
  from allocation removal).  Float inputs and CMYK group links bypass the
  8-bit memo.
- **VM PDF frame reuse**: bounded per-invocation LRU caches (64 Form XObject,
  256 Type3 CharProc keys with resource/soft-mask/depth/dependency variants)
  replace repeated lowering.  Synthetic 400 forms: 127.8 -> 9.2 ms lowering
  and 257,897 -> 18,599 encoded bytes; 4000 Type3 glyphs: 1069.5 -> 93.2 ms
  and 2,081,774 -> 210,328 bytes.  Caches are not shared across pages yet;
  CTM-anchored patterns/shadings/soft masks still need variants.
- **Bundle**: wasm release rebuilt at 16 MiB (was 15 MiB after scaled-DCT,
  scripting and safety additions); T7 manifest regenerates/checks with the
  new module.
