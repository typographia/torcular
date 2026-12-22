# PostScript / Type 4 → WebAssembly JIT (experiment)

Branch: `feat/ps-wasm-jit`  
Crate: `crates/torcular-ps-jit`  
Status: disposable prototype, not wired into the renderer yet.

## 1. Scope

The bottleneck is the ISO 32000-1 `/FunctionType 4` stream used by
`/ShadingType 1` and mesh shadings.  The `weird-silicon` SDF/SIREN fixtures
evaluate 80 KB of PostScript for every 512x512 sample lattice point; the
existing tree-walking interpreter does one `Match` per token and takes more
than 60 s for a 120 px thumbnail.  The first JIT slice therefore compiles
**Type 4 numeric PostScript**, not general Ghostscript/PostScript.

This is deliberate:

- Type 4 is a closed numeric function: operands, procedures used by
  `if`/`ifelse`/`exec`/`repeat`, and arithmetic only.  It has no files,
  dictionaries, devices, names or host resources.
- The PDF spec already fixes its arity (`/Domain` and `/Range`) and its
  complete operator vocabulary.  Anything outside the subset is a compile
  rejection, so the interpreter remains the semantic fallback.
- General `.ps`/GS needs a much larger runtime and is a separate project; it
  must not become an unreviewed execution path for PDF content.

`docs/notes/display-ir-plan.md` already reserved this as GIR-6; this branch
opens the module and the wasm ABI, not the final renderer integration.

## 2. Reference projects

| Reference | What was borrowed | What was not |
|---|---|---|
| `~/src.note/rtcl` (`rtcl-jit`) | Per-unit `wasm-encoder` emission, a narrow ABI, compile rejection vs runtime fallback, nanopass-shaped code organisation | Tcl `ByteCode` IR, tagged-value ABI and GC/value-model machinery |
| `~/src.wasm/wasmforge` | Typed builder/index discipline, validation-first mindset, observable compile/fallback decisions | LLVM/native JIT, SIR/SSA machine backend and WFC cache |

The target is **wasm**, so this branch emits a `WebAssembly.Module` directly.
There is no native code, no executable-memory allocation and no LLVM link.
Native wasmtime execution is only a test/benchmark host.

## 3. Compiler

```text
PostScript source
  -> Token::{Number, Op, Proc}
  -> symbolic stack pass (resolves literal procedures, tracks constants)
  -> wasm memory-stack evaluator
  -> WebAssembly.Module
```

The runtime operand stack is a `[f32]` in linear memory with `SP` as a wasm
`i32` local.  This keeps `copy`, `index`, `roll`, arbitrary `ifelse` stack
shapes and nested procedures faithful without a static type system for the
PostScript stack.  Literal procedures never become runtime values: `if`,
`ifelse`, `exec` and a constant-count `repeat` resolve them at compile time.

Supported today:

- `add sub mul div idiv mod exp`, `neg abs sqrt sin cos ln log floor ceiling
  truncate round atan`
- `dup exch pop copy index roll`, `true false cvr`
- `eq ne gt ge lt le`, `and or bitshift not`
- `if ifelse exec repeat` (literal procedures; `repeat` body must be
  stack-neutral, count is runtime and capped at 10,000)
- `copy`/`index`/`roll` require constant arguments; this is how the real
  Type 4 streams are written and it makes the emitted code branch-free.

Rejected (caller keeps the interpreter):

- unknown operators, non-literal `exec`/`if`/`ifelse`, dynamic
  `copy`/`index`/`roll`, a procedure left on the operand stack, branch
  outputs with different stack shapes, stack-heavy `repeat` bodies.
- These are not silently treated as no-ops.

Transcendental functions are the only imports.  The module imports
`env.sin cos ln log exp atan2 pow` (`f32`), which the browser can bind to
`Math.*` and a native host can bind to Rust `f32` methods.  `sqrt`, `abs`,
`floor`, `ceil`, `trunc` and `copysign` are wasm instructions.  `round` is
emitted as `trunc(x + copysign(0.5, x))` to match Rust's half-away-from-zero.

## 4. ABI

The module exports `memory` and `eval(in_ptr, out_ptr, count) -> ()`.

| Address | Meaning |
|---|---|
| `0..32 KiB` | operand stack (`STACK_BYTES`) |
| `32768` | `in_ptr` default; `count * inputs` `f32` values |
| `65536` | `out_ptr` default; `count * outputs` `f32` values |

Memory is fixed at four 64 KiB pages; a caller batches so the output region
fits.  A batch is one cross-boundary call and loops inside wasm.  Inputs are
row-major, sample by sample.  Output selection copies the interpreter rule:
take the last `outputs` numeric values, or the first values padded with zeros
when the stack has fewer.

