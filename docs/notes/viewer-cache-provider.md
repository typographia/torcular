# Viewer JS CacheProvider

The browser viewer never talks to IndexedDB directly.  Persistence goes
through a small JS `CacheProvider` interface, so a host can replace the storage
backend without touching the viewer or the wasm VM.  The reference thumbnail
cache is one user of this generic flat key/value store.

## Interface

All methods are async and may return `null`/`false` when the backend is
unavailable.  Values must be structured-cloneable.

```ts
interface CacheProvider {
  get(key: string): Promise<unknown | null>;
  getMany(keys: string[]): Promise<(unknown | null)[]>;
  set(key: string, value: unknown): Promise<boolean>;
  delete(key: string): Promise<boolean>;
  clear(prefix?: string): Promise<boolean>;
  stats(prefix?: string): Promise<{ available: boolean; entries: number; bytes: number }>;
}
```

`getMany` is a batch operation: one IndexedDB transaction or one remote
request for a batch of keys.  A custom provider may omit `getMany`; the viewer
falls back to `Promise.all(keys.map(get))`.  There are no store arguments:
prefixes are a caller convention.  For example the thumbnail cache uses:

```text
thumbnails|<sourceKey>|<page>|<width>
```

`sourceKey` is `file:name:size:lastModified` for a picked file or `url:<url>`
for a URL.  A thumbnail value is `{ width: number, height: number, data:
Uint8Array }` (RGBA).

Page content and page snapshots reuse the same provider with their own
prefixes (see `crates/torcular-web/examples/ps-page-cache.js`):

```text
ps-content|<sourceKey>|<side>|<page>    # serialized PSPC v13 PageContent bytes
ps-snapshot|<sourceKey>|<side>|<page>   # serialized PSPS v11 PageSnapshot bytes
```

`side` is `original` or `translated`.  Values are `Uint8Array`; the viewer
exposes `viewer.pageContentCache.getContent/putContent/getSnapshot/putSnapshot`
as thin wrappers over `state.cacheProvider`, so page-jump caching shares the
same IndexedDB/memory backend, prefix-scoped `stats()`/`clear()` and host
provider replacement as thumbnails.

`TorcularDocument.pageContent(page)` returns minimal `PSPC` v13 bytes for a
1-based PDF page (content lowered to the VM with resolved page fonts/images).
Lazy/ranged documents resolve the page closure first, so PS mode can keep
random access; XObject terminal image codecs/masks are predecoded through
`torcular_render::CpuImageRasterizer` into raw RGBA image specs.  The dual-VM
page-jump scheduler is created per
document revision:

```js
const scheduler = viewer.createPageScheduler(() => new TorcularPsVm(), {
  revision: 7,
});
await scheduler.compilePage(3, pagePostScript, 'original', 0); // minimal PSPC
await scheduler.loadPage(3, 'original');                       // restores cached content
await scheduler.savePage(3, 'translated', { full: true });     // full resume snapshot
scheduler.invalidate(8);                                       // drop revision-7 entries/VMs
```

Each side owns an independent VM; keys include `sourceKey|side|page` plus the
revision and an invalidation epoch.  `savePage` defaults to the minimal
`pageProgramContent` (page PS + context); pass `{ full: true }` only for pages
that depend on prior VM stacks/dicts/save state.

The viewer now wires this scheduler into the page-jump render path: opening
`viewer.html?ps=1` (or `?render=ps`) sends `page-content` requests to the
worker, receives `PSPC` bytes plus crop-box/rotation geometry, restores the
cached page into the main-thread `TorcularPsVm` through
`createPageJumpScheduler`, and paints the drained host-command stream with
`ps-renderer.js` on Canvas2D.  Cache hits skip the worker request.  The
worker remains the owner of the parsed document and the selectable text/link
layers; the default viewer mode is still worker rasterisation.

`createPsPagePipeline` in `ps-page-cache.js` wraps the scheduler with a
two-stage prepare/render queue: cache-read or worker-fetch PSPC bytes with
bounded background prefetch concurrency (deduped per page), then restore and
render serially per VM side.  Interactive jumps (priority 0) take a reserved
prepare slot and cancel queued lower-priority prefetch work for other pages;
jumping to an in-flight prefetch upgrades it without refetching.  `invalidate`
bumps the epoch, cancels queued/in-flight work and prevents stale fetches from
writing the cache.  Timing metrics (`cacheMs`, `fetchMs`, `storeMs`,
`restoreMs`, `renderMs`, `totalMs`) are exposed as `viewer.psMetrics()`,
`debugSnapshot().psMetrics`, history and `ps.jump.*` / `ps.prefetch.*` debug
registers.  The viewer prefetches neighbour pages through this pipeline when
`prefetchPages` is enabled.  `tools/bench-ps-page-jump.mjs` drives the real
wasm viewer in headless Chrome, verifies painted page pixels and records
cold/warm jump and worker-raster timings.

