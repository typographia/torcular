// Canonical raster (T7) hash manifest.
//
//   node tools/t7-manifest.mjs --bindings DIR [--dpi 96] [--tile 512] \
//       [--out manifest.json] file.pdf [file2.pdf ...]
//   node tools/t7-manifest.mjs --bindings DIR --check manifest.json \
//       file.pdf [file2.pdf ...]
//
// `DIR` is a wasm-bindgen `--target nodejs` output directory for the
// canonical wasm32 CPU build (tools/t7-manifest.sh builds one).  Every page
// is rasterised through `render_tile` on a fixed tile grid and the manifest
// records a SHA-256 over the page dimensions and the straight-alpha RGBA
// bytes in row-major tile order.  No timestamps or platform metadata are
// written; the manifest pins the canonical wasm module and raster settings.
//
// Exit codes: 0 success, 1 manifest mismatch, 2 usage or runtime error.

import { createHash } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, resolve } from 'node:path';

const require = createRequire(import.meta.url);
const SCHEMA = 'torcular.t7-manifest.v1';
const HASH_SCHEMA = 'torcular.t7-page.v1';

function fail(message, code = 2) {
  console.error(`t7-manifest: ${message}`);
  process.exit(code);
}

function parseArgs(argv) {
  const options = {
    bindings: 'target/wasm-bench-node',
    dpi: 96,
    tile: 512,
    dpiExplicit: false,
    tileExplicit: false,
    out: null,
    check: null,
  };
  const files = [];
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const takeValue = (name) => {
      const value = argv[index + 1];
      if (value === undefined) fail(`${name} requires a value`);
      index += 1;
      return value;
    };
    if (arg === '--bindings') options.bindings = takeValue(arg);
    else if (arg.startsWith('--bindings=')) options.bindings = arg.slice('--bindings='.length);
    else if (arg === '--dpi') {
      options.dpi = Number(takeValue(arg));
      options.dpiExplicit = true;
    } else if (arg === '--tile') {
      options.tile = Number(takeValue(arg));
      options.tileExplicit = true;
    }
    else if (arg === '--out') options.out = takeValue(arg);
    else if (arg === '--check') options.check = takeValue(arg);
    else if (arg === '--help' || arg === '-h') {
      console.log(
        'usage: node tools/t7-manifest.mjs --bindings DIR [--dpi N] [--tile N] ' +
          '[--out FILE] [--check FILE] file.pdf [...]',
      );
      process.exit(0);
    } else if (arg.startsWith('-')) {
      fail(`unknown option: ${arg}`);
    } else {
      files.push(resolve(arg));
    }
  }
  if (files.length === 0) fail('at least one PDF is required');
  if (!Number.isFinite(options.dpi) || options.dpi <= 0) fail('--dpi must be positive');
  if (!Number.isInteger(options.tile) || options.tile <= 0) fail('--tile must be a positive integer');
  if (options.out !== null && options.check !== null) fail('--out and --check are exclusive');
  return { options, files };
}

function sha256File(path) {
  const hash = createHash('sha256');
  hash.update(readFileSync(path));
  return hash.digest('hex');
}

function loadDocumentClass(bindings) {
  const jsPath = resolve(bindings, 'torcular_web.js');
  if (!existsSync(jsPath)) {
    fail(
      `missing ${jsPath}; build node bindings with tools/t7-manifest.sh or pass --bindings`,
    );
  }
  const wasmPath = resolve(bindings, 'torcular_web_bg.wasm');
  if (!existsSync(wasmPath)) fail(`missing ${wasmPath}`);
  const { TorcularDocument } = require(jsPath);
  return { TorcularDocument, wasmSha256: sha256File(wasmPath) };
}

function hashPage(document, page, dpi, tile) {
  const size = document.page_size(page, dpi);
  const width = size[0];
  const height = size[1];
  const grid = document.tile_grid(page, dpi, tile);
  const cols = grid[0];
  const rows = grid[1];
  if (!(width > 0 && height > 0)) fail(`page ${page}: empty raster ${width}x${height}`);
  const hash = createHash('sha256');
  hash.update(HASH_SCHEMA);
  hash.update(`\n${page}\n${width}x${height}\n${cols}x${rows}@${tile}\n`);
  for (let ty = 0; ty < rows; ty += 1) {
    for (let tx = 0; tx < cols; tx += 1) {
      const bytes = document.render_tile(page, dpi, tx, ty, tile);
      const expectedWidth = Math.min(tile, width - tx * tile);
      const expectedHeight = Math.min(tile, height - ty * tile);
      const expected = expectedWidth * expectedHeight * 4;
      if (bytes.length !== expected) {
        fail(
          `page ${page} tile ${tx},${ty}: got ${bytes.length} bytes, expected ${expected}`,
        );
      }
      hash.update(bytes);
    }
  }
  return { page, width, height, sha256: hash.digest('hex') };
}

function renderFile(TorcularDocument, file, dpi, tile) {
  let bytes;
  try {
    bytes = new Uint8Array(readFileSync(file));
  } catch (error) {
    fail(`cannot read ${file}: ${error.message}`);
  }
  let document;
  try {
    document = new TorcularDocument(bytes);
  } catch (error) {
    fail(`cannot open ${basename(file)}: ${error.message}`);
  }
  try {
    const pages = [];
    const count = document.page_count();
    for (let page = 1; page <= count; page += 1) {
      pages.push(hashPage(document, page, dpi, tile));
    }
    return { file: basename(file), bytes: bytes.length, pages };
  } finally {
    document.free?.();
  }
}

