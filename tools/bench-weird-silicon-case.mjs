#!/usr/bin/env node
// One case for the weird-silicon neural-shading stress corpus.
//
//   node tools/bench-weird-silicon-case.mjs <bindings-dir> <file.pdf>
//
// `page_thumbnail` and a tiny-DPI render are timed independently so a timeout
// identifies the exact stage.  The shell wrapper enforces the wall-clock cap.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';

const require = createRequire(import.meta.url);
const bindings = resolve(process.argv[2] || 'target/wasm-bench-node');
const file = resolve(process.argv[3] || '');
const { TorcularDocument } = require(resolve(bindings, 'torcular_web.js'));

const now = () => performance.now();
const bytes = new Uint8Array(fs.readFileSync(file));
const opened = now();
const document = new TorcularDocument(bytes);
console.log(
  JSON.stringify({
    stage: 'open',
    file,
    ms: now() - opened,
    pages: document.page_count(),
    size: Array.from(document.page_size(1, 72)),
  }),
);

const thumbStart = now();
const thumbnail = document.page_thumbnail(1, 120);
console.log(
  JSON.stringify({
    stage: 'thumbnail',
    ms: now() - thumbStart,
    width: thumbnail.width,
    height: thumbnail.height,
    bytes: thumbnail.data.length,
  }),
);

const renderStart = now();
const pixels = document.renderTileWithDeadline(1, 8, 0, 0, 2048, 5000);
console.log(
  JSON.stringify({ stage: 'render_8dpi', ms: now() - renderStart, bytes: pixels.length }),
);
document.free();
