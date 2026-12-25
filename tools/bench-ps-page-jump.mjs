#!/usr/bin/env node
// End-to-end benchmark/verification for the viewer PS page-jump path.
//
//   node tools/bench-ps-page-jump.mjs [--pdf FILE] [--target N] [--json]
//                                     [--skip-worker] [--chrome PATH]
//
// Serves crates/torcular-web/examples over a throwaway HTTP server, launches a
// headless Chrome with a fresh profile, opens viewer.html with ?ps=1&file=...,
// and measures real cold/warm page jumps from viewer.psMetrics().  The default
// PDF is the 5-page hello_world_rotated.pdf fixture (all pages lower to PSPC).
// A default worker-raster jump is measured too when --skip-worker is absent.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const EXAMPLES = path.join(ROOT, 'crates/torcular-web/examples');
const DEFAULT_PDF = path.join(ROOT, 'crates/torcular-web/tests/fixtures/hello_world_rotated.pdf');

function parseArgs(argv) {
  const options = {
    pdf: DEFAULT_PDF,
    target: 2,
    chrome:
      process.env.CHROME ||
      (fs.existsSync('/usr/bin/google-chrome') ? '/usr/bin/google-chrome' : 'google-chrome'),
    json: false,
    skipWorker: false,
    timeoutMs: 45000,
    psConcurrency: 0,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--pdf') options.pdf = path.resolve(argv[++index]);
    else if (arg === '--target') options.target = Number(argv[++index]);
    else if (arg === '--chrome') options.chrome = argv[++index];
    else if (arg === '--skip-worker') options.skipWorker = true;
    else if (arg === '--json') options.json = true;
    else if (arg === '--timeout') options.timeoutMs = Number(argv[++index]);
    else if (arg === '--ps-concurrency') options.psConcurrency = Number(argv[++index]);
    else if (arg === '--help' || arg === '-h') {
      console.log('usage: node tools/bench-ps-page-jump.mjs [--pdf FILE] [--target N] [--json] [--skip-worker] [--chrome PATH] [--ps-concurrency N]');
      process.exit(0);
    } else {
      throw new Error(`unknown argument ${arg}`);
    }
  }
  if (!options.skipWorker && options.target < 1) options.target = 2;
  return options;
}

function mimeFor(file) {
  if (file.endsWith('.html')) return 'text/html; charset=utf-8';
  if (file.endsWith('.js') || file.endsWith('.mjs')) return 'text/javascript; charset=utf-8';
  if (file.endsWith('.wasm')) return 'application/wasm';
  if (file.endsWith('.pdf')) return 'application/pdf';
  if (file.endsWith('.css')) return 'text/css; charset=utf-8';
  if (file.endsWith('.json')) return 'application/json';
  if (file.endsWith('.png')) return 'image/png';
  if (file.endsWith('.svg')) return 'image/svg+xml';
  return 'application/octet-stream';
}

function startServer(pdfPath) {
  const server = http.createServer((req, res) => {
    try {
      const url = new URL(req.url, 'http://127.0.0.1');
      if (url.pathname === '/favicon.ico') {
        res.writeHead(204);
        res.end();
        return;
      }
      let file;
      if (url.pathname === '/__fixture__.pdf') {
        file = pdfPath;
      } else {
        const relative = decodeURIComponent(url.pathname).replace(/^\/+/, '');
        file = path.resolve(EXAMPLES, relative || 'viewer.html');
        if (!file.startsWith(EXAMPLES + path.sep) && file !== EXAMPLES) {
          res.writeHead(403);
          res.end('forbidden');
          return;
        }
      }
      let stat;
      try {
        stat = fs.statSync(file);
      } catch {
        res.writeHead(404);
        res.end('not found');
        return;
      }
      if (stat.isDirectory()) {
        res.writeHead(404);
        res.end('not found');
        return;
      }
      const headers = {
        'Content-Type': mimeFor(file),
        'Accept-Ranges': 'bytes',
        'Cache-Control': 'no-store',
      };
      const range = req.headers.range;
      let start = 0;
      let end = stat.size - 1;
      let status = 200;
      if (range) {
        const match = /^bytes=(\d*)-(\d*)$/.exec(range);
        if (match) {
          if (match[1] === '') {
            const suffix = Number(match[2]) || 0;
            start = Math.max(0, stat.size - suffix);
          } else {
            start = Number(match[1]);
          }
          if (match[2] !== '' && match[1] !== '') end = Math.min(end, Number(match[2]));
          if (start > end || start >= stat.size) {
            res.writeHead(416, { 'Content-Range': `bytes */${stat.size}` });
            res.end();
            return;
          }
          status = 206;
          headers['Content-Range'] = `bytes ${start}-${end}/${stat.size}`;
        }
      }
      headers['Content-Length'] = String(end - start + 1);
      res.writeHead(status, headers);
      if (req.method === 'HEAD') {
        res.end();
        return;
      }
      fs.createReadStream(file, { start, end }).pipe(res);
    } catch (error) {
      res.writeHead(500);
      res.end(String(error?.message ?? error));
    }
  });
  return new Promise((resolve, reject) => {
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      resolve({ server, port: server.address().port });
    });
  });
}

