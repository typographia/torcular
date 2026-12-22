# Viewer debug registers and resource counters

Status: implemented on the reference viewer (`crates/torcular-web/examples/viewer.js`
and `examples/worker.js`).  This document is the contract for the JS host
debug surface; `README.md` keeps only a short entry point.

The registers are **named**, not numeric addresses.  Numeric addresses are
brittle across builds and do not document units or write semantics; named
registers are readable in DevTools and can be versioned individually.  The
`read`/`write` methods are the register bus; `registers()` and `snapshot()` are
the batch/debug views.

## Access

```js
const viewer = window.torcularViewer;

// Named register bus
viewer.debug.registers();
viewer.debug.read(name);
viewer.debug.write(name, value);

// Full snapshot (viewer + worker + wasm + thumbnail cache)
await viewer.debug.snapshot();

// Alias for the same object
window.torcularDebug === viewer.debug;
```

`window.torcularViewer` is available after `viewer.js` loads.  It is not the
wasm `TorcularDocument` API; it is the browser viewer host API.  The wasm
document remains reachable through the worker, and its `debugStats()` is
included in `snapshot().worker`.

## Control registers (read/write)

| Register | Type | Default | Write semantics |
|---|---|---|---|
| `prefetch.pages` | integer | `4` | Clamped to `0..32`; controls the number of pages after the current page that `prefetchFollowing()` requests. Takes effect on the next prefetch decision. |
| `render.deadline_ms` | positive number | `30000` | Sent as `deadlineMs` on subsequent render requests. The worker falls back to 30000 if the value is absent/invalid. Does not change a render already in flight. |
| `thumbnail.kv` | boolean | `true` | Enables/disables IndexedDB thumbnail cache reads and writes. Does not delete existing entries; use `thumbnailCache.clear()` for that. |
| `trace.render` | boolean | `false` | When true, `console.debug` records completed page renders with page/size. |
| `trace.thumbnail` | boolean | `false` | When true, `console.debug` records thumbnail cache hits and worker thumbnail renders. |
| `cache.mode` | `'persistent' \| 'window'` | `'persistent'` | Calls `setCachePolicy({mode, maxPages: currentMaxPages})`. Any value other than `'window'` maps to `'persistent'`. |
| `cache.max_pages` | integer | `10` | Calls `setCachePolicy({mode:'window', maxPages: value})` (minimum 1). Only meaningful in `window` mode. |

`cache.provider` is a **read-only** string naming the active JS cache provider
class (for example `IndexedDbCacheProvider` or `MemoryCacheProvider`); use
`viewer.setCacheProvider()` to change it.

Examples:

```js
viewer.debug.write('prefetch.pages', 8);
viewer.debug.write('render.deadline_ms', 15000);
viewer.debug.write('trace.render', 1);
viewer.debug.write('cache.mode', 'window');
viewer.debug.write('cache.max_pages', 6);
await viewer.thumbnailCache.setEnabled(false);
```

## Read-only counters

These are incremented by the viewer and cannot be changed through `debug.write`.

| Counter | Meaning |
|---|---|
| `render.requested` | Render messages posted to the worker, including forced/high-priority re-requests. |
| `render.done` | Page `done` messages accepted by the viewer. |
| `render.cancelled` | Page `cancelled` messages accepted by the viewer. |
| `thumbnail.requested` | Thumbnail requests initiated by the viewer (before cache lookup). |
| `thumbnail.cache_hits` | Thumbnail served from IndexedDB without a worker request. |
| `thumbnail.cache_misses` | Thumbnail cache lookup missed; worker render requested. |
| `thumbnail.rendered` | Thumbnail payloads received from the worker and drawn. |
| `page_cache.released` | Page bitmaps explicitly released (host API or `window` cache policy). |
| `preview.shown` | Cached thumbnail previews painted over pages that were not fully rendered yet. |
| `preview.last_ms` | Wall-clock time to paint the most recent cached preview (thumbnail lookup + `putImageData`). |

Counters start at zero for each document/reload.  Worker counters in
`debug.snapshot().worker.counters` have a separate lifetime (worker process)
and include render starts/dones/cancels/superseded requests, thumbnail starts/
dones and GPU page copies.

## Snapshot schema

`await viewer.debug.snapshot()` returns:

```ts
{
  viewer: {
    pages: number;
    page: number;                 // current page, 1-based
    zoom: number;                 // 1.0 = 100%
    rotation: number;             // current page CSS rotation
    renderedPages: number;
    pendingPages: number[];
    visiblePages: number[];
    renderedThumbs: number;
    renderGeneration: number;
  };
  registers: Record<string, number | boolean | string>;
  counters: Record<string, number>;
  worker: WorkerStats | null;
  thumbnailCache: { available: boolean; entries: number; bytes: number };
}
```

`worker` is `null` before a document is open.  Otherwise it is the response
from the viewer's `stats` message and contains both viewer-side and wasm-side
information:

### `worker` (viewer + wasm)

The existing wasm `TorcularDocument.debugStats()` fields are preserved:

`fileBytes`, `fetchedBytes`, `windowBytes`, `displayPages`, `displayBytes`,
`previewDisplayPages`, `previewDisplayBytes`, `imageCacheBytes`, `textPages`,
`textBytes`, `displayMaxPages`, `displayMaxBytes`, `textMaxPages`,
`textMaxBytes`, `imageCacheBudget`, `rasterBytes`, `fontEntries`, `fontBytes`.

