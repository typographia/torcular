# PostScript/GS VM mode design

Status: prototype core in `torcular-content/src/ps_vm.rs`; the VM is the
default execution mode (`PostScriptMode::Vm`).  The legacy tree interpreter
(`PostScriptMode::Interp`, `PsValue`, `eval_postscript`, `eval_type4_legacy`)
is deprecated and lives behind the non-default `interp` Cargo feature; with
the feature off (the default) it is completely stripped and the
`PostScriptMode::Interp` variant does not exist.  Build with
`--features interp` only for legacy comparison tests.  PDF content operators
are not migrated yet.

## Pipeline: source -> IR -> VM | WASM JIT

Current path (one IR, two consumers):

```text
PS/Type4 source
  -> PsToken AST (numbers, names, /literal, //immediate, strings, procs)
  -> PsProgram IR (binary-encodable, no pointers)
       code: 8 KiB code pages of fixed 4-byte instruction words
       names: Vec<String>    referenced by 24-bit id
       strings: Vec<Vec<u8>> referenced by 24-bit id
       numbers: Vec<f32>     constant pool referenced by 24-bit id
       procs: Vec<ProcInfo>  (start: u32, len: u32) ranges in code
  -> VM (default PostScriptMode::Vm, default engine)
  -> WASM JIT (feature `ps-jit`, default-enabled, optional via --no-default-features)
  (legacy tree evaluator: feature `interp`, default off, stripped when disabled)
```

Code lives in fixed 8 KiB pages (2048 instructions per page; only the small
page table grows), so building or decoding large programs does not repeatedly
reallocate one large `Vec<Inst>`.  Procedure iteration crosses page boundaries
via a range iterator; procedures remain `(start, len)` numeric ranges.

`Inst` is a 32-bit stack-VM instruction word (`tag:8 | payload:24`), not a
64-bit ISA: `Op(OpCode)`, or a 24-bit index into the names/strings/numbers/proc
tables.  No instruction contains a pointer or `Arc`; procedure references,
names, strings, numeric constants and code ranges are numeric indices.
`Inst` is 4 bytes (asserted at compile time), so an 8 KiB page holds 2048
instructions.  `PsProgram::encode()`/`decode()` round-trip the exact IR as a
little-endian byte stream (`magic PSIR`, version 3, tables, spans, then one
4-byte word per instruction).  The opcode namespace was extended append-only
with IDs 128-135 for alpha/blend/text-render fidelity state and IDs 136-146
for PDF group/pattern/shading operators; instruction width and PSIR v3 layout
are unchanged.

The VM and `torcular-ps-jit` both consume `PsProgram`; the JIT no longer owns
a second parser/token tree.  The JIT remains a core-subset compiler: it accepts
numeric/control/graphics-state/path programs plus a tagged-heap subset
(literal names, strings, arrays, dictionaries and `save`/`restore`), and
supports bounded tagged runtime procedure values, executable dynamic names/
runtime `Name` lookup, dynamic
`exec`/`if`/`ifelse`/`repeat`/`loop`/`for`/`forall`/`stopped` dispatch and
host-command graphics helpers, but rejects unsupported operators, while the
VM must be able to execute every IR
instruction and keeps interpreter fallback semantics for the renderer.
`CompileOptions` selects the Type 4 (state commands suppressed) or PostScript
(page-state command protocol) emit mode.

There is no Ghostscript/PDF frontend in this crate: we are not calling `gs`.
Ghostscript itself parses PostScript into executable procedure objects and its
PDF interpreter is written in PostScript, i.e. `PS objects -> PS VM` (PDF:
`PDF -> GS PostScript interpreter -> PS objects -> PS VM`).  Our direction is
`frontend -> shared IR -> {VM, wasm JIT}`.

## Why a VM mode

The legacy interpreter is a tree-walking dispatcher with recursive procedure
evaluation (`eval_postscript`): it has a local operand vector and Rust call
stack, so there is no explicit state that can be checkpointed at a page
boundary.  A Ghostscript/PostScript-style VM makes that state explicit:

- operand stack, execution stack, dictionary stack, save chain;
- a host state slot `G` for graphics/device state (future `GraphicsState`,
  page device and output device);
