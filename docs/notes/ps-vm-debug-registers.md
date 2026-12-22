# PostScript VM debug/control registers and JS bridge

Status: implemented in `crates/torcular-content/src/ps_vm.rs` and exposed to
JavaScript by `TorcularPsVm` in `crates/torcular-web/src/ps_vm_debug.rs`.
Named registers follow the same contract style as `viewer-debug-registers.md`.

## Design rules (hot path vs control plane)

- The VM is a stack VM: every instruction is a fixed 32-bit word (`tag:8 |
  payload:24`); IR has no pointers.
- `DebugEnabled` is off by default.  Instruction-only work on the hot path
  performs no allocation, no formatting, no JS calls and no locks.
- Counters are fixed arrays (`opcode_counts`, 64-entry trace ring, 128-entry
  sampler ring).  Formatting/objects are created only on an explicit JS call.
- Debug counters and traces are gated by `DebugEnabled`; `StepLimit` always
  applies as a safety control.
- Breakpoints/step debugging are control-plane operations; they do not change
  normal execution when no breakpoint is installed.

## Control registers (read/write)

| Name | Type | Default | Semantics |
|---|---|---|---|
| `step_limit` | integer (`u64`) | `10_000_000` | Max instructions per `run`; `0` = unlimited. |
| `debug_enabled` | boolean (`0/1`) | `0` | Enables counters, opcode histogram, trace ring, samples, error reports. |
| `sample_period` | integer (`u32`) | `0` | Sample every N executed instructions (`0` off; requires `debug_enabled`). |

## Debug registers (read-only)

| Name | Meaning |
|---|---|
| `steps` | Executed instructions (debug clock). |
| `stack_depth` | Current operand stack depth. |
| `stack_peak` | High-water operand stack depth. |
| `execution_depth` | Current execution frame stack depth. |
| `dict_depth` | Dictionary stack depth (includes implicit systemdict). |
| `dict_bindings` | Active dictionary bindings (fast lookup gate). |
| `pages_emitted` | `showpage` count. |
| `last_opcode` | Last executed opcode (250–254 are literal/number/proc markers). |
| `dictionary_lookups` | User dictionary lookups. |
| `procedures_entered` | Procedure entries. |
| `errors` | Errors raised (including errors caught by `stopped`). |
| `current_proc` | Current IR procedure id. |
| `current_pc` | Current IR instruction pc. |
| `trace_count` | Total recorded trace-ring events (not just retained). |
| `sample_count` | Total sampler events. |
| `breakpoint_hits` | Breakpoint stops. |

Additional APIs: `read_opcode_count(opcode)` (per-opcode histogram),
`trace()` (chronological retained ring of `TraceFrame`), `samples()`
(chronological retained sampler ring), `last_error()` (`VmErrorReport` with
error text/kind, proc/pc, step, operand/execution depth and optional source
span), `current_span()`, `source_span(proc, pc)`.

## JS bridge

```js
import init, { TorcularPsVm } from './pkg/torcular_web.js';
await init();

// Original and translated sides are independent instances.
const original = new TorcularPsVm();
const translated = new TorcularPsVm();
original.loadSource('...ps...', 0);   // 0 = PostScript, 1 = Type4
translated.loadSource('...ps...', 0);
original.writeControl('debug_enabled', 1);
original.writeControl('sample_period', 16);

original.setBreakpoint(proc, pc);
const outcome = original.run();       // 0 Completed, 1 PageBoundary, 2 Breakpoint
original.step();                      // 0 Executed, 1 PageBoundary, 2 Completed
original.readControl('debug_enabled');
original.readDebug('stack_peak');
original.readOpcodeCount(opcode);
original.trace();                     // [{step, proc, pc, opcode, stackDepth}]
original.samples();
original.lastError();                 // null | {error, proc, pc, step, stackDepth, executionDepth, source}
original.currentSpan();               // null | {start, end, line, column}
original.checkpoint();                // PSVC v4 bytes
original.restoreCheckpoint(bytes);
original.readContext('fill_alpha');
original.writeContext('fill_alpha', 0.5);
original.pageSnapshot();              // compact PSPS v1 bytes (IR excluded)
original.restorePageSnapshot(bytes);  // digest checked against loaded program
original.pageContent();               // self-contained PSPC v2 (IR + context + snapshot)
original.pageProgramContent();        // minimal PSPC v2 (page PS + context only)
original.restorePageContent(bytes);   // replaces loaded program + VM state

// Reader page-jump cache reuses the viewer's unified CacheProvider
// (thumbnails use the same provider; prefixes are caller-owned).
await viewer.pageContentCache.putContent(page, contentBytes, 'original');
const content = await viewer.pageContentCache.getContent(page, 'original');
await viewer.pageContentCache.putSnapshot(page, snapshotBytes, 'translated');
const snapshot = await viewer.pageContentCache.getSnapshot(page, 'translated');
// Or directly through viewer.cache with ps-content| / ps-snapshot| keys.
```

`TorcularPsVm` keeps one VM per JS object; do not share a VM between the
original and translated sides.  Cache keys include the source/document
revision, side variant (`original`/`translated`) and page; page snapshots
carry a 32-byte program digest that restore verifies.  PSPC v2 does not accept
v1 bytes.

## Source spans and JIT PC map

- IR compiled through `parse_ps_program_spanned`/`compile_program_spanned`
  stores one `SourceSpan { start, end, line, column }` per instruction; errors
  expose it in `last_error().source`.
- `torcular-ps-jit` emits `Compiled.pc_map` (`proc`, `pc`, wasm body
  instruction index, source span) and a `torcular.pcmap` wasm custom section
  for sampling profilers/stack unwinders.  JIT runtime instrumentation remains
  debug-gated; prefer host sampling for hot paths.

## Trace record/replay

`cargo run -p torcular-content --example ps_vm_trace -- --record FILE SOURCE`
records a `PSRT` bundle (initial unit-host checkpoint + trace frames);
`--replay FILE` restores the checkpoint, executes again and compares frames.

## Snapshot recommended for host debuggers

Take a snapshot only on demand (never per instruction): control registers,
debug register table, current source span, last error report, retained trace
ring, retained sample ring, opcode histogram, and checkpoint bytes if needed.