function compareManifest(expected, actual) {
  const failures = [];
  if (expected === null || typeof expected !== 'object' || !Array.isArray(expected.files)) {
    return ['malformed manifest: expected an object with a files array'];
  }
  if (expected.schema !== SCHEMA) {
    failures.push(`manifest schema ${expected.schema} != ${SCHEMA}`);
  }
  if (
    typeof expected.dpi !== 'number' ||
    typeof expected.tile !== 'number' ||
    typeof expected.wasm_sha256 !== 'string' ||
    expected.files.some(
      (entry) =>
        entry === null ||
        typeof entry !== 'object' ||
        typeof entry.file !== 'string' ||
        !Array.isArray(entry.pages) ||
        entry.pages.some(
          (page) => page === null || typeof page !== 'object' || typeof page.sha256 !== 'string',
        ),
    )
  ) {
    return ['malformed manifest: invalid settings, wasm hash or page entries'];
  }
  if (expected.wasm_sha256 !== actual.wasm_sha256) {
    failures.push(
      `canonical wasm changed: manifest ${expected.wasm_sha256.slice(0, 12)}… ` +
        `vs build ${actual.wasm_sha256.slice(0, 12)}…`,
    );
  }
  if (expected.dpi !== actual.dpi || expected.tile !== actual.tile) {
    failures.push(
      `raster settings changed: manifest dpi=${expected.dpi} tile=${expected.tile}, ` +
        `run dpi=${actual.dpi} tile=${actual.tile}`,
    );
  }
  const expectedByFile = new Map(expected.files.map((entry) => [entry.file, entry]));
  for (const entry of actual.files) {
    const prior = expectedByFile.get(entry.file);
    if (!prior) {
      failures.push(`${entry.file}: not present in manifest`);
      continue;
    }
    expectedByFile.delete(entry.file);
    if (prior.bytes !== entry.bytes) {
      failures.push(`${entry.file}: byte length ${entry.bytes} != ${prior.bytes}`);
    }
    if (prior.pages.length !== entry.pages.length) {
      failures.push(
        `${entry.file}: page count ${entry.pages.length} != ${prior.pages.length}`,
      );
    }
    const count = Math.min(prior.pages.length, entry.pages.length);
    for (let index = 0; index < count; index += 1) {
      const oldPage = prior.pages[index];
      const newPage = entry.pages[index];
      if (oldPage.width !== newPage.width || oldPage.height !== newPage.height) {
        failures.push(
          `${entry.file} p${newPage.page}: size ${newPage.width}x${newPage.height} != ` +
            `${oldPage.width}x${oldPage.height}`,
        );
      } else if (oldPage.sha256 !== newPage.sha256) {
        failures.push(
          `${entry.file} p${newPage.page}: raster hash ${newPage.sha256.slice(0, 12)}… != ` +
            `${oldPage.sha256.slice(0, 12)}…`,
        );
      }
    }
  }
  for (const missing of expectedByFile.keys()) {
    failures.push(`${missing}: listed in manifest but not rendered`);
  }
  return failures;
}

const { options, files } = parseArgs(process.argv.slice(2));
let expectedManifest = null;
if (options.check !== null) {
  try {
    expectedManifest = JSON.parse(readFileSync(options.check, 'utf8'));
  } catch (error) {
    fail(`cannot read manifest ${options.check}: ${error.message}`);
  }
  if (!options.dpiExplicit) options.dpi = expectedManifest.dpi ?? options.dpi;
  if (!options.tileExplicit) options.tile = expectedManifest.tile ?? options.tile;
  if (!Number.isFinite(options.dpi) || options.dpi <= 0) fail('manifest dpi must be positive');
  if (!Number.isInteger(options.tile) || options.tile <= 0) fail('manifest tile must be a positive integer');
}
const { TorcularDocument, wasmSha256 } = loadDocumentClass(options.bindings);
const actual = {
  schema: SCHEMA,
  wasm_sha256: wasmSha256,
  dpi: options.dpi,
  tile: options.tile,
  files: files.map((file) => renderFile(TorcularDocument, file, options.dpi, options.tile)),
};
const totalPages = actual.files.reduce((sum, entry) => sum + entry.pages.length, 0);

if (options.check !== null) {
  const failures = compareManifest(expectedManifest, actual);
  if (failures.length > 0) {
    for (const failure of failures) console.error(`t7-manifest: ${failure}`);
    process.exit(1);
  }
  console.log(
    `t7-manifest: OK files=${actual.files.length} pages=${totalPages} ` +
      `wasm=${wasmSha256.slice(0, 12)} dpi=${actual.dpi} tile=${actual.tile}`,
  );
} else {
  const text = `${JSON.stringify(actual, null, 2)}\n`;
  if (options.out !== null) {
    writeFileSync(options.out, text);
    console.log(
      `t7-manifest: wrote ${options.out} files=${actual.files.length} pages=${totalPages} ` +
        `wasm=${wasmSha256.slice(0, 12)}`,
    );
  } else {
    process.stdout.write(text);
  }
}