- page-boundary checkpoints after `showpage`, with snapshotted dictionary and
  value containers.

## Current state model

`Vm<G>` (`ps_vm.rs`):

- `operands: Vec<Value>` — numbers, booleans, executable procedures, names,
  strings, arrays, dictionaries, marks and save objects;
- `exec: Vec<ExecFrame>` — explicit procedure/repeat/loop/forall/for/stopped
  frames over `(proc: u32, pc: u32)` into `PsProgram`; no token-tree clone per
  step, control flow is resumable and survives a checkpoint;
- `dicts: Vec<PsDict>` — user dictionary stack; built-in operators are the
  implicit system dictionary.  `PsDict` is a mutable handle
  (`Arc<RefCell<BTreeMap<...>>>`) so `def`/`put`/`store` mutate shared
  dictionaries; checkpoints and saves use `PsDict::snapshot` to detach maps;
- `saves: Vec<SaveFrame>` — `save`/`restore` rollback with dictionary
  snapshots and an undo log for array/string/dictionary mutations;
- `host: G` — host graphics/device state (future `GraphicsState`, page device
  and output device); `gsave`/`grestore` snapshot this host state;
- `fonts: Vec<(u32, FontMetrics)>` — host-registered glyph advances for the
  numeric font ids used by `setfontid`/`show`; serialized in checkpoints,
  page snapshots and page content;
  `Vm::with_program` gives each original/translated side an independent VM;
- `pages_emitted: u32` — incremented by `showpage`; `Vm::reset_for_page`
  clears and shrinks per-page stacks/saves/host commands for page-jump reuse;
  `Vm::gc_saves` drops save frames unreachable from the operand/dictionary/
  execution graph and releases later frames' dict snapshots while retaining
  undo needed for an earlier live save;

`VmCheckpoint<G>` captures all of the above.  `run()` returns
`RunOutcome::PageBoundary` after executing `showpage`, leaving the remaining
execution frames in place.  The host can cache the checkpoint as the state at
the start of the next page and resume with `restore_checkpoint` + `run()`,
without replaying earlier pages.  The unit test
`checkpoint_at_page_boundary_resumes_without_replaying_page_one` pins this.

Performance shape: known operators compile to `OpCode` (no string `match` per
execute), procedure frames hold `(proc: u32, pc: u32)` into the shared
`PsProgram` (no token clone), Type 4 skips dictionary lookup while no user
dictionary has bindings, and `ShadingFunction::Type4` caches one compiled
`Arc<PsProgram>` in an `Arc<OnceLock>`.  `eval_type4_vm_batch()` reuses one VM
across all samples when no wasm JIT host is installed.

The checkpoint deliberately does not contain:

- rendered bitmaps, display lists or glyph bitmaps (derived output);
- compiled wasm modules (JIT cache/derived state);
- decoded images at preview resolution.

Those are rebuilt from the restored VM state at the target device resolution.

## Translation mode: independent original/translated VMs

A reader may hold two independent PostScript programs for one displayed file:
one for the original text and one for the translated text.  Model them as two
independent `Vm` instances, each constructed with its own immutable
`Arc<PsProgram>` (`Vm::with_program`) and its own host/device state, stacks,
dictionaries and checkpoints.  The shared IR is immutable and has no process
state; the engine selection (`PostScriptMode`) is global policy only, not VM
state.  Do not swap one VM's program under live frames or reuse a checkpoint
across sides.

Checkpoint cache keys must include the side/variant (`original` vs
`translated`) and the program identity/hash in addition to page index and
document revision.  The wasm JIT's slot cache may share a compiled module only
when `(source, inputs, outputs)` match; otherwise each side needs its own
slot/module.

## Equality-saturation IR optimization (`ps_egraph`)

`PsProgram::optimize()` runs the shared e-graph pass in
`torcular-content/src/ps_egraph.rs`.  Expression nodes (`Num`, `Var`, unary
and binary modeled ops) are hash-consed into e-classes; union-find plus
rebuild merges congruent nodes, the saturation loop applies exact `f32`
rewrites, and cost-based extraction emits a cheaper postfix tree.

