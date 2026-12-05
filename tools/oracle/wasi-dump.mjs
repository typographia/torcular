// Run tools/oracle/pdfium-wasi-dump.wasm under Node's WASI.
//
//   node tools/oracle/wasi-dump.mjs page.pdf 1 144 out.ppm
//
// The module is the pinned fork's libpdfium built for wasm32-wasi; see
// tools/oracle/README.md for why the checked-in out/wasi library must be
// rebuilt before this can judge /RC.

import { WASI } from 'node:wasi';
import { readFileSync } from 'node:fs';
import { basename, dirname, resolve } from 'node:path';

const [pdf, page, dpi, out] = process.argv.slice(2);
if (!pdf || !page || !dpi || !out) {
  console.error('usage: node tools/oracle/wasi-dump.mjs <pdf> <page> <dpi> <out.ppm>');
  process.exit(2);
}

const wasi = new WASI({
  version: 'preview1',
  args: [
    'pdfium-wasi-dump',
    '/pdf/' + basename(pdf),
    page,
    dpi,
    '/out/' + basename(out),
  ],
  preopens: {
    '/pdf': dirname(resolve(pdf)),
    '/out': dirname(resolve(out)),
  },
  returnOnExit: true,
});

const module = await WebAssembly.compile(
  readFileSync(new URL('./pdfium-wasi-dump.wasm', import.meta.url)),
);
const instance = await WebAssembly.instantiate(module, {
  wasi_snapshot_preview1: wasi.wasiImport,
});
process.exit(wasi.start(instance));