The module is self-contained and exposes no host-memory import.  The caller
writes/reads its exported memory, then caches the instance per
`(program hash, inputs, outputs, compiler revision)`.

## 5. Measurements

All numbers are from the checked-in emitter on the two `weird-silicon`
fixtures (`refs/misc/weird-silicon`, pinned in `refs.lock`), evaluated over a
513x513 lattice (263,169 samples) in Node 22 WebAssembly, with `Math.*`
imports.  They measure only `eval` batching (excluding PDF parsing), on a
machine with fluctuating load; ranges are three runs, not a gate yet.

| function | wasm bytes | 263k samples | interpreter observation |
|---|---:|---:|---:|
| `kilo_3d_sdf` object 6 | 1,746 | 14–19 ms | — |
| `kilo_3d_sdf` object 7 | 145,681 | 1.46–1.81 s | — |
| `kilo_siren_image` object 6 | 560,392 | 185–227 ms | >60 s for a 120 px (14.4k sample) thumbnail |
| `kilo_siren_image` object 8 | 445,924 | 139–187 ms | >60 s for a 120 px (14.4k sample) thumbnail |

The existing interpreter did not finish those thumbnails within 60 s, so the
SIREN rows are a lower-bound comparison of roughly three orders of magnitude
on the pathological programs.  SDF object 7 is dominated by its nested `sin`
networks and still completes a full 263k-sample grid in under two seconds.

Spot-checked samples match Ghostscript's evaluation to ~3e-8 (f32 rounding),
including the nested `ifelse`/`roll` SIREN branches.

Reproduce:

```bash
# Extract a Type 4 stream (mutool -b gives the decoded, unwrapped bytes).
mutool show -b refs/misc/weird-silicon/07-kilo-pdf/dist/kilo_siren_image.pdf 6 > /tmp/siren.ps
cargo run -p torcular-ps-jit --example emit -- 2 3 /tmp/siren.ps /tmp/siren.wasm
node crates/torcular-ps-jit/examples/bench.mjs /tmp/siren.wasm 513 -1.0039 1.0039
```

Unit tests use `wasmi` only as a validity/execution oracle:

```bash
cargo test -p torcular-ps-jit
cargo clippy -p torcular-ps-jit --all-targets
cargo check -p torcular-ps-jit --target wasm32-unknown-unknown
```

## 6. Renderer integration plan

Do not call the JIT per pixel.  The expensive Type 4 consumers build a whole
sample grid in one loop:

1. **Compile once at parse time.**  `parse_function` keeps the program source
   and arity; `ShadingFunction::Type4` holds an
   `Arc<OnceCell<Option<PsWasmModule>>>`.  The cache key is
   `sha256(source) + inputs + outputs + emitter revision`.
2. **Batch in `parse_sampled_shading`.**  Instead of
   `function.eval_inputs(&[x, y])` for every cell, build the `f32` input grid
   and call `eval` once (chunks of 512–1024 samples).  Mesh vertex evaluation
   can use the same batch API later.
3. **Inject the executor edge.**  `torcular-content` gets a
   `Type4Executor` trait/option (default: interpreter).  The wasm adapter
   implements it with `js_sys::WebAssembly`; native tests can use a host
   implementation.  No new dependency enters `content`'s default build; the
   module is optional.
4. **Fallback is explicit and counted.**  If compile, module validation,
   instantiation or batch execution fails, use the interpreter and increment a
   diagnostic counter (`ps_jit.rejects`, `ps_jit.fallbacks`), never silently
   produce a colour.
5. **Parity gate.**  Differential-test random points against the interpreter
   and the corpus raster (8-bit tolerance).  Math imports are f32 at the wasm
   boundary; JS `Math.*` computes in f64 then rounds, so compare pixels, not
   raw function bits.
6. **Security.**  The module is numeric and has no host call except the seven
   math functions.  Keep the fixed memory, cap `repeat`, reject unsupported
   operators, and let the host validate the module before instantiation.

Open questions before enabling by default:

- Caching/compile latency for large SIREN modules (~0.5 MB wasm, ~80 KB
  source); measure module compile + first batch against interpreter on real
  pages.
- Whether to lower the seven math imports to a small in-module polynomial
  implementation for browser consistency and to avoid per-call imports.
- Whether general shading mesh functions need a different batching shape.
- Full Ghostscript/PostScript is out of scope; it is not needed for PDF
  shading and would materially enlarge the trusted computing base.