Rules are limited to bit-exact VM/JIT semantics: constant folding for
`add/sub/mul/div/idiv/neg/abs/sqrt/floor/ceiling/round/truncate/cvr/cvi`
(`sin/cos/ln/log/exp/atan/mod` are never folded because they are host-libm or
mode dependent), idempotent unary chains (`abs`, `floor`, `ceiling`, `round`,
`truncate`, `cvr`, `cvi`), double negation on statically numeric values, and
`abs(neg(x)) -> abs(x)` with the same numeric guard.  Each replacement slice
must be strictly shorter and is validated by simulating the postfix stream on
the virtual input stack (`term_matches_stack`), so a rewrite cannot reorder
operand-stack consumption.  Stack-local passes then cover common shader
shapes: a peephole closure folds adjacent constant chains, `Number Dup
<foldable binary>` (`2 dup mul -> 4`), `Dup Pop`, `Exch Exch`, `Dup Exch`,
`Exch Dup Exch` and `Exch Add/Mul`; a constant-stack window evaluator folds
longer self-contained sequences across `dup/exch/pop/copy/index/roll` (for
example `2 dup dup mul mul -> 8`, constant roll/copy/index results, dead
`number pop` pairs) while aborting whenever an operand could come from the
external stack.  `PsProgram::encode()` recompacts the number table (unused
constants dropped).  Peephole rewrites that would assume enough operands are
present (`1 copy -> dup`, `0 index -> dup`, `2 1 roll -> exch`) are
deliberately not applied: Type 4 treats an out-of-range copy/index/roll as a
no-op, so the optimizer must preserve that underflow behavior.  `PsProgram`
caches its SHA-256 digest (`PsProgram::digest`) after the first call; page
snapshots and restores compare the cached digest instead of re-encoding the
IR.

The pass is enabled on the Type 4 compile paths used by page rendering:
`compile_program_optimized` (VM shading path) and `ps_jit::compile_with` /
`compile_tokens_with` (wasm JIT); the same optimized `PsProgram` feeds both
consumers and keeps the program digest/snapshot contract.  In the Type 4
batch loop `Vm::push_compiled` reuses the cached 32-byte program digest when
the same shared program `Arc` is pushed per sample, so shading grids do not
re-hash the IR on every sample.  Verification: unit tests in `ps_egraph`
(constant folding, shader `dup`/stack-window chains, stack-effect shapes,
spans, numeric-guard cases, 240 random numeric programs compared bit-for-bit
against the unoptimized VM), substantive `torcular-ps-jit` fuzz including
optimized-VM vs optimized-JIT parity, and the full content library suite.

## Context registers and compact page snapshots (`ps_vm`)

`ContextRegisters` is a fixed 25-slot bank of named `f32` registers
(`ContextRegister`: page/device size and scale, origin, matrix, line/miter/
dash, fill/stroke colours, alpha).  Only written slots are present in the
presence mask, so reading a pristine bank costs nothing and the serialized
form is a varint mask plus the set values.  The numeric host interface adds a
second 56-slot presence-mask bank `HostRegisters` (`HostRegister`: line
join/cap/dash, text state and matrix, path/clip state, blend/overprint,
page rotation/DPI/box, output intent), a `device_flags` control register, and
a bounded queue of numeric `HostCommand { opcode, args[8] }` commands
(`HostCommandOpcode` path/text/image/page plus axial/radial shading, tiling
pattern, soft-mask and fill+stroke commands, save/restore and fill/stroke
colour/line/dash state commands, 46 append-only opcodes, limit 65,536).  Hosts read/write registers and drain commands without any host trait
or struct in the hot path; the legacy `host: G` slot remains for optional
opaque host payloads.  `TorcularPsVm.runRenderCommands` pairs each drained
command with the register snapshot of the emitting instruction; the browser
`ps-renderer.js` consumes that stream on Canvas2D, and the viewer `?ps=1`
page-jump path restores `PSPC` content through the dual-VM cache scheduler.
The contract is documented in `ps-vm-debug-registers.md`.
`gsave`/`grestore` snapshot the numeric context/host banks and device flags
(`NumericGState`) alongside the legacy host `G` stack.

Two checkpoint codecs coexist:

- **PSVC v21** (`VmCheckpoint`, self-contained host-independent debug/JS
  restore): context, host-register and device-flag banks, host-command queue,
  program IR, font metrics and full VM state; decode accepts only v21.