function freePort() {
  return new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.on('error', reject);
    probe.listen(0, '127.0.0.1', () => {
      const { port } = probe.address();
      probe.close(() => resolve(port));
    });
  });
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitFor(description, fn, timeoutMs = 45000, intervalMs = 40) {
  const deadline = Date.now() + timeoutMs;
  let lastError = null;
  while (Date.now() < deadline) {
    try {
      const value = await fn();
      if (value) return value;
    } catch (error) {
      lastError = error;
    }
    await sleep(intervalMs);
  }
  throw new Error(`timeout waiting for ${description}${lastError ? `: ${lastError.message}` : ''}`);
}

async function launchChrome(chromePath) {
  const port = await freePort();
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'torcular-ps-bench-'));
  const child = spawn(
    chromePath,
    [
      '--headless=new',
      '--no-sandbox',
      '--disable-dev-shm-usage',
      '--disable-gpu',
      '--disable-background-networking',
      '--disable-default-apps',
      '--disable-extensions',
      '--no-first-run',
      '--no-default-browser-check',
      '--mute-audio',
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${profile}`,
      'about:blank',
    ],
    { stdio: ['ignore', 'ignore', 'pipe'] },
  );
  let stderr = '';
  child.stderr.on('data', (chunk) => {
    stderr += String(chunk);
  });
  try {
    const target = await waitFor(
      'Chrome DevTools target',
      async () => {
        const response = await fetch(`http://127.0.0.1:${port}/json/list`);
        if (!response.ok) return null;
        const list = await response.json();
        return list.find((entry) => entry.type === 'page' && entry.webSocketDebuggerUrl) || null;
      },
      20000,
      100,
    );
    return { child, profile, port, target, stderr: () => stderr };
  } catch (error) {
    child.kill('SIGKILL');
    fs.rmSync(profile, { recursive: true, force: true });
    throw new Error(`${error.message}\nChrome stderr:\n${stderr}`);
  }
}

async function connectCdp(wsUrl) {
  const socket = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = (event) => reject(new Error(`CDP websocket error: ${event.message || 'failed'}`));
  });
  let nextId = 1;
  const pending = new Map();
  const handlers = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(String(event.data));
    if (message.id) {
      const waiter = pending.get(message.id);
      if (!waiter) return;
      pending.delete(message.id);
      if (message.error) waiter.reject(new Error(`${waiter.method}: ${message.error.message}`));
      else waiter.resolve(message.result);
      return;
    }
    for (const handler of handlers.get(message.method) || []) handler(message.params);
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++;
      pending.set(id, { resolve, reject, method });
      socket.send(JSON.stringify({ id, method, params }));
    });
  const on = (method, handler) => {
    let list = handlers.get(method);
    if (!list) {
      list = [];
      handlers.set(method, list);
    }
    list.push(handler);
  };
  const evaluate = async (expression, { awaitPromise = true } = {}) => {
    const result = await send('Runtime.evaluate', {
      expression,
      awaitPromise,
      returnByValue: true,
      userGesture: true,
    });
    if (result.exceptionDetails) {
      const details = result.exceptionDetails;
      throw new Error(
        `page evaluate failed: ${details.exception?.description || details.text || 'unknown'}`,
      );
    }
    return result.result?.value;
  };
  return {
    send,
    on,
    evaluate,
    close: () => {
      try {
        socket.close();
      } catch {
        // already closed
      }
    },
  };
}

