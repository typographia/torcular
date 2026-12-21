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