- **PSPC v20** (`PageContent`, reader-facing content/snapshot unit): embeds the
  shared `PsProgram` IR, the context/host register banks, device flags, the
  host font-metrics, image, shading and sandboxed-file tables and the target
  payload.
  `PageTarget::Vm` carries either a compact `PSPS` snapshot (`from_vm`, for
  pages that depend on prior VM stacks/dicts/saves) or no snapshot
  (`from_vm_minimal` / `from_page_program`, the minimal "context + page PS"
  form: restoring resets the VM and pushes the page program entry);
  `PageTarget::Jit` carries `JitPageState` (arity, memory mode and optional
  precompiled wasm bytes); `compile_page_content_with_mode` stores the emit
  mode in the `PSPC` header (`PageContent::from_jit_with_mode`), so embedded
  wasm bytes and lazy recompilation preserve PostScript host commands.
  `PageContent::decode` + `restore_vm` restores it
  without separately retaining the program IR, and `ps_jit::compile_page_content`
  / `restore_page_content` do the same for the JIT target (restoring embedded
  wasm bytes or recompiling from the embedded IR).  PSPC v20 intentionally
  rejects v1-v19 bytes (no compatibility path).  For fastest page jumps prefer
  minimal content (context + page PS) when the page program is self-contained;
  use the snapshot form only when the page depends on prior VM state.  The JS
  reader stores serialized `PSPC`/`PSPS` bytes through the existing unified JS
  `CacheProvider` (`viewer.cache` / `viewer.pageContentCache`, prefixes
  `ps-content|` and `ps-snapshot|`); there is no separate wasm cache wrapper.
- **PSPS v18** (`PageSnapshot`, page-level jump cache): header is magic `PSPS`,
  version, mode, 32-byte SHA-256 program digest and compact varints, followed
  by interned strings, identity-deduplicated object graph (shared
  arrays/dicts/aliases and cycles preserved), operands/frames/saves/dicts,
  context/host register banks, device flags, font metrics, numeric gsave
  stack, host-command queue and host/gstate codec payloads.  Decode accepts
  only v18.  It does not embed the
  program IR or debug/trace state: the host retains `Arc<PsProgram>` and
  checks the digest on `Vm::restore_page_snapshot`.  A snapshot of a program
  with >8 KiB of IR stays under 512 bytes in the unit test.  The
  `TorcularPsVm` JS bridge exports `readContext`/`writeContext`/
  `clearContext`/`pageSnapshot`/`restorePageSnapshot` and
  `pageContent`/`pageProgramContent`/`restorePageContent`; reader caching
  reuses the unified JS `CacheProvider` (`ps-snapshot|` / `ps-content|`
  prefixes, `viewer.pageContentCache` helpers) instead of a wasm cache.
  Snapshot decode validates procedure/pc references against the program before
  materializing state.

## Control and debug registers

The VM is stack-based (the PostScript execution model), not a general
register-file bytecode VM; it still exposes explicit host-visible registers:

- Control registers (`ControlRegister`, `read_control`/`write_control`):
  `StepLimit` (default 10,000,000, `0` = unlimited) and `DebugEnabled`.
- Debug registers (`DebugRegister`, `read_debug`, `reset_debug`): `Steps`,
  `StackDepth`, `StackPeak`, `ExecutionDepth`, `DictDepth`, `DictBindings`,
  `PagesEmitted`, `LastOpcode`, `DictionaryLookups`, `ProceduresEntered`,
  `Errors`, `CurrentProc`, `CurrentPc`, `TraceCount`.
- Additional optional observability (contract in
  `docs/notes/ps-vm-debug-registers.md`): per-opcode histogram
  (`read_opcode_count`), fixed 64-entry `TraceFrame` ring (`trace()`), fixed
  128-entry sampler ring (`samples()` with `SamplePeriod`), breakpoints and
  single-step (`set_breakpoint`, `step`, `RunOutcome::Breakpoint`),
  `last_error()` (`VmErrorReport` with error, proc/pc, step, operand/execution
  depth and source span), `current_span`/`source_span`, context/host
  watchpoints (`RunOutcome::Breakpoint`/`StepOutcome::Breakpoint`), and a JS
  `TorcularPsVm` bridge.  Counters/trace/sampling are gated by
  `DebugEnabled`.