function createSession(cdp) {
  const errors = [];
  cdp.on('Runtime.exceptionThrown', (params) => {
    errors.push(
      `exception: ${params.exceptionDetails?.exception?.description || params.exceptionDetails?.text || 'unknown'}`,
    );
  });
  cdp.on('Runtime.consoleAPICalled', (params) => {
    if (params.type !== 'error') return;
    const text = (params.args || [])
      .map((arg) => arg.value ?? arg.description ?? arg.type ?? '')
      .join(' ');
    errors.push(`console.error: ${text}`);
  });
  cdp.on('Log.entryAdded', (params) => {
    const entry = params.entry || {};
    if (entry.level !== 'error') return;
    if (String(entry.url || '').endsWith('/favicon.ico')) return;
    errors.push(`log.error: ${entry.text}${entry.url ? ` (${entry.url})` : ''}`);
  });
  return { errors };
}

async function openViewer(cdp, session, url, expectedMode, options) {
  session.errors.length = 0;
  await cdp.send('Page.navigate', { url });
  await waitFor(
    'document ready',
    async () => (await cdp.evaluate('document.readyState')) === 'complete',
    options.timeoutMs,
  );
  await waitFor(
    `viewer ready (${expectedMode})`,
    async () => {
      const state = await cdp.evaluate(`(() => {
        const status = document.getElementById('status')?.textContent || '';
        return {
          hasViewer: Boolean(window.torcularViewer),
          pages: document.querySelectorAll('.page').length,
          rendered: document.querySelectorAll('.page[data-rendered="1"]').length,
          status,
          mode: window.torcularViewer?.pageRenderMode?.() ?? null,
        };
      })()`);
      if (!state.hasViewer) return false;
      if (/^error:|failed/i.test(state.status)) {
        throw new Error(`viewer error status: ${state.status}`);
      }
      return state.pages > 0 && state.rendered > 0 && state.mode === expectedMode;
    },
    options.timeoutMs,
  );
  await cdp.evaluate(`(() => {
    try { window.torcularDebug.write('prefetch.pages', 0); } catch {}
    return true;
  })()`);
  if (session.errors.length) {
    throw new Error(`viewer reported errors:\n${session.errors.join('\n')}`);
  }
}

async function waitQuiet(cdp, options, ps = true) {
  let last = null;
  try {
    await waitFor(
      'viewer pending work to settle',
      async () => {
        const state = await cdp.evaluate(`(async () => {
          const snapshot = await window.torcularDebug.snapshot();
          const metrics = window.torcularViewer.psMetrics?.() ?? null;
          return {
            pending: snapshot?.viewer?.pendingPages ?? null,
            rendered: snapshot?.viewer?.renderedPages ?? 0,
            psActive: metrics ? metrics.activePrepare : 0,
            psPrepare: metrics ? metrics.pendingPrepare : 0,
            psRender: metrics ? metrics.pendingRender : 0,
            psTasks: metrics ? metrics.tasks : 0,
            psRendering: metrics ? metrics.renderingSides : [],
            psQueued: metrics ? metrics.queuedRender : [],
          };
        })()`);
        last = state;
        if (!state || state.pending === null) return false;
        if (!ps) return state.pending.length === 0;
        return (
          state.pending.length === 0 &&
          state.psActive === 0 &&
          state.psPrepare === 0 &&
          state.psRender === 0
        );
      },
      options.timeoutMs,
    );
  } catch (error) {
    throw new Error(`${error.message} (last=${JSON.stringify(last)})`);
  }
}

async function heapUsage(cdp) {
  try {
    const usage = await cdp.send('Runtime.getHeapUsage');
    return { usedSize: usage.usedSize, totalSize: usage.totalSize };
  } catch {
    return null;
  }
}

