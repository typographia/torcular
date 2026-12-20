// Node benchmark harness for the wasm core.
//
//   node tools/bench-wasm.mjs <bindings-dir> file.pdf [file2.pdf ...]
//
// `<bindings-dir>` is a wasm-bindgen `--target nodejs` output directory
// (tools/bench-wasm.sh builds one).  Node runs the exact wasm module the
// browser loads, so the numbers track the browser adapter's CPU paths
// (parse, display list, raster, text extraction, search, thumbnails) without
// needing a DOM or a headless browser.
//
// Reported per file (milliseconds, median unless noted):
//   open        TorcularDocument::open over the whole byte slice
//   render      one cold 96-dpi full-page raster (display list + tiny-skia)
//   warm        the same page again (cached display list + full raster)
//   text        page_text_items (selectable text layer geometry)
//   search      one search call across the whole document
//   thumb       page_thumbnail at 200 px wide
//
// The script prints one JSON object per file and a one-line summary, so a
// before/after run can be diffed mechanically.

import { readFileSync, statSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);

function fail(message) {
  console.error(`bench-wasm: ${message}`);
  process.exit(2);
}

const args = process.argv.slice(2);
if (args.length < 2) {
  fail('usage: node tools/bench-wasm.mjs <bindings-dir> file.pdf [...]');
}
const bindingsDir = resolve(args[0]);
const files = args.slice(1).map((file) => resolve(file));
for (const file of files) {
  try {
    statSync(file);
  } catch {
    fail(`no such file: ${file}`);
  }
}

const { TorcularDocument } = require(resolve(bindingsDir, 'torcular_web.js'));
const now = () => performance.now();
const median = (values) => {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)];
};
const round = (value) => Math.round(value * 10) / 10;

const DPI = 96;
const PAGE_LIMIT = 8;

function time(label, run) {
  const started = now();
  const value = run();
  return { ms: now() - started, value };
}

function benchmark(file) {
  const bytes = new Uint8Array(readFileSync(file));
  const opened = time('open', () => new TorcularDocument(bytes));
  const document = opened.value;
  const pageCount = document.page_count();
  const pages = Math.min(pageCount, PAGE_LIMIT);

  const cold = [];
  const warm = [];
  const text = [];
  const thumbs = [];
  for (let page = 1; page <= pages; page += 1) {
    cold.push(time('render', () => document.render_tile(page, DPI, 0, 0, 4096)).ms);
    warm.push(time('warm', () => document.render_tile(page, DPI, 0, 0, 4096)).ms);
    text.push(time('text', () => document.page_text_items(page)).ms);
    thumbs.push(time('thumb', () => document.page_thumbnail(page, 200)).ms);
  }
  const search = time('search', () => document.search('the', null)).ms;

  const result = {
    file: basename(file),
    pages: pageCount,
    bytes: bytes.length,
    open: round(opened.ms),
    render: round(median(cold)),
    render_first: round(cold[0]),
    warm: round(median(warm)),
    text: round(median(text)),
    search: round(search),
    thumb: round(median(thumbs)),
  };
  document.free?.();
  return result;
}

const results = files.map(benchmark);
for (const result of results) {
  console.log(JSON.stringify(result));
}

const mean = (key) => {
  const values = results.map((result) => result[key]).filter((value) => Number.isFinite(value));
  return values.length === 0 ? 0 : round(values.reduce((a, b) => a + b, 0) / values.length);
};
console.log(
  `summary files=${results.length} pages=${results.reduce((a, r) => a + r.pages, 0)} ` +
    `open=${mean('open')}ms render=${mean('render')}ms warm=${mean('warm')}ms ` +
    `text=${mean('text')}ms search=${mean('search')}ms thumb=${mean('thumb')}ms`,
);