- Checkpoints include control state and debug counters; `restore_checkpoint`
  restores them together with the VM stacks, host `G`, page counter and IR
  program handle.

### Observability practice for a stack VM

Industry practice separates always-on cheap counters from opt-in tracing:

1. Keep the hot path allocation-free: fixed arrays for per-opcode counters and
   a bounded ring buffer for recent frames; update only when `DebugEnabled` is
   set.  Never format strings or call JS/locks per instruction.
2. Expose a stable snapshot/register surface (`pc`, proc id, stack depth,
   stack peak, execution depth, dict depth, steps, last opcode, error report)
   plus a small recent trace ring; let the host dump it on demand.
3. Keep structured error records (error kind + current proc/pc + stack depths)
   instead of only a formatted message; this is what makes stack-VM failures
   diagnosable.
4. Add per-opcode histograms / stack high-water marks for profiling; for JIT
   hot paths prefer sampling or debug-gated instrumentation over per-instruction
   logging.  Keep a PC/proc map (and eventually source spans) for flame graphs
   and stack traces.
5. Use instruction/step limits and checkpoint snapshots as control-plane
   tools; add pause/step/breakpoints only behind the debug-control path.
6. Export the snapshot and counters through the host debugging registers (see
   `viewer-debug-registers.md` pattern) with a separate contract document.

## Compatibility mode

`VmMode::Type4` keeps the legacy numeric behaviour used by PDF Type 4
fallback: missing operands read as zero, unknown names are ignored, logical
operators keep the old boolean results, `sqrt`/`ln`/`log` keep the legacy
clamps (including Rust NaN-ignoring `max`), and `mod` keeps the legacy
`rem_euclid` result (the JIT implements the same formula).  `VmMode::PostScript`
is strict, uses integer bitwise operators, and `mod` uses the truncated
remainder with the dividend's sign like Ghostscript (`a - trunc(a / b) * b`).
`eval_type4` always uses the VM
unless the `interp` feature is compiled and
`set_postscript_mode(PostScriptMode::Interp)` is selected.  With the default
features the deprecated `PsValue`/`eval_postscript`/`eval_type4_legacy`
evaluator is not compiled at all; `parse_postscript` is a thin wrapper over
the shared `ps_vm::parse_ps_program` parser rather than a second parser.

## Migration path for the PDF interpreter

The deprecated `interp` path (only compiled with feature `interp`) stays as
an optional semantic reference.  A later slice can bind PDF operators as VM
built-ins without rewriting them all at once:

1. Compile/lower a PDF page content stream into VM tokens where the operator
   names are dictionary procedures (the Ghostscript PDF-interpreter model).
2. Put resource dictionaries on `dicts`; make `Do`, Type3 CharProcs and
   annotation appearances push execution frames instead of recursing on the
   Rust stack.
3. Store the current `GraphicsState` stack and page device in the `host: G`
   slot; checkpoint `G` together with the VM stacks.
4. Keep `LayoutPage`/`DisplayList` as the per-page output, separate from the
   checkpoint.  Preview may save a checkpoint, but sharp render reruns the
   page output at target DPI from the restored state.
5. Invalidate checkpoints when document resources, form values, optional
   content configuration or device parameters change.

## Format version and migration policy

The page/checkpoint formats are versioned independently and intentionally
carry no migration code:

- `PSIR` v3 is the shared program IR (spans included); both VM and JIT decode
  only the current version.
- `PSVC` v21 is the self-contained `VmCheckpoint`; it rejects v1-v20.
- `PSPS` v18 is the compact page snapshot; it rejects v1-v17.
- `PSPC` v20 is page content (IR + context/host banks + target payload); it
  rejects v1-v19.
- `PSRT` v1 is the trace record/replay bundle.

A change to instruction encoding, register/command layout, or the object
graph bumps the affected format and updates every producer/consumer in the
same commit.  Reader page caches must drop entries whose format version is
older than the running build; there is no dual-decoder path.  This is
deliberate: cached page state is derived data and can always be rebuilt from
the source page/PS program.

### Implemented PDF lowering slice