`previewDisplayPages`/`previewDisplayBytes` are the separate bounded cache of
display lists that thumbnail rendering already parsed, reused by a later
full-page render.  It is distinct from the four-page active display cache.

The worker adds:

| Field | Meaning |
|---|---|
| `liveCanvases` | Page canvases with a non-zero backing store. |
| `canvasBytes` | Sum of page canvas RGBA bytes (`width * height * 4`). |
| `wasmMemoryBytes` | Current wasm linear memory size. |
| `gpu` | GPU surface pool snapshot; see below. |
| `counters` | Worker lifetime counters; see below. |
| `queue` | `{pending, active, priorities}` for the priority CPU queue. |
| `renderedPages`, `thumbnailCanvases`, `textSpans` | Viewer DOM counts added by `window.torcularStats()`. |
| `pendingPages`, `visiblePages` | Viewer state added by `window.torcularStats()`. |

### GPU resource pool (`worker.gpu`)

The viewer renders into one reusable surface per renderer rather than creating
a WebGL2 context per page (browsers cap active WebGL contexts, typically at
around 16, and losing the oldest context makes persistent page bitmaps blank).

| Field | Meaning |
|---|---|
| `contexts` | GPU contexts actually created in this worker. Normally `1` for WebGL. |
| `acquires` / `releases` | Render borrows from the pool. They increment once per render attempt, including cancellation paths. |
| `renders` | Pages successfully copied out of the GPU surface. |
| `kinds` | Active backend kinds, e.g. `['webgl']`. |
| `slots` | Pool slots currently allocated (one per renderer kind used). |
| `maxContexts` | Pool bound (`2`: WebGL/WebGPU). |

### Worker counters (`worker.counters`)

`renderStarted`, `renderDone`, `renderCancelled`, `renderSuperseded`,
`thumbnailStarted`, `thumbnailDone`, `gpuCopies`.

`renderSuperseded` increments when a newer render token replaced a queued
render, which is expected during fast page jumps.

### Priority queue (`worker.queue`)

`pending` is the number of queued CPU jobs, `active` says whether one is
running, and `priorities` lists the queued priorities (lower runs first:
interactive jump `0`, visible page `2`, prefetch `5`, text `15`, thumbnails
`20`).

## Thumbnail K/V cache

The JS host owns the thumbnail cache; it is not retained in wasm VM memory.
Storage is provided by the host-pluggable JS `CacheProvider`
(`window.torcularViewer.setCacheProvider`); the default is IndexedDB.  Keys
include the caller-owned prefix:

```text
thumbnails|<sourceKey>|<page>|<width>
```

`sourceKey` is `file:name:size:lastModified` for a picked file or `url:<url>`
for a URL.  Cached values are `{width, height, data: Uint8Array}` RGBA thumbnails.
A hit is drawn directly and does not enter the worker CPU queue.

| API | Result |
|---|---|
| `await viewer.thumbnailCache.stats()` | `{available, entries, bytes}`; `available:false` when IndexedDB is unavailable. |
| `await viewer.thumbnailCache.clear()` | Deletes all thumbnail entries. |
| `viewer.thumbnailCache.setEnabled(bool)` | Same control as `thumbnail.kv`; returns the new boolean. |

The active provider controls quota and durability; the default IndexedDB
backend survives reloads for the same source key.  Changing the file
name/size/mtime or URL yields a new key.  The viewer still keeps its in-memory
thumbnail canvas cache to a bounded `THUMB_RETENTION` (64) and re-requests
evicted thumbnails from the provider.  `CacheProvider.getMany()` lets a batch
of visible thumbnails use one IndexedDB transaction.  See
`docs/notes/viewer-cache-provider.md`.

## Host cache API (page bitmaps)

These are not debug registers but the related host controls:

```js
viewer.setCachePolicy({ mode: 'persistent' });        // default
viewer.setCachePolicy({ mode: 'window', maxPages: 8 });
viewer.getCachePolicy();
viewer.releasePage(12);
viewer.releaseAllPages();
viewer.clearCache('display');                         // wasm caches
viewer.setCacheLimits({ displayPages, displayBytes, textPages, textBytes, imageBytes });
viewer.stats();                                       // same as window.torcularStats()
```

`persistent` keeps rendered page bitmaps until document close; `window` uses
the bounded render window.  `releaseAllPages` and `clearCache` are explicit
host actions and are reflected in `page_cache.released` / worker stats.

## Regression checks

```bash
node --test crates/torcular-web/tests/render-queue.test.mjs \
  crates/torcular-web/tests/cache-provider.test.mjs
```

The priority-queue test pins the jump-before-prefetch ordering; the cache
provider test pins flat K/V, `getMany` and prefix-scoped `clear`/`stats`.

## Compatibility rules

- New controls must be added to `registers()`, `debugRead()`, `debugWrite()` and
  the README table together.
- Read-only counters must not accept writes; unknown names throw.
- Values have units in their names where it matters (`_ms`, `_bytes`, `pages`).
- `snapshot()` is a debugging projection, not a stable wire protocol; the
  stable host controls are the named `read`/`write` registers and the
  thumbnail cache methods above.
