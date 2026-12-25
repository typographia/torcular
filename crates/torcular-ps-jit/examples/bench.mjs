// Time a compiled Type-4 module in a real WebAssembly engine.
//
//   node examples/bench.mjs out.wasm [grid=513] [domain_lo=-1] [domain_hi=1]
//
// The module was produced by `examples/emit.rs`; its memory layout and math
// imports are the public ABI documented in `README.md`.
import fs from 'node:fs';

const [wasmPath, nArg, loArg, hiArg] = process.argv.slice(2);
const n = Number(nArg ?? 513);
const lo = Number(loArg ?? -1);
const hi = Number(hiArg ?? 1);
const bytes = fs.readFileSync(wasmPath);

const imports = {
  env: {
    sin: Math.sin,
    cos: Math.cos,
    ln: Math.log,
    log: Math.log10,
    exp: Math.exp,
    atan2: Math.atan2,
    pow: Math.pow,
  },
};
const { instance } = await WebAssembly.instantiate(bytes, imports);
const { eval: run, memory } = instance.exports;
const INPUT = 32768;
const OUTPUT = 65536;
const inputs = new Float32Array(n * n * 2);
for (let y = 0; y < n; y++) {
  for (let x = 0; x < n; x++) {
    const i = (y * n + x) * 2;
    inputs[i] = lo + ((hi - lo) * x) / (n - 1);
    inputs[i + 1] = lo + ((hi - lo) * y) / (n - 1);
  }
}

const started = performance.now();
let done = 0;
const chunk = 1024;
while (done < n * n) {
  const count = Math.min(chunk, n * n - done);
  new Float32Array(memory.buffer, INPUT, count * 2).set(
    inputs.subarray(done * 2, (done + count) * 2),
  );
  run(0, INPUT, OUTPUT, count);
  done += count;
}
const ms = performance.now() - started;
const sample = Array.from(new Float32Array(memory.buffer, OUTPUT, 3));
console.log(JSON.stringify({ file: wasmPath, samples: n * n, ms, sample }));
