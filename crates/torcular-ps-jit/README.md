# torcular-ps-jit (experimental)

Compile an ISO 32000-1 `/FunctionType 4` PostScript body to a small
WebAssembly module.  This is the wasm target of the Type-4 JIT exploration:
the module is pure `wasm32` bytes, has no native code and no LLVM dependency.

```text
PostScript tokens -> wasm memory-stack evaluator -> WebAssembly.Module
```

The module exports `memory` and
`eval(scratch, in_ptr, out_ptr, count) -> ()`.  `scratch` is a 32 KiB
operand-stack region; `in_ptr` is `count * inputs` `f32` values and `out_ptr`
receives `count * outputs` `f32` values.  The operand stack lives in linear
memory, so
`copy`/`index`/`roll` and dynamically shaped `ifelse` programs keep PostScript
semantics.  Stack-machine arithmetic, comparisons, `if`/`ifelse`, `exec` and
`repeat` are emitted as wasm instructions; transcendental functions are seven
`env` imports (`sin`, `cos`, `ln`, `log`, `exp`, `atan2`, `pow`).

`MemoryMode::Imported` emits a module importing `env.memory` instead of
defining memory.  That is the production form: a host compiles the bytes
synchronously and stores the instance in a slot, using the same memory as the
main wasm module (the `unkernel` JIT host pattern).  See
`examples/ps-jit-host.mjs` and `docs/notes/ps-wasm-jit.md`.

The emitter is a compiler, not an interpreter.  It rejects programs outside
the supported subset (unknown operator, dynamic `copy`/`index`/`roll`, or a
branch whose stack shape cannot be merged), and the caller must keep the
existing interpreter fallback.  See `docs/notes/ps-wasm-jit.md` in the parent
repository for the integration plan and measurements.
