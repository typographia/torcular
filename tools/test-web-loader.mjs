#!/usr/bin/env node
// Smoke-test the JS streaming loader against the wasm bundle.
//
//   tools/check-wasm.sh --bundle
//   cp -r target/wasm-bindgen-check crates/torcular-web/examples/pkg
//   node tools/test-web-loader.mjs
//
// Builds a File from the demo sample, feeds it in small chunks, then checks
// that an out-of-order assembly also finishes.  No browser or HTTP server is
// needed.

import init from '../crates/torcular-web/examples/pkg/torcular_web.js';
import { PdfStreamLoader } from '../crates/torcular-web/examples/loader.js';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const examples = join(here, '..', 'crates', 'torcular-web', 'examples');
const wasm = readFileSync(join(examples, 'pkg', 'torcular_web_bg.wasm'));
await init({ module_or_path: wasm });

const bytes = readFileSync(join(examples, 'sample.pdf'));
const file = new File([bytes], 'sample.pdf', { type: 'application/pdf' });
let lastProgress = 0;
const loader = new PdfStreamLoader({ chunkSize: 16 * 1024 });
await loader.readFile(file, {
  onProgress: (loaded, total) => {
    lastProgress = loaded / total;
  },
});
const document = loader.finish();
if (document.page_count() < 1) {
  throw new Error('streamed document has no pages');
}
if (lastProgress !== 1) {
  throw new Error(`progress finished at ${lastProgress}`);
}
console.log(`streaming loader ok: ${document.page_count()} page(s)`);