`ps_vm/pdf.rs` lowers a PDF content stream's path/state subset to PostScript
source and compiles it for the VM: `q`/`Q`, `cm`, `w`/`J`/`j`/`M`, `d`,
`m`/`l`/`c`/`v`/`y`/`h`/`re`, `n`, `f`/`F`/`f*`, `S`/`s`, `W`/`W*`, device
colour state `g`/`G`/`rg`/`RG`/`k`/`K` (fill/stroke colour-space codes
`1`/`3`/`4`), and simple text (`BT`/`ET`, `Tf`, `Tc`/`Tw`/`Tz`/`TL`,
`Tm`/`Td`/`TD`/`T*`, `Tj`/`TJ`/`'`/`"`) when a font resolver supplies
one-byte advances.  It deliberately
rejects text (`BT`/`Tf`/`Tj`), colour-space/resource operators
(`cs`/`scn`/`gs`/`Do`), images and forms, so the caller keeps the legacy
interpreter for those pages.  `compile_pdf_content` and
`PageContent::from_pdf_content` expose the slice; the resulting VM emits the
same numeric host commands as a PS page (`pdf_content_subset_lowers_to_vm_host_commands`).
`pdf_page_content(document, page_id, context, mode)` builds minimal page
content directly from a PDF page (page `/Font` resources resolved through the
legacy `Font` table); `TorcularDocument.pageContent` exposes the same bytes to
the viewer.  `compile_pdf_content_with_fonts`/
`PageContent::from_pdf_content_with_fonts` carry the resolved font table.  Full resource colour-space/ExtGState/image/
XObject/CID-font lowering and `DisplayList` parity remain open.

## Checkpoint invalidation conditions

A cached checkpoint is valid only for the exact document revision, VM mode and
device configuration used to produce it.  Invalidate and rebuild on any of:

- source bytes / incremental revision / password or encryption state change;
- page tree, page box, rotation or content/resource object change;
- fonts, font substitution, CMap/encoding or glyph/resource cache changes;
- image/XObject/shading/pattern/form/annotation appearance resource changes;
- `NeedAppearances`, filled form values, annotation edits, redaction edits or
  JavaScript field updates;
- Optional Content Group visibility/default configuration changes;
- output intent, default color spaces, ICC/rendering intent/BPC state change;
- target device parameters (output DPI, color/device profile, page device,
  graphics state initialization) or a different `host: G` configuration;
- changing between `PostScriptMode::Vm` and the deprecated
  `PostScriptMode::Interp`, or changing VM mode (`Type4` vs `PostScript`);
- switching the page/data side (`original` vs `translated`), changing its
  `PsProgram` IR bytes, or restoring a checkpoint from a different VM
  instance/program;
- a save/restore chain or operand/execution stack state that is not at a
  clean page boundary (only `showpage` boundaries are cacheable).

Checkpoints are immutable deep snapshots.  `VmCheckpoint<G>` has a binary
`PSVC` v21 `encode`/`decode` round-trip (program IR + stacks + dicts + save/undo
chain + page/control state + context/host register banks + device flags +
numeric gsave stack + host-command queue + sample period + breakpoints + host
`G`/gsave state; decode accepts only v21; transient debug counters reset on
load).  Host state is serialized through the [`CheckpointHostCodec`] trait
(`()` encodes an empty payload; a real graphics host implements its own
codec).  `CheckpointCache<G>` bounds in-memory
checkpoints with LRU entry/byte limits and `estimated_bytes()`.

For reader page jumps, `PageSnapshot` (`ps_vm/snapshot.rs`, magic `PSPS`
version 5) is the compact page-level serialization: header carries version,
mode, a 32-byte SHA-256 program digest and varints for page count / save
boundary / step limit, then interned strings and an identity-deduplicated
object graph (aliases, shared mutable containers and cycles preserved) plus
operand/execution frames, dictionaries, saves, context/host register banks,
device flags, numeric gsave stack, host-command queue and host/gstate
payloads.  The program IR is never embedded (the host keeps
`Arc<PsProgram>` and `Vm::restore_page_snapshot` verifies the digest), and
debug/trace state is excluded.  A snapshot for a >8 KiB program is under
512 bytes in the unit test.  `torcular-web/src/ps_vm_debug.rs` exports
`readContext`/`writeContext`/`clearContext`/`pageSnapshot`/
`restorePageSnapshot` for the viewer; persistence uses the viewer's unified
JS `CacheProvider` (`ps-snapshot|` prefix).