async function inspectCanvas(cdp, page) {
  return cdp.evaluate(`(() => {
    const pageEl = document.querySelector('.page[data-page="${page}"]');
    const canvas = pageEl?.querySelector('canvas');
    if (!canvas) return { rendered: false, width: 0, height: 0, nonWhite: 0 };
    const rendered = pageEl.dataset.rendered === '1';
    if (!canvas.width || !canvas.height) return { rendered, width: canvas.width, height: canvas.height, nonWhite: 0 };
    let nonWhite = 0;
    let sampled = 0;
    try {
      const ctx = canvas.getContext('2d');
      const { data } = ctx.getImageData(0, 0, canvas.width, canvas.height);
      const stride = Math.max(1, Math.floor((canvas.width * canvas.height) / 200000));
      for (let pixel = 0; pixel < data.length / 4; pixel += stride) {
        const offset = pixel * 4;
        sampled += 1;
        if (data[offset] < 250 || data[offset + 1] < 250 || data[offset + 2] < 250) {
          nonWhite += 1;
        }
      }
    } catch (error) {
      return { rendered, width: canvas.width, height: canvas.height, nonWhite: 0, error: String(error) };
    }
    return { rendered, width: canvas.width, height: canvas.height, nonWhite, sampled };
  })()`);
}

async function measurePsJump(cdp, options, target, { cold }) {
  await waitQuiet(cdp, options, true);
  const result = await cdp.evaluate(`(async () => {
    const viewer = window.torcularViewer;
    viewer.releasePage(${target});
    if (${cold ? 'true' : 'false'}) {
      await viewer.cache.clear('ps-content|');
      await viewer.cache.clear('ps-snapshot|');
    }
    const before = viewer.psMetrics().counters.renders;
    const start = performance.now();
    viewer.goToPage(${target});
    const deadline = start + ${options.timeoutMs};
    while (performance.now() < deadline) {
      const metrics = viewer.psMetrics();
      if (
        metrics &&
        metrics.counters.renders > before &&
        metrics.lastJump &&
        metrics.lastJump.page === ${target}
      ) {
        return {
          elapsedMs: performance.now() - start,
          lastJump: metrics.lastJump,
          counters: metrics.counters,
          lastRender: metrics.lastRender,
        };
      }
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    throw new Error(
      'timeout waiting for PS jump to page ${target}: ' +
        JSON.stringify(viewer.psMetrics?.() ?? null),
    );
  })()`);
  const canvas = await waitFor(
    `page ${target} rendered marker`,
    async () => {
      const info = await inspectCanvas(cdp, target);
      return info.rendered ? info : null;
    },
    options.timeoutMs,
  );
  if (!canvas.width || !canvas.height || canvas.nonWhite === 0) {
    throw new Error(`page ${target} did not paint visible pixels: ${JSON.stringify(canvas)}`);
  }
  if (result.lastJump.cached !== !cold) {
    throw new Error(
      `page ${target} ${cold ? 'cold' : 'warm'} jump cached=${result.lastJump.cached}, expected ${!cold}`,
    );
  }
  return {
    page: target,
    cached: result.lastJump.cached,
    wallMs: Number(result.elapsedMs.toFixed(3)),
    timings: result.lastJump.timings,
    stats: result.lastJump.stats || null,
    canvas,
  };
}

async function measurePrefetch(cdp, options, pages) {
  if (pages < 3) return null;
  await waitQuiet(cdp, options, true);
  const target = Math.min(3, pages);
  const prefetched = await cdp.evaluate(`(async () => {
    const viewer = window.torcularViewer;
    viewer.releaseAllPages();
    await viewer.cache.clear('ps-content|');
    await viewer.cache.clear('ps-snapshot|');
    window.torcularDebug.write('prefetch.pages', 2);
    if (${options.psConcurrency} > 0) {
      try { window.torcularDebug.write('ps.prefetch_concurrency', ${options.psConcurrency}); } catch {}
    }
    const before = viewer.psMetrics().counters.prefetched;
    const start = performance.now();
    viewer.goToPage(1);
    const deadline = start + ${options.timeoutMs};
    while (performance.now() < deadline) {
      const metrics = viewer.psMetrics();
      const delta = metrics.counters.prefetched - before;
      if (delta >= 2) {
        return {
          delta,
          elapsedMs: performance.now() - start,
          counters: metrics.counters,
          lastPrefetch: metrics.lastPrefetch,
        };
      }
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    throw new Error('timeout waiting for PS prefetch');
  })()`);
  await cdp.evaluate(`(() => { window.torcularDebug.write('prefetch.pages', 0); return true; })()`);
  await waitQuiet(cdp, options, true);
  const jump = await measurePsJump(cdp, options, target, { cold: false });
  return {
    target,
    prefetchedDelta: prefetched.delta,
    prefetchElapsedMs: Number(prefetched.elapsedMs.toFixed(3)),
    concurrency: options.psConcurrency || null,
    lastPrefetch: prefetched.lastPrefetch,
    cachedJump: jump.cached,
  };
}

