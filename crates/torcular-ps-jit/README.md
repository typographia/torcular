# torcular-ps-jit (experimental harness)

The emitter now lives in `torcular-content` behind the `ps-jit` feature;
this package re-exports it as a standalone test/benchmark harness.  It
compiles an ISO 32000-1 `/FunctionType 4` PostScript body to a small
WebAssembly module (pure `wasm32` bytes, no native code, no LLVM).

```text
PostScript tokens -> wasm memory-stack evaluator -> WebAssembly.Module
```

The module exports `memory` and
`eval(scratch, in_ptr, out_ptr, count) -> i32` (0 = ok; a stub sentinel is
negative).  `scratch` is a 32 KiB
operand-stack region; `in_ptr` is `count * inputs` `f32` values and `out_ptr`
receives `count * outputs` `f32` values.  The operand stack lives in linear
memory, so
`copy`/`index`/`roll` and dynamically shaped `ifelse` programs keep PostScript
semantics.  Stack-machine arithmetic, comparisons, `if`/`ifelse`, `exec` and
`repeat` are emitted as wasm instructions; transcendental functions are seven
`env` imports (`sin`, `cos`, `ln`, `log`, `exp`, `atan2`, `pow`); in
`torcular-web` these are bound to the main wasm's raw math exports, so the
hot path does not call JS `Math.*`.

`MemoryMode::Imported` emits a module importing `env.memory` instead of
defining memory.  The production host patches a pre-allocated
`__indirect_function_table` stub slot and calls it with `call_indirect`
(unkernel/rtcl table protocol); `examples/ps-jit-host.mjs` shows the control
plane.  See `docs/notes/ps-wasm-jit.md` for the full ABI and build flags.

The emitter is a compiler, not an interpreter.  It rejects programs outside
the supported subset (unknown operator, dynamic `copy`/`index`/`roll`, or a
branch whose stack shape cannot be merged), and the caller must keep the
existing interpreter fallback.  See `docs/notes/ps-wasm-jit.md` in the parent
repository for the integration plan and measurements.
