// Smoke test for the shared-memory host path:
//   node examples/host-demo.mjs out.wasm
import fs from 'node:fs';
import { createPsJitHost } from './ps-jit-host.mjs';

const file = process.argv[2];
if (!file) {
  console.error('usage: node examples/host-demo.mjs <imported.wasm>');
  process.exit(2);
}
const memory = new WebAssembly.Memory({ initial: 4, maximum: 4 });
const host = createPsJitHost({ memory: () => memory, log: console.error });
const slot = 1;
const status = host.compileBytes(new Uint8Array(fs.readFileSync(file)), slot);
if (status !== 0) process.exit(1);
// Same layout as the standalone ABI: scratch at 0, input at 32768.
const input = 32768;
const output = 65536;
new Float32Array(memory.buffer, input, 2).set([3, -4]);
if (host.eval(slot, 0, input, output, 2) !== 0) process.exit(1);
console.log(Array.from(new Float32Array(memory.buffer, output, 2)), host.stats);
host.free(slot);