async function measureWorkerJump(cdp, options, target) {
  await waitQuiet(cdp, options, false);
  const elapsed = await cdp.evaluate(`(async () => {
    const viewer = window.torcularViewer;
    viewer.releaseAllPages();
    viewer.clearCache('all');
    viewer.resetRenderProfile?.();
    await new Promise((resolve) => setTimeout(resolve, 150));
    const start = performance.now();
    viewer.goToPage(${target});
    const deadline = start + ${options.timeoutMs};
    while (performance.now() < deadline) {
      const pageEl = document.querySelector('.page[data-page="${target}"]');
      const profile = viewer.renderProfile?.() ?? null;
      if (pageEl && pageEl.dataset.rendered === '1') {
        const visibleMs = performance.now() - start;
        // Text arrives from the same worker queue after the raster; wait a
        // short bounded window so the report separates readable bitmap time
        // from selectable-text time without hanging on a page with no text.
        const textDeadline = performance.now() + 750;
        while (performance.now() < textDeadline) {
          const latest = viewer.renderProfile?.() ?? null;
          if (latest?.textAt) break;
          await new Promise((resolve) => setTimeout(resolve, 0));
        }
        return { elapsedMs: visibleMs, profile: viewer.renderProfile?.() ?? profile };
      }
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    throw new Error('timeout waiting for worker jump to page ${target}');
  })()`);
  return {
    page: target,
    wallMs: Number(elapsed.elapsedMs.toFixed(3)),
    profile: elapsed.profile || null,
  };
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  const pdfPath = path.resolve(options.pdf);
  if (!fs.existsSync(pdfPath)) throw new Error(`PDF not found: ${pdfPath}`);
  if (options.chrome.includes('/') && !fs.existsSync(options.chrome)) {
    throw new Error(`Chrome not found: ${options.chrome}`);
  }
  const { server, port } = await startServer(pdfPath);
  const chrome = await launchChrome(options.chrome);
  let cdp = null;
  try {
    cdp = await connectCdp(chrome.target.webSocketDebuggerUrl);
    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');
    await cdp.send('Log.enable');
    const session = createSession(cdp);
    let browserVersion = null;
    try {
      browserVersion = await cdp.send('Browser.getVersion');
    } catch {
      browserVersion = null;
    }
    const baseUrl = `http://127.0.0.1:${port}`;
    const fixtureUrl = '/__fixture__.pdf';
    const report = {
      machine: {
        platform: process.platform,
        arch: process.arch,
        node: process.version,
        chrome: options.chrome,
        browser: browserVersion?.product || null,
        userAgent: browserVersion?.userAgent || null,
      },
      pdf: pdfPath,
      url: baseUrl,
      ps: null,
      worker: null,
      prefetch: null,
      errors: [],
    };

    // PS mode: real main-thread PSPC restore+Canvas2D page path.
    await openViewer(
      cdp,
      session,
      `${baseUrl}/viewer.html?ps=1&file=${encodeURIComponent(fixtureUrl)}`,
      'ps',
      options,
    );
    const pages = await cdp.evaluate(`document.querySelectorAll('.page').length`);
    const target = Math.max(1, Math.min(pages, Number(options.target) || 2));
    // Drop anything the initial viewport/prefetch warmed so cold/warm jumps
    // measure this page's own path.
    await cdp.evaluate(`(async () => {
      const viewer = window.torcularViewer;
      viewer.releaseAllPages();
      await viewer.cache.clear('ps-content|');
      await viewer.cache.clear('ps-snapshot|');
      return true;
    })()`);
    await waitQuiet(cdp, options, true);
    const heapAfterOpen = await heapUsage(cdp);
    const cold = await measurePsJump(cdp, options, target, { cold: true });
    const heapAfterCold = await heapUsage(cdp);
    const warm = await measurePsJump(cdp, options, target, { cold: false });
    const heapAfterWarm = await heapUsage(cdp);
    const prefetch = await measurePrefetch(cdp, options, pages);
    const heapAfterPrefetch = await heapUsage(cdp);
    const psErrors = [...session.errors];
    if (psErrors.length) {
      throw new Error(`PS viewer reported JS/console errors:\n${psErrors.join('\n')}`);
    }
    report.ps = {
      pages,
      cold,
      warm,
      heap: { afterOpen: heapAfterOpen, afterCold: heapAfterCold, afterWarm: heapAfterWarm, afterPrefetch: heapAfterPrefetch },
      errors: psErrors,
    };
    report.prefetch = prefetch;

    if (!options.skipWorker) {
      await openViewer(
        cdp,
        session,
        `${baseUrl}/viewer.html?renderer=canvas2d&file=${encodeURIComponent(fixtureUrl)}`,
        'worker',
        options,
      );
      const workerTarget = Math.max(1, Math.min(pages, target));
      const workerJump = await measureWorkerJump(cdp, options, workerTarget);
      const workerErrors = [...session.errors];
      if (workerErrors.length) {
        throw new Error(`worker viewer reported JS/console errors:\n${workerErrors.join('\n')}`);
      }
      report.worker = {
        pages,
        renderer: 'canvas2d',
        note: 'default worker mode needs a WebGL2 surface; headless Chrome uses the explicit canvas2d path',
        cold: workerJump,
        errors: workerErrors,
      };
    }
    report.errors = [];
    if (options.json) {
      console.log(JSON.stringify(report, null, 2));
    } else {
      const fmt = (value) => `${Number(value).toFixed(2)}ms`;
      console.log(`PDF: ${path.relative(ROOT, pdfPath)} (${report.ps.pages} pages, target ${target})`);
      console.log('PS page-jump timings (viewer.psMetrics().lastJump):');
      for (const [label, entry] of [['cold', report.ps.cold], ['warm', report.ps.warm]]) {
        const t = entry.timings;
        console.log(
          `  ${label.padEnd(4)} wall ${fmt(entry.wallMs)} | total ${fmt(t.totalMs)} | ` +
            `cache ${fmt(t.cacheMs)} | fetch ${fmt(t.fetchMs)} | restore ${fmt(t.restoreMs)} | render ${fmt(t.renderMs)} | ` +
            `cached=${entry.cached} commands=${entry.stats?.commands ?? '?'} batches=${entry.stats?.batches ?? '?'} ` +
            `canvas=${entry.canvas.width}x${entry.canvas.height} nonWhite=${entry.canvas.nonWhite}`,
        );
      }
      if (report.prefetch) {
        console.log(
          `  prefetch: ${report.prefetch.prefetchedDelta} task completion(s) in ${fmt(report.prefetch.prefetchElapsedMs)}; page ${report.prefetch.target} cachedJump=${report.prefetch.cachedJump}`,
        );
      }
      if (report.worker) {
        const wp = report.worker.cold.profile;
        console.log(
          `Worker raster cold jump page ${report.worker.cold.page}: wall ${fmt(report.worker.cold.wallMs)}` +
            (wp
              ? ` | visible ${fmt(wp.renderMs)} | text ${wp.textMs == null ? 'n/a' : fmt(wp.textMs)} | ` +
                `display ${fmt(wp.profile?.lastDisplayMs ?? 0)} raster ${fmt(wp.profile?.lastRasterMs ?? 0)} ` +
                `copy ${fmt(wp.profile?.lastCopyMs ?? 0)} queue ${fmt(wp.timing?.queueWaitMs ?? 0)}`
              : ''),
        );
      }
      console.log('Errors: none');
    }
  } finally {
    cdp?.close();
    try {
      chrome.child.kill('SIGKILL');
    } catch {
      // already gone
    }
    server.close();
    fs.rmSync(chrome.profile, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(String(error?.stack || error));
  process.exit(1);
});