## Known gaps

- **PDF VM gaps**: `compile_pdf_content`/`pdf_page_content` lower a PDF page
  slice to the VM, including axial/radial shadings, sampled/mesh raster
  shadings, shading patterns, 1/2/4/8/16-bit raw/inline images, image masks
  and raw grayscale SMask alpha, 4-byte embedded-CMap codespaces (including
  `ShowTextWide`), per-glyph vertical origins, Type3 CharProc glyph lowering,
  stored annotation appearance frames, generated vector annotation
  appearances and generated FreeText/widget appearances (including Type3
  `/DA` fonts), tiling pattern tiles and ExtGState alpha/luminosity soft-mask
  groups and mask-only form groups (cells also replay shadings, nested tiling
  patterns, soft masks and inline images); per-font sparse text maps
  (ToUnicode/encoding overrides) reach the JS renderer through
  `fontInfo.textMap`; embedded font programs also travel in `FontMetrics`
  and reach JS as `fontInfo.fontData`/`fontFormat` for `FontFace`
  registration; the Canvas2D renderer batches contiguous embedded-font glyphs
  into one `fillText`/`strokeText` string after a `measureText` check against
  the VM advances (bounded horizontal scaling when shaping changes the run
  width, per-glyph fallback when widths diverge too far), while vertical
  glyph variants and complex shaping and broader `DisplayList`/`LayoutPage`
  parity remain open (knockout and DeviceCMYK groups, cell text/non-text ops
  and `EndText` boundaries have since landed); the first output slices
  provide `layout_page_from_page_content` (VM text commands into a grouped
  `LayoutPage` with text-map and WinAnsi/UTF-16BE/Shift-JIS/GBK decode and the
  full text-matrix linear part for rotated/scaled glyph styles/advances) and `display_list_from_page_content` (VM path/paint, image, `sh`, shading and
  tiling pattern commands into `DrawOp::Path`/`DrawOp::Image`/`DrawOp::Shading`/
  `DrawOp::TilingPattern`, with isolated/gray group, clip and soft-mask
  wrappers).  A page `/Group` with a one-component space lowers as an
  isolated gray group around page content (annotation appearances stay
  outside); `/DeviceCMYK` and knockout page groups reject to fallback.
  `BMC`/`EMC` marked
  content is ignored.
- **PostScript graphics/device gaps**: core stack/arithmetic/control,
  dictionary/array/string access, `forall`/`for`/`loop`/`exit`/`stopped`,
  `save/restore` (dict + array/string undo), graphics/path/colour/text/image
  operators, `gsave`/`grestore` host snapshots and `showpage` page boundaries
  are in the VM; codec-image raw masks now travel as `ImageAlphaMask`
  metadata in `ImageSpec` (serialized in `PSVC`/`PSPS`/`PSPC` and exposed to
  the JS renderer as `imageInfo.alphaMask`); DCT, JPX, CCITT Group 4 and
  JBIG2 payloads with non-device colour spaces decode content-side
  (`jpeg-decoder`/`hayro-jpeg2000`/`fax`/`hayro-jbig2`) and reuse the raw
  conversion path (JPX embedded alpha becomes coverage alpha), while real
  page-device output remains open.  Raw CMYK-base and
  resolved-gray `/SMask` spaces combine into RGBA without a rasterizer, and
  raw multi-component DeviceN images fold 1/2/4/8/16-bit samples including
  colour-key `/Mask` arrays (into a Gray `/SMask`); codec-encoded DeviceN
  payloads still report a diagnostic.  `Vm::set_image_decoder`
  (`image_rasterizer_decoder(Arc<dyn ImageRasterizer>)`) lets a host route PS
  `image` dictionaries through the shared PDF image path and display
  rasterizer, covering codec masks and non-device colour spaces.
- **Save/restore memory**: undo covers array/string/dictionary mutations after
  `save`; save-object GC and `reset_for_page` reclamation are implemented.
  Checkpoint decode resets transient debug counters; host state serialization
  works for any `G: CheckpointHostCodec` (unit tests cover a non-unit host and
  gsave stack).
