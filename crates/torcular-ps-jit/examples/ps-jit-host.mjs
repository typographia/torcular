// Host side of the Type-4 wasm JIT, modelled on unkernel's js/core/jit.ts
// (`kw_host_jit_compile` / `kw_host_jit_free` + shared env.memory).
//
// The main wasm module imports the three `ps_jit` functions:
//
//   ps_jit_compile(ptr, len, slot) -> i32   0 = installed, -1 = failed
//   ps_jit_eval(slot, scratch, in, out, count) -> i32
//   ps_jit_free(slot)
//
// `ptr/len` point into the main module's memory; the host copies those bytes
// into a WebAssembly.Module, instantiates it with the *same* env.memory and
// the Math imports, and keeps the instance under `slot`.  eval then calls
// the module's exported `eval` directly; there is no per-pixel JS crossing.
//
// Unlike unkernel we do not install the export into a wasm function table:
// the Rust/wasm-bindgen caller has no cross-module funcref entry point, and
// one host call per 512-1024-sample batch is negligible.  The slot map gives
// the same compile/free lifetime and failure isolation.

const MATH = {
  sin: Math.sin,
  cos: Math.cos,
  ln: Math.log,
  log: Math.log10,
  exp: Math.exp,
  atan2: Math.atan2,
  pow: Math.pow,
};

export function createPsJitHost({ memory, log = () => {}, maxLogs = 8 } = {}) {
  if (typeof memory !== 'function') throw new TypeError('memory must be a function returning WebAssembly.Memory');
  const slots = new Map();
  let logged = 0;
  const stats = {
    compiles: 0,
    frees: 0,
    failures: 0,
    bytes: 0,
    compileMs: 0,
    evalCalls: 0,
    evalFailures: 0,
  };
  const note = (message) => {
    if (logged++ < maxLogs) log(`[ps-jit] ${message}`);
  };

  function compileBytes(bytes, slot) {
    const t0 = performance.now();
    try {
      if (!(bytes instanceof Uint8Array) || bytes.length === 0) throw new Error('empty module');
      const module = new WebAssembly.Module(bytes);
      const instance = new WebAssembly.Instance(module, {
        env: { memory: memory(), ...MATH },
      });
      if (typeof instance.exports.eval !== 'function') throw new Error('module exports no eval');
      if (slots.has(slot)) stats.frees++;
      slots.set(slot, instance);
      stats.compiles++;
      stats.bytes += bytes.length;
      return 0;
    } catch (error) {
      stats.failures++;
      note(`compile slot ${slot} failed: ${error?.message ?? error}`);
      return -1;
    } finally {
      stats.compileMs += performance.now() - t0;
    }
  }

  function compile(ptr, len, slot) {
    try {
      const mem = memory();
      const buffer = mem.buffer;
      const p = Number(ptr);
      const n = Number(len);
      if (!(p >= 0 && n > 0 && p + n <= buffer.byteLength)) throw new Error(`bad module range ${p}+${n}`);
      const view = new Uint8Array(buffer, p, n);
      // WebAssembly.Module takes a copy; shared views need an explicit slice
      // on engines that reject SharedArrayBuffer-backed views.
      return compileBytes(buffer instanceof ArrayBuffer ? view : view.slice(), slot);
    } catch (error) {
      stats.failures++;
      note(`compile slot ${slot} failed: ${error?.message ?? error}`);
      return -1;
    }
  }

  function evaluate(slot, scratch, inPtr, outPtr, count) {
    const instance = slots.get(slot);
    if (!instance) return -1;
    try {
      instance.exports.eval(scratch, inPtr, outPtr, count);
      stats.evalCalls++;
      return 0;
    } catch (error) {
      stats.evalFailures++;
      note(`eval slot ${slot} failed: ${error?.message ?? error}`);
      return -1;
    }
  }

  function free(slot) {
    if (slots.delete(slot)) stats.frees++;
    else note(`free of empty slot ${slot}`);
  }

  return {
    stats,
    compile,
    compileBytes,
    eval: evaluate,
    free,
    imports: {
      ps_jit_compile: (ptr, len, slot) => compile(ptr, len, slot),
      ps_jit_eval: (slot, scratch, inPtr, outPtr, count) => evaluate(slot, scratch, inPtr, outPtr, count),
      ps_jit_free: (slot) => free(slot),
    },
  };
}