A page whose PSPC fetch, restore or render fails is marked as a PS fallback:
the viewer cancels pending PS work for it, deletes its cached PSPC, replaces
the canvas with a fresh placeholder and renders the page through the existing
worker raster path while preserving the text/link layers.  Later jumps and
prefetches skip PS for that page, so unsupported pages do not retry forever.
`viewer.psMetrics().fallback` reports `pagesFallback`, `retriesBlocked`,
`lastPage`, `lastError`, `lastPhase` and the failed page list; the same values
appear as `ps.pages_fallback` and `ps.fallback.*` debug registers.

The default provider (`IndexedDbCacheProvider` in
`crates/torcular-web/examples/cache-provider.js`) uses the `kv` object store in
the `torcular-viewer-kv` database.  `createCacheProvider()` falls back to
`MemoryCacheProvider` when `indexedDB` is unavailable.

## Host controls

```js
const viewer = window.torcularViewer;

// Flat K/V; the caller owns key prefixes.
const key = `thumbnails|${sourceKey}|${page}|${width}`;
await viewer.cache.get(key);
await viewer.cache.getMany([key1, key2, key3]);
await viewer.cache.set(key, value);
await viewer.cache.delete(key);
await viewer.cache.clear('thumbnails|'); // prefix-scoped clear
await viewer.cache.stats('thumbnails|'); // prefix-scoped stats

// Replace the provider.  get/set/delete/clear/stats are required; getMany is
// optional.
viewer.setCacheProvider(myProvider);
viewer.getCacheProvider();

// Thumbnail-specific convenience wrapper over the same provider
await viewer.thumbnailCache.stats();   // prefix-scoped stats
await viewer.thumbnailCache.clear();
viewer.thumbnailCache.setEnabled(false); // controls reads/writes, not deletion
```

Replacing the provider does not migrate existing data.  The next lookup uses
the new provider; old entries remain in the previous backend until that backend
is cleared.

## Custom provider example

A provider can use OPFS, a remote object store, or another browser storage API.
It only has to preserve the structured-clone value contract.  A small in-memory
provider is enough to start:

```js
const values = new Map();
const cacheProvider = {
  async get(key) {
    return values.get(key) ?? null;
  },
  async getMany(keys) {
    return keys.map((key) => values.get(key) ?? null);
  },
  async set(key, value) {
    values.set(key, value);
    return true;
  },
  async delete(key) {
    return values.delete(key);
  },
  async clear(prefix = '') {
    for (const key of [...values.keys()]) {
      if (!prefix || key.startsWith(prefix)) values.delete(key);
    }
    return true;
  },
  async stats(prefix = '') {
    let entries = 0;
    let bytes = 0;
    for (const [key, value] of values) {
      if (prefix && !key.startsWith(prefix)) continue;
      entries += 1;
      bytes += value?.data?.byteLength || 0;
    }
    return { available: true, entries, bytes };
  },
};
window.torcularViewer.setCacheProvider(cacheProvider);
```

For byte-oriented backends such as CacheStorage, serialize the thumbnail
`{width, height, data}` value explicitly and reconstruct the same shape in
`get()`/`getMany()`.  A provider may return `bytes: 0` when the backend cannot
estimate size.

## Relationship to the wasm cache

The CacheProvider is **JS-side** storage.  It removes thumbnail payloads from
wasm VM memory and avoids repeated `page_thumbnail()` calls on a cache hit.  It
does not change the wasm document caches (`setCacheLimits`, `clearCache`,
`displayPages`, `displayBytes`, etc.); those remain controlled through
`window.torcularViewer.setCacheLimits` / `clearCache` and are reported by
`debug.snapshot().worker`.

## Tests

```bash
node --test \
  crates/torcular-web/tests/cache-provider.test.mjs \
  crates/torcular-web/tests/render-queue.test.mjs
```

The tests cover flat K/V batch reads, prefix-scoped clear/stats and the
priority queue used for jump rendering.

## Diagnostics

`window.torcularViewer.debug.snapshot()` includes
`thumbnailCache: { available, entries, bytes }` from the active provider, and
`thumbnailCache` counters in the viewer register list.  See
`docs/notes/viewer-debug-registers.md` for the complete register and snapshot
schema.