- **JIT lowering**: `torcular-ps-jit` consumes the shared IR and emits a PC
  map/source spans; runtime `repeat` counts, Type 4 copy/index/roll
  truncation/out-of-range no-ops and large-value `round` now match the VM.
  Runtime `roll` count/shift, runtime `copy`/`index` (dynamic stack mode:
  subsequent numeric/stack ops still compile; control ops needing literal
  procedures reject), constant-count shape-changing `repeat` bodies
  (unrolled up to 64 iterations), `if`/`ifelse` with differing branch stack
  shapes, `loop`/`exit`/`stopped`/`for`/`forall` with literal procedures and
  `mark`/`counttomark`/`cleartomark`, tagged names/strings/arrays/dictionaries
  and `save`/`restore`, dynamic procedures with `exec`/`if`/`ifelse`/`repeat`/
  `loop`/`for`/`forall`/`stopped`, nested `forall` snapshots, `gsave`/
  `setfont` for baked-font operands (static and runtime), `showimageid`,
  nested `forall` snapshots, `gsave`/`grestore`, `showpage`, and baked-font
  `show` (code shapes 1..4, vertical metrics) are supported.  The JIT also
  executes the numeric graphics-state operators, fidelity state
  (alpha/blend/text-render) operators, PDF group/pattern/shading operators
  (`fillstroke`/`eofillstroke`, `begingroup`/`endgroup`, `setsoftmask`/
  `clearsoftmask`, `setfillpattern`/`setstrokepattern`, `setfillshading`/
  `setstrokeshading`, `showshading`) and path construction/painting
  operators, writing the same context/host banks and numeric host-command
  queue in scratch memory as the VM (bounded queue; see `ps-wasm-jit.md`).
  Sparse width overrides are baked as width runs, embedded CMap codespace
  ranges drive the show splitter; codes beyond the exact `ShowText` range emit
  `ShowTextWide` with a per-glyph `SetTextMatrix` snapshot, and `/W2` vertical
  origins are baked for vertical `show`.  Unknown font ids (no baked
  metrics) follow the VM's zero-width, single-byte `show`/`setfont` behavior
  in the JIT.  It still rejects the `image` dictionary operator, over-budget
  font tables and device operators; dynamic
  procedure bodies needing unsupported ops reject at
  compile time, and control ops after a dynamic stack operation are rejected.
  It lowers control flow itself rather than using shared jump/loop IR
  instructions.  Page content for the JIT target is serializable via
  `PageContent`/`JitPageState` (with optional precompiled wasm bytes).
- **IR/checkpoint transport**: IR binary encode/decode (PSIR v3, with source
  spans), generic-host checkpoint encode/decode (PSVC v21, `CheckpointHostCodec`)
  and `CheckpointCache` budgets are implemented; cross-version migration and a
  production graphics-host codec remain open.
- **Viewer integration for dual VMs**: the VM/IR supports two independent
  instances per document, but the viewer/worker scheduler and per-side
  checkpoint cache wiring are not implemented yet.
- **Observability remaining**: source spans, sampler, breakpoints/step,
  JS debug bridge, JIT PC map/custom section and trace record/replay are
  implemented; full debugger UI/watchpoints and source-level stepping UI
  remain host work rather than VM gaps.
- **Verification**: unit tests cover the new IR round-trip, 8 KiB code-page
  boundaries, VM core operations, registers/trace/opcode histogram/error
  report, page checkpoints and independent original/translated VMs; feature
  combinations (`default`, `--no-default-features`, `--features interp`,
  `--no-default-features --features interp`, wasm32) are checked.  Two
  differential gates now exist: `crates/torcular-ps-jit/tests/fuzz.rs`
  (deterministic VM-vs-JIT comparison on generated Type 4 programs over the
  shared IR) and `crates/torcular-content/tests/gs_diff.rs` (core
  `VmMode::PostScript` programs compared with a local Ghostscript, skipped
  when `gs` is absent or `TORCULAR_SKIP_GS_DIFF` is set).  They caught and
  fixed JIT `copy` offsets above one, JIT `mod` sign handling, and
  NaN-clamp differences between Rust `f32::max` and wasm `f32.max`; the
  coverage is still a bounded subset rather than the full PS language.
