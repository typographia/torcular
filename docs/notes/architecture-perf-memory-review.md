# Performance / memory architecture review and parallel markers

> 2026-12-22.  Follow-up to `wasm-performance.md`; covers what to cache, what
> to release, what can run in parallel and how abnormal PDFs are contained.

## Current cache boundary (what stays alive in the wasm viewer)

| cache | bound | why it stays |
|---|---|---|
| `DisplayCache` (parsed `DisplayList`) | 4 pages / 48 MB | Content interpretation + font/image resource parsing is the expensive part; reused by tiles, bands, zoom and text/selection queries |
| `ImageCache` (content XObject parse) | 4 MB / 256 entries | Avoids re-decompressing and re-parsing the same image XObject across pages; decoded pixels live in the renderer's decoded-image cache |
| `FontCache` (parsed `Font`) | 256 entries / 8 MB (new) | Re-parsing embedded font programs, CMaps and widths per page is expensive; bounded so subset-heavy books cannot pin every program |
| `TextCache` / text-items cache | 8 pages / 8 MB, 4 item pages | Search and the DOM text layer rebuild parsing/layout per page; small relative to page rasters |
| `RasterCache` | one full page (<= 48 MB) | Kept only for the tiled path, where re-walking the page per tile is costly; full-page single-tile renders now skip it and release stale rasters first |
| decoded-image / glyph / clip-mask renderer caches | built-in budgets | Hot GPU/CPU blit reuse; clip masks keyed by local device geometry, glyph masks by face+gid+fill |

Key policy: parse-derived state is cached; full-resolution pixel output is
not retained when the caller already owns the destination (canvas/JS buffer).
`clearCache("images"|"text"|"display"|"raster"|"all")` and `forgetPage` remain
the explicit eviction hooks; `debugStats()` reports display/image/text/raster/
font byte counts.

## Allocation / architecture opportunities

- **Tile/pixmap compaction** (done): `render_tile` compacts the padded raster
  in place instead of allocating a second tile buffer; full-page tile skips
  the raster-cache hand-off.
- **Terminal image decode ownership**: `decode_image_*` returns owned `Vec<u8>`
  / `Pixmap`; premultiply and flatten scans are skipped when alpha cannot exist
  and done in place otherwise.  JPEG/JPX/JBIG2 decoders still produce a full
  source-sized RGBA buffer before scaling; tiled/strip decoding would lower
  transient peak for huge scanned pages (jpeg-decoder 0.3 has no scaled IDCT).
- **Display list memory** is dominated by 112-byte `DrawOp`s plus
  `ImageData` payloads (`10228056` p5: 12.4 MB for 9,236 image XObjects and
  18,832 clips).  Images and clips are already `Arc`/boxed and deduplicated;
  further gains would need a variable-length op encoding or on-demand image
  XObject parsing for unused resources (not helpful for pages where every
  resource is painted, but useful for resource-heavy cover pages).
- **Font cache**: parsed fonts are retained by object id across pages; raw
  `font_data`/`type1_data` are `Arc<Vec<u8>>` shared with display ops, and the
  cache now has a byte cap.  Hit rate is highest for books with repeated font
  dictionaries; retaining a single >8 MB program is deliberately refused.

## Parallel markers

These units are independent and can be split once wasm threads (COOP/COEP
`SharedArrayBuffer` + `Atomics`) or a multi-worker pool is enabled; the
current single-thread wasm path runs them serially.

1. **Page display-list build** (`page_display_list` / `Interpreter::run_page`)
   is independent per page.  Prefetch the next/previous page on a second
   worker/thread once the requested page is cached; caches would need
   per-thread layers merged on completion (the content `FontCache`/
   `ImageCache` and renderer memo tables are thread-local today).
2. **Horizontal bands / tiles within one page** (`render_parallel` already
   splits native bands; `RenderJob` schedules progressive bands).  The wasm
   worker processes bands serially; a wasm thread pool or parallel Web Workers
   with a shared display list can rasterise bands concurrently, with the
   order-preserving stitch done by the compositor.
3. **Image decode + colour conversion** inside a page's display build or
   tile render (p5 has 9,236 independent image XObjects; JPEG/JPX/JBIG2
   decoders already use SIMD).  Independent per image; merge order is
   irrelevant because each result is keyed by XObject identity.
4. **Glyph outline extraction / text layout** per text run/glyph is
   independent within a page; glyph caches (`GLYPH_CACHE`, outline
   interning) are the only shared state.
5. **Text extraction / search pages** in `search_hits_impl` are independent
   pages; a worker pool can run pages in parallel and merge hits by page.
6. **Thumbnail sidebar generation** is independent per page, but should stay
   behind the foreground page render queue.

## Abnormal-PDF containment (current + gaps)

- Display-list parsing bounds recursion (Form XObject depth, Type3 depth),
  resource interning (64 dictionaries), image decode budgets (bytes + pixel
  area), stream decompression limits, and timeout checks in image/glyph
  loops (`render_cancelled`).
- `render_tile_with_deadline` wraps tile rendering in
  `with_render_deadline`; `RenderJob::cancel` stops between bands;
  `worker.js` serialises CPU-heavy jobs and ignores renders cancelled before
  they start, so one bad page does not block queued search/text messages.
- Gap: worker tile/region/preview renders now pass a 30 s wall-clock
  deadline (`renderRegionWithDeadline` / `renderTileWithDeadline`), and the
  same deadline now reaches content's Type-4 shading sampling (plus a 100M
  instruction budget per shading parse), so pathological Type 4 programs are
  skipped instead of stalling display-list construction.  The general
  content interpreter operator loop (`preparePage`) still has no deadline
  check; adding one would bound other pathological pages before rasterisation
  starts; keep the existing `with-memory-limit.sh` / subprocess timeouts
  around corpus runs.
  A 60-file malformed corpus smoke test rendered without hangs, crashes or
  signal exits (2026-12-22).
