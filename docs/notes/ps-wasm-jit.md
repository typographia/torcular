# PostScript / Type 4 → WebAssembly JIT (experiment)

Branches: `feat/ps-wasm-jit` (root, `torcular-content`, `torcular-web`)  
Emitter: `torcular-content/src/ps_jit.rs` (feature `ps-jit`); standalone
harness: `crates/torcular-ps-jit`  
Status: wired into the sampled-shading grid path and the browser worker
behind the wasm table-slot host protocol; native/default builds keep the
interpreter.  A tagged-heap subset now covers names, strings, dictionaries,
arrays and `save`/`restore` in addition to numeric Type 4.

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
  must not become an unreviewed execution path for PDF content.  The
  tagged-heap extension below widens the accepted VM core subset (names,
  strings, dictionaries, arrays, `save`/`restore`) and supports bounded
  runtime procedure values / dynamic `exec` and executable dynamic names,
  while unsupported procedure bodies still fall back to the interpreter.

`docs/notes/display-ir-plan.md` already reserved this as GIR-6; this branch
opens the module and the wasm ABI, not the final renderer integration.

## 2. Reference projects

| Reference | What was borrowed | What was not |
|---|---|---|
| `~/src.note/rtcl` (`rtcl-jit`) | Per-unit `wasm-encoder` emission, a narrow ABI, compile rejection vs runtime fallback, **pre-allocated `__indirect_function_table` stub pool + direct `call_indirect`**, `--keep-lld-exports` build recipe | Tcl `ByteCode` IR, tagged-value ABI and GC/value-model machinery |
| `~/src.wasm/unkernel` | Host compiles generated wasm synchronously against the shared `env.memory`, patches a table slot, compile/free failure returns to interpreter; GC/retention concerns for freed modules | AArch64/kwemu ISA lowering and its kernel runtime |
| `~/src.wasm/wasmforge` | Typed builder/index discipline, validation-first mindset, observable compile/fallback decisions | LLVM/native JIT, SIR/SSA machine backend and WFC cache |

The target is **wasm**, so this branch emits a `WebAssembly.Module` directly.
There is no native code, no executable-memory allocation and no LLVM link.
Native wasmtime/wasmi execution is only a test/benchmark host.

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
PostScript stack.  Literal procedures are materialized as tagged procedure
values (`TAG_PROC`, payload = IR procedure id); when a literal procedure is
statically consumed by `if`, `ifelse`, `exec` or `repeat`, the compiler still
inlines its body for the numeric fast path.  Procedure values stored in
arrays/dictionaries/strings, copied on the stack or loaded at runtime are real
values; dynamic `exec`, `if` and `ifelse` dispatch them through `CallProc` to
compiled procedure functions (see "Runtime procedures" below).

Supported today:

- `add sub mul div idiv mod exp`, `neg abs sqrt sin cos ln log floor ceiling
  truncate round atan`
- `dup exch pop copy index roll`, `true false cvr`
- `eq ne gt ge lt le`, `and or bitshift not`
- `if ifelse exec repeat` (literal procedures inline; `repeat` count is
  runtime and capped at 10,000, matching the VM's truncation/clamping; a
  stack-neutral body loops, while a constant count up to 64 unrolls a
  shape-changing body)
- runtime procedure values and dynamic `exec`/`if`/`ifelse`: procedure
  literals are tagged f32 values that survive `dup/exch/copy/index/roll`,
  `bind`, arrays, dictionaries, `put/get/load/def/store`, `save/restore` and
  stack output filtering; executing one dispatches to a compiled procedure
  helper (bounded recursion depth 64)
- `copy`/`index`/`roll` accept runtime count/index/shift.  Runtime
  `copy`/`index` switch the compiler to dynamic stack mode (subsequent
  numeric/stack ops still compile; control ops needing literal procedures
  reject); `roll` preserves stack depth.  Constant arguments follow the VM
  Type 4 path (truncate/clamp; out-of-range copy/index/roll is a no-op).
  `round` implements `floor(x + 0.5)` for `|x| < 2^23` (half ties toward
  positive infinity like Ghostscript) and returns `x` unchanged above so
  large f32 integers stay intact; VM, e-graph folding and JIT share it.
- `gsave`/`grestore` save/restore the full numeric context and host register
  banks + device flags in linear memory (`STATE_GSTATE_BYTES = 336`, including
  the dash and CMYK registers); `showpage` increments the per-sample page
  counter and stops that sample (matching the VM's Type 4 stop).
- Numeric graphics state: `setlinewidth`, `setmiterlimit`, `setlinecap`,
  `setlinejoin`, `setflat`, `setstrokeadjust`, `setoverprint`, `setgray`,
  `setrgbcolor`, `setcmykcolor`, the PDF-only fill/stroke colour variants
  (`setfillgray`/`setstrokegray`/`setfillrgbcolor`/`setstrokergbcolor`/
  `setfillcmykcolor`/`setstrokecmykcolor`), `setcharspacing`, `setwordspacing`,
  `sethorizontalscale`, `settextmatrix`, `setfontid`/`setfontsize` write the
  same context/host slots as the VM (including the fill/stroke colour-space
  registers); `currentlinewidth`/`currentmiterlimit`/`currentlinecap`/
  `currentlinejoin`/`currentflat`/`currentstrokeadjust`/`currentoverprint`/
  `currentrgbcolor`/`currentcmykcolor`/`currentpoint` read them back;
  `concat`/`currentmatrix` compose/read the context matrix and append the same
  `Concat` host command.
- `setdash`: operand `[array, phase]`; numeric array elements are filtered and
  clamped at 0 (tagged non-number entries are skipped), `DashPhase` plus
  `DashCount`/`Dash0..Dash7` are written, and the page-protocol `SetDash`
  command carries phase, `min(count,6)` and the first six values.
- Path construction/painting: `newpath`, `moveto`, `lineto`, `curveto`,
  `closepath`, `rect`, `fill`, `eofill`, `stroke`, `clip`, `eoclip` append
  numeric host commands to a bounded queue in linear memory and update
  `path_x`/`path_y`/`path_start_*`/`path_subpath_count`, matching the VM's
  `HostCommand` stream byte-for-byte (tested by
  `jit_path_and_state_stream_matches_the_vm`).
- Text: `show` is supported when font metrics are baked at compile time.  The
  baked table is normalized by font id and encodes each font's width runs in
  wasm helper code (no data section or extra scratch region).  Source codes
  split exactly like `FontMetrics` shapes `1..=4` (fixed one-byte, fixed
  two-byte big-endian, Shift-JIS mixed 1/2, GBK mixed 1/2), including trailing
  lead-byte edge cases.  Each code emits a `ShowText` host command with the VM's
  eight arguments (`font_id, a, b, c, d, e, f, code`) and advances the text
  matrix with the VM's char spacing, word spacing (`0x20` only for shape 1),
  horizontal scale and vertical-axis rules.  Missing font ids use the VM's
  missing-metrics behavior (one-byte codes, width 0).  Static and runtime
  `setfont` operands (numeric id or dictionary with `/FontId` and optional
  `/CodeBytes`/`/CodeLength`) switch the baked font id and source-code shape,
  matching VM commands and advances; runtime helpers validate tagged numeric/
  dictionary operands against the baked table and update the text-font
  register/presence and code-shape global.  Raw code shapes outside `1..=4`
  and tables requiring more than
  `MAX_BAKED_FONT_RUNS = 8192` non-default width runs reject at compile time
  or to the VM fallback.  Type 4 mode also emits `ShowText` commands, matching
  the VM.
- Fidelity state: `setfillalpha`/`setstrokealpha`/`settextrendermode`/
  `setblendmode` and `currentfillalpha`/`currentstrokealpha`/
  `currentblendmode`/`currenttextrendermode` write/read the shared context
  and host registers.  `setblendmode` preserves numeric values (clamped at 0)
  and maps literal/runtime names and strings through the PDF blend-mode table;
  the runtime helper is emitted before `CallProc` so procedure/op helper
  indexing stays stable.  `gsave`/`grestore` restore these registers like the
  VM.
- Groups, masks, patterns and shadings: the PDF lowering operators
  `fillstroke`/`eofillstroke`, `begingroup`/`endgroup`, `setsoftmask`/
  `clearsoftmask`, `setfillpattern`/`setstrokepattern`, `setfillshading`/
  `setstrokeshading` and `showshading` are append-only IR ops 136-146 and
  compile in the JIT with the VM's host-command arguments: ids truncate
  non-negative to u32, `begingroup` masks flags to 8 bits, pattern/shading
  commands carry the trailing `1.0`, `showshading` reads the current matrix
  registers with trailing `0.0`, and the operand count matches the VM stack
  in both Type 4 and PostScript modes.  The dedicated differential test is
  `group_pattern_and_shading_ops_match_vm_in_both_modes`, and the fuzz
  generator includes these operators.
- Images: `showimageid` executes through the VM dynamic-name path, pops the
  image id, and emits `ShowImage` arguments `[id, a, b, c, d, e, f, 0]` from
  the current context matrix registers with the same queue/error handling in
  Type 4 and PostScript modes.  The PS `image` dictionary operator still
  rejects at compile time so callers keep the VM fallback.
- JIT-target page content is serializable with `compile_page_content` /
  `restore_page_content` (`PageContent` + `JitPageState`, optional precompiled
  wasm bytes); the same `PageContent` type carries VM-target page snapshots
  and minimal VM page content (page PS + context only).
  `compile_page_content_with_mode` embeds PostScript-protocol bytes too (see
  the page-protocol note below for the serialized-mode gap).
  `compile_page_content_with_fonts` and
  `compile_page_content_with_mode_and_fonts` bake the supplied font table and
  store it on the returned content; lazy `restore_page_content` recompiles with
  `content.fonts()`.  `compile_page_content_from_content` builds JIT content
  from an existing content's program, mode, context and fonts.

### Baked fonts and `show` API

Standalone callers pass `&[(u32, FontMetrics)]` to the font-aware variants;
the original constructors delegate with an empty table:

```rust
let compiled = torcular_ps_jit::compile_with_mode_and_fonts(
    source, inputs, outputs, MemoryMode::Owned, VmMode::PostScript, &fonts,
)?;
let compiled = torcular_ps_jit::compile_ir_for_mode_with_fonts(
    &program, inputs, outputs, MemoryMode::Owned, VmMode::PostScript, &fonts,
)?;
```

Available wrappers: `compile_with_fonts`,
`compile_with_mode_and_fonts`, `compile_tokens_with_fonts`,
`compile_tokens_with_mode_and_fonts`, `compile_ir_with_fonts`,
`compile_ir_for_mode_with_fonts`,
`compile_ir_with_compile_options_and_fonts`,
`compile_page_content_with_fonts` and
`compile_page_content_with_mode_and_fonts`.
The four-byte free slot at `STATE_TEXT_PRESENCE_OFFSET` (inside the saved
gsave state entry, so `gsave`/`grestore` preserves it) records which text host
registers were explicitly written; `show` uses the VM defaults (size 1,
horizontal scale 100, matrix `a`/`d` 1) for registers that were not written.
Nonzero preloaded registers are treated as set; hosts preloading an explicit
zero for a defaulted text register can set its bit via `text_presence_addr`.
- Tagged data subset: literal names (`/name`), string literals (`(abc)`),
  arrays (`[...]`, `array`), dictionaries (`dict`, `<< ... >>`), and the VM
  core operators `begin end def load where known get put currentdict
  countdictstack cleardictstack save restore store undef length maxlength`.
  Values use NaN-boxed f32 words (see section 4); arrays/dictionaries/strings
  are mutable heap objects with sharing and cycles. `store` follows the
  PostScript operand order (`key value store`), as does `def` (`name value
  def`).
  `save`/`restore` snapshot the dictionary stack and log undo records for
  dictionary/array/string mutations.

### Host-command protocol selection

The default compilation APIs (`compile`, `compile_with`, `compile_ir`,
`compile_ir_with`, `compile_tokens*`, `compile_page_content`) stay on
`VmMode::Type4`: state commands are suppressed, matching the VM's Type 4
stream.  Page/PostScript callers opt in explicitly:

```rust
use torcular_content::ps_vm::VmMode;
use torcular_ps_jit::{compile_ir_for_mode, compile_with_mode, CompileOptions};

let compiled = compile_ir_for_mode(&program, inputs, outputs, MemoryMode::Owned, VmMode::PostScript)?;
// or:
let options = CompileOptions::postscript(MemoryMode::Owned);
let compiled = torcular_ps_jit::compile_ir_with_compile_options(&program, inputs, outputs, options)?;
```

`compile_with_mode`, `compile_tokens_with_mode` and
`compile_page_content_with_mode` are the corresponding parse/page helpers.
In `VmMode::PostScript` the JIT emits the same appended state commands as the
VM's page protocol, in the same order and with the same argument padding:

| operator | commands |
|---|---|
| `gsave` / `grestore` | `SaveState` / `RestoreState` |
| `setlinewidth`, `setmiterlimit`, `setlinecap`, `setlinejoin`, `setflat`, `setstrokeadjust`, `setoverprint` | one command with the stored value |
| `setgray`, `setrgbcolor`, `setcmykcolor` | fill + stroke: `SetFill/StrokeColorSpace [space]` then `SetFill/StrokeColor [space, components, 0...]` (always 5 args) |
| `setfill*` / `setstroke*` colour variants | the matching fill or stroke colour-space + colour pair |
| `setdash` | `SetDash [phase, min(count,6), d0..d5]` (8 args) |

Command queue slots keep `{opcode:u16, argc:u16, args:[f32;8]}` with unused
args zeroed.  `gsave`/`grestore` also restore the full 56-host-register bank
(so dash and CMYK state survive state commands).  Existing path/`showpage`/
`concat` commands are unchanged in both modes.  Differential tests
`postscript_state_command_stream_matches_vm` and
`type4_mode_suppresses_state_commands_but_matches_vm` compare every command
opcode/argument and all context/host registers against the VM.

`VmMode::PostScript` in the VM is `mode != VmMode::Type4`; the JIT mirrors
that with `CompileOptions { mode, .. }`.  `compile_page_content_with_mode`
uses `PageContent::from_jit_with_mode`, so the `PSPC` header carries the emit
mode: compiled wasm bytes embedded in the content and lazy recompilation from
the embedded IR (via `restore_page_content`) both preserve the PostScript
protocol.  `PageContent::from_jit` remains the Type 4 convenience constructor.

### Runtime procedures and dynamic dispatch

Procedure literals push a `TAG_PROC` word (type 7, payload = procedure id).
The module compiles each referenced procedure into an internal wasm helper
`fn(scratch, sp, _, _) -> sp` operating on the shared operand stack, and a
`CallProc(scratch, sp, proc_id) -> sp` helper dispatches to those functions.
Runtime `exec` pops the value: `TAG_PROC` values call `CallProc`, `TAG_NAME`
values resolve as executable names, and other values keep the Type 4 no-op
behavior while PostScript mode returns `EVAL_ERROR_TYPE` (3).  Executable
names (a bare `foo` token, or a runtime name value passed to `exec`) search the
dictionary stack first (pushing non-procedure bindings or executing procedure
bindings), then fall back to a compiled operator helper when the name matches
an operator in the program name table.  Unbound names are ignored in Type 4
and return `EVAL_ERROR_UNDEFINED` (4) in PostScript mode.  `load` resolves the
dictionary stack only (no operator fallback), matching the VM.  Runtime
`if`/`ifelse` pop their procedure operands and condition and dispatch the
selected procedure.  All of this is deterministic and bounded: recursion depth is
capped at `MAX_PROC_CALL_DEPTH = 64`; exceeding the cap sets the runtime
error global and `eval` returns `EVAL_ERROR_RECURSION_DEPTH` (2) instead of
silently skipping the call.  The procedure step budget remains the wasm call
graph plus the existing operand-stack/scratch limits.

Dynamically dispatched procedure bodies are compiled with a dynamic operand
stack, so they support arithmetic, stack ops, data/heap ops, `exec`,
`if`/`ifelse`, `bind`, `save`/`restore`, control frames, and the full
host-command graphics subset: `gsave`/`grestore`, line state (`setlinewidth`/
`setmiterlimit`/`setlinecap`/`setlinejoin`/`setflat`/`setstrokeadjust`/
`setoverprint`), `setdash`, gray/RGB/CMYK fill and stroke colour (including
the fill/stroke variants), `newpath`/`moveto`/`lineto`/`curveto`/`closepath`/
`rect`/`fill`/`eofill`/`stroke`/`clip`/`eoclip`, `concat` and `showpage`.
Runtime `repeat`, `loop`, `for`, `forall` and `stopped` are supported through
`CallProc`:

- `loop` is driven by an internal `LoopProc` helper with a runtime loop-depth
  and exit-target pair.  `exit` in a dynamically dispatched procedure sets the
  exit target to the innermost dynamic loop depth; `LoopProc` and the inline
  `for`/`forall` drivers consume a matching target, unwind their loop-depth
  counter and leave the loop, matching the VM's `ExecFrame::Loop` / `For` /
  `Forall` truncation.  Nested dynamic loops target the innermost one.  Exit
  outside any dynamic loop is a Type 4 no-op and a PostScript
  `EVAL_ERROR_TYPE`.
- `for` runs with the same numeric current/step/limit conditions as the static
  path, pushing the current value before each body call.
- `forall` snapshots the collection at loop start, matching the VM, so
  mutation during iteration does not change the items or iteration order.
  Arrays/strings iterate in index order (array elements keep their tagged
  word/string bytes become numbers); dictionaries are snapshotted in
  lexicographic key order via the JIT name rank table, matching the VM's
  `BTreeMap` order.  Nested arrays, dictionaries and strings are recursively
  deep-copied by the `DeepSnapshot` helper, matching `Value::snapshot`.
  Shared nested containers are copied once per occurrence, as in the VM
  snapshot (alias identity is not preserved), and a depth bound turns cyclic
  container graphs into `EVAL_ERROR_RECURSION_DEPTH` instead of unbounded
  wasm recursion.
- `stopped` calls the body and pushes false normally; helper runtime errors
  (recursion/command-queue/type errors) are caught, the error flag is cleared,
  and true is pushed.  `showpage` stop signals and `exit` signals propagate
  instead of being caught.

`showpage` sets a stop flag that unwinds helper calls (and ultimately stops the
eval sample), and the command stream is identical to VM PostScript/Type 4 mode.
Graphics commands emitted by runtime helpers are queued at runtime; if the
fixed queue is exhausted, `eval` returns `EVAL_ERROR_COMMAND_QUEUE` (1) rather
than silently dropping commands.  If a program contains a runtime dispatch
site and any referenced procedure lacks a helper, compilation returns
`Error::Unsupported` (the caller keeps the interpreter) rather than silently
skipping a call.  Static inlining of literal procedures keeps the existing
path/state-command behavior unchanged.  Operator fallback only covers operator
names that have a compilable helper in the program's name table; an
unavailable operator alias is treated as an unbound name (`EVAL_ERROR_UNDEFINED`
in PostScript, ignored in Type 4) rather than executing arbitrary operators.

Output selection walks the operand stack and copies the last `outputs`
numeric words, skipping tagged values like the VM's numeric filter (the mark
bit pattern `0x7fc00001` is non-numeric; ordinary canonical NaNs remain
numeric).

Rejected (caller keeps the interpreter):

- unknown operators, the `image` dictionary operator, `show` without a baked
  font table, fonts whose raw code shape is
  outside `1..=4` or whose width tables exceed the baked-run budget; dynamic
  procedure bodies using unsupported operators (rejected at compile time when
  reachable from a runtime dispatch site); runtime operator aliases without a
  compiled helper (undefined-name behavior instead of executing the operator).
- stack-heavy `repeat` bodies, and programs that exceed the fixed 512 KiB
  tagged heap / 64 dictionary stack / 32 save-frame limits (numeric Type 4
  programs never touch that heap).
- host-command queue overflow: the fixed state region holds
  `JIT_HOST_COMMAND_CAPACITY = 48` 40-byte commands after the `gsave` save area.
  Compilation counts worst-case command sites in statically inlined code
  (including unrolled repeats, bounded constant stack-neutral repeats, and
  conservatively both `if` arms) and returns `Error::Unsupported` when that
  budget exceeds capacity.  Runtime substitutes (dynamic procedures/runtime
  repeat) set `EVAL_ERROR_COMMAND_QUEUE` (1) if the queue fills, including the
  `SetDash` path; they no longer trap or silently drop commands.
- These are not silently treated as no-ops.

Transcendental functions are the only function imports.  The module imports
`env.sin cos ln log exp atan2 pow` (`f32`); in the browser these are bound to
the main wasm's raw `__torcular_ps_*` exports, so the hot path is
wasm→wasm (no `Math.*` JS callback).  A standalone native/Node host can bind
Rust `f32` methods or `Math.*` instead.  `sqrt`, `abs`, `floor`, `ceil`,
`trunc` and `copysign` are wasm instructions.  `round` is emitted as
`trunc(x + copysign(0.5, x))` to match Rust's half-away-from-zero.

## 4. ABI and host usage (unkernel / rtcl table protocol)

The module exports `eval(scratch, in_ptr, out_ptr, count) -> i32`.
`0` means success; positive values are deterministic runtime failures
(`1 = EVAL_ERROR_COMMAND_QUEUE`, `2 = EVAL_ERROR_RECURSION_DEPTH`,
`3 = EVAL_ERROR_TYPE`, `4 = EVAL_ERROR_UNDEFINED`, public constants).  A
stale/patched stub still returns a negative sentinel.
`scratch` addresses the caller-supplied scratch region.  Numeric and
host-state programs need `STACK_BYTES` (32 KiB); programs that touch the
tagged heap or baked font lookup tables need `SCRATCH_BYTES` (2.75 MiB:
32 KiB stack/state, the scratch-relative heap at `HEAP_OFFSET = 256 KiB`
with `HEAP_SIZE_BYTES = 512 KiB`, and up to `MAX_BAKED_FONT_TABLE_BYTES`
(2 MiB) of passive data-segment font tables at `FONT_DATA_OFFSET = 768 KiB`).
Programs that touch numeric host state use the low `STACK_LIMIT_BYTES`
(12 KiB) as operand stack; the remaining 20 KiB hold the numeric host state:
current `ContextRegisters` (25 f32), `HostRegisters` (56 f32), device flags,
the text-register presence mask (`u32` at `STATE_TEXT_PRESENCE_OFFSET` in the
alignment padding of the saved gsave entry), `gsave` depth (48 entries of 336
bytes each), the per-sample `showpage` counter, and up to
`JIT_HOST_COMMAND_CAPACITY = 48` host commands
(`{opcode:u16, argc:u16, args:[f32;8]}`, 40 bytes each).  Public address
helpers (`context_register_addr`, `host_register_addr`, `text_presence_addr`,
`gstate_depth_addr`, `page_count_addr`, `host_command_count_addr`,
`host_command_addr`) let a native or browser host preload registers and drain
the command queue without extra ABI functions.  Pure numeric Type 4 programs do not touch that state, so
the compiler allows their operand stack to use the whole 32 KiB and skips
per-sample page/command resets.  The browser host reuses one thread-local
scratch `Vec<f32>` across batches instead of allocating it per eval call and
sizes it to `SCRATCH_BYTES`, so the heap never overlaps the main wasm module's
allocations.  `in_ptr`/`out_ptr` address row-major `f32` arrays.  Inputs are
sample by sample; output selection copies the interpreter rule: take the last
`outputs` numeric values (tagged words are skipped, not emitted as NaNs), or
the first values padded with zeros when the stack has fewer.  One call loops
over `count` samples inside wasm.  A stale/patched stub returns a negative
sentinel; the caller falls back.

### Tagged heap layout (data subset)

`MEMORY_PAGES` in the `Owned` mode is sized for the baked font tables plus
the base 12 pages (at least 768 KiB, up to `SCRATCH_BYTES` = 2.75 MiB);
offsets inside the scratch region are relative to the `scratch` pointer passed
to `eval` (in the owned tests `scratch = 0`, which keeps the legacy absolute
layout):

| scratch offset | use |
|---|---|
| `0 .. 32 KiB` | operand stack + optional numeric host state |
| `32 KiB .. 256 KiB` | `INPUT_OFFSET`/`OUTPUT_OFFSET` are legacy owned-mode input/output slots; callers pass explicit `in_ptr`/`out_ptr` |
| `256 KiB .. 768 KiB` | tagged heap at `scratch + HEAP_OFFSET` (`HEAP_SIZE_BYTES = 512 KiB`) |
| `768 KiB .. 2.75 MiB` | passive data-segment font lookup tables (`FONT_DATA_OFFSET`, `MAX_BAKED_FONT_TABLE_BYTES = 2 MiB`), initialized with `MemoryInit` at `eval` entry |

A tagged value is still one f32 word, so the ABI and numeric output selection
are unchanged.  Finite numbers keep their normal f32 bits; tagged words use
quiet-NaN patterns (`(word & 0x7fc0_0000) == 0x7fc0_0000`):

- bits 31..21: tag mask/base (`0x7fc0_0000`)
- bits 21..19: 3-bit type (`0` mark, `1` name, `2` string, `3` array,
  `4` dict, `5` save id, `6` null, `7` procedure id)
- bits 18..0: 19-bit payload (name/string/procedure id, heap offset, or save id)

Procedure words (`0x7ff80000 | id`) are ordinary tagged values on the operand
stack and in arrays/dictionaries; they are not heap objects.

Heap object offsets are relative to `scratch + HEAP_OFFSET`; offset 0 is the
null handle.  Objects are `[kind][len/count]...`:

- array: `[1][len][elem0]...` (tagged f32 element words)
- string: `[2][len][byte0]...` (one byte per u32 word, mutable)
- dict: `[3][count][head_rel]`, entries `[next_rel][name_id][value]`

The fixed runtime header at heap offset 0 (first 1024 bytes) holds the bump
pointer, a dictionary stack (64 handles), a save stack (32 frames of `{id,
dict snapshot, depth, undo tail}`), the undo-list head, and the next save id
(save ids start at 1, matching the VM).  Name metadata occupies heap bytes
`1024..32768`: a length table and a lexicographic rank table (up to 3968 name
ids; `length` on a name value and `forall` over dictionaries use them).
Heap objects start at offset 32 KiB.  The header is reset at the start of
every sample (fresh heap and one empty user dictionary, bump pointer at
32 KiB), matching the interpreter's
per-sample Type 4 evaluation.  Mutations to dictionaries, arrays and strings
push a 24-byte undo record before writing; `restore` unwinds to the saved undo
tail, restores the dictionary-stack snapshot and discards the target save and
later frames.  There is no garbage collector and no allocation-failure return:
exceeding the 512 KiB heap traps the wasm sample (the host treats a failed
eval call as interpreter fallback).  The wasm helper functions implementing
these operations are internal and are not exported; `eval` remains the only
function export.

The heap base is computed at `eval` entry into a wasm global as
`scratch + HEAP_OFFSET`; helpers and literal stores never use an absolute
linear-memory offset.  A host that emits a heap program must supply a scratch
buffer of at least `SCRATCH_BYTES` (768 KiB); numeric-only programs need only
`STACK_BYTES`.  The module does not call `memory.grow`: `Owned` modules define
12 fixed pages, and imported-memory hosts must ensure their memory covers the
scratch buffer they pass.  Pure numeric programs keep working with a small
scratch and a small (e.g. 4-page) host memory.

Two memory modes are emitted:

| mode | memory | use |
|---|---|---|
| `Owned` | module defines/exports 12 fixed pages (768 KiB) | standalone tests/benchmarks; `scratch = 0`, legacy input at 32768, output at 65536, heap at 262144 |
| `Imported` | module imports `env.memory` (min 1 page, no max) | production / browser; the host supplies shared memory plus a `SCRATCH_BYTES` scratch pointer for heap programs |

The production path follows `~/src.wasm/unkernel` (`js/core/jit.ts`,
`src/emu/jitcore.zig`) and `rtcl-jit`'s `wasm_host.rs`:

1. Link the main wasm with `-C link-arg=--export-table` and run wasm-bindgen
   with `--keep-lld-exports` (`tools/check-wasm.sh` and the benchmark scripts).
   The main module then exports `__indirect_function_table`; no bindgen fork
   or post-processing is needed.
2. `torcular-content/src/ps_jit.rs` owns a pre-allocated pool of
   `SLOT_COUNT = 128` distinct `extern "C" fn(u32, u32, u32, u32) -> i32`
   stubs (const-generic `stub_at<ID>`, `#[inline(never)]`, `black_box`).
   On wasm32 a function pointer's numeric value is its table index;
   `slot_table_index(slot)` is what the JS host patches and `call_slot(...)`
   compiles to `call_indirect`.
3. `torcular-web` attaches `wasm_bindgen::exports()` (raw `memory` +
   `__indirect_function_table`) to the worker's `globalThis.__torcularPsJit`
   host.  The control-plane JS calls are `attach(exports)`,
   `compile(ptr, len, table_slot, flags)` and `free(table_slot)`; there is
   **no eval host import**.
4. `compile` synchronously creates `WebAssembly.Module`/`Instance` against
   the shared memory and `table.set(table_slot, instance.exports.eval)`.
   `free` restores the saved stub.  Compile failure returns `-1`; the Rust
   cache records the rejection and content falls back to the interpreter.
5. The hot path is the main wasm's `call_slot` (`call_indirect`) directly on
   the shared memory pointers.  No `JsValue` is constructed, and the JIT
   module's math imports are the main wasm's `__torcular_ps_sin/cos/ln/log/
   exp/atan2/pow` exports (confirmed as `mathSource: 'wasm'` in the Node
   test); `Math.*` is only a standalone fallback.  The JIT module has no
   imports other than `env.memory` + those wasm math functions.

`torcular-web/src/ps_jit.rs` keeps a per-process cache of at most 64
`(source, inputs, outputs) -> slot` entries; rejected programs are cached as
`None`, and evicted slots call `free` (restoring the stub).  A slot index is
assigned once and never reused within that cache, bounded by `SLOT_COUNT`.
WebAssembly engines retain freed compiled code outside the JS heap; a
production host should add the retained-module limit/GC nudge used by
unkernel/rtcl if documents with many distinct Type 4 programs are opened.

The renderer hook in `torcular-content`:

- `ShadingFunction::Type4` retains the original `source`, `inputs`, `outputs`
  and interpreter `program`.
- `set_type4_batch_executor(Option<Type4BatchExecutor>)` is process-wide;
  the callback receives the whole grid as row-major `f32` samples and must
  return exactly `count * outputs` values or `None`.
- `parse_sampled_shading` precomputes the 513x513 grid and calls the hook once
  for a direct two-input Type 4 function.  Invalid/unavailable results fall
  back to the existing per-sample interpreter loop with no colour change.
## 5. Measurements

All numbers are from the checked-in emitter on the two `weird-silicon`
fixtures (`refs/misc/weird-silicon`, pinned in `refs.lock`), evaluated over a
513x513 lattice (263,169 samples) in Node 22 WebAssembly, with `Math.*`
imports for the standalone bench.  They measure only `eval` batching
(excluding PDF parsing), on a machine with fluctuating load; ranges are
three runs, not a gate yet.

| function | wasm bytes | 263k samples | interpreter observation |
|---|---:|---:|---:|
| `kilo_3d_sdf` object 6 | 2,046 | 14–19 ms | — |
| `kilo_3d_sdf` object 7 | 176,392 | 1.46–1.81 s | — |
| `kilo_siren_image` object 6 | 679,237 | 185–377 ms (owned/imported host) | >60 s for a 120 px (14.4k sample) thumbnail |
| `kilo_siren_image` object 8 | 540,298 | 139–187 ms | >60 s for a 120 px (14.4k sample) thumbnail |

The existing interpreter did not finish those thumbnails within 60 s, so the
SIREN rows are a lower-bound comparison of roughly three orders of magnitude
on the pathological programs.  SDF object 7 is dominated by its nested `sin`
networks and still completes a full 263k-sample grid in under two seconds.

Spot-checked samples match Ghostscript's evaluation to ~3e-8 (f32 rounding),
including the nested `ifelse`/`roll` SIREN branches.

Same-build interpreter-vs-JIT comparison (one sampled Type 4 function per
100x100 page, 129x129 grid, including display-list parse and tile raster;
Node main wasm with host installed vs host absent; identical pixel sums):

| function | interpreter | JIT | speedup |
|---|---:|---:|---:|
| `kilo_3d_sdf` object 7 (21 KiB) | 13.62 s | 0.330 s | **41x** |
| `kilo_siren_image` object 6 (79 KiB) | 49.71 s | 0.214 s | **232x** |

The JIT figures include the first compile/table patch (about 11 ms).

End-to-end Node test of the browser wasm build (`--keep-lld-exports`, table
patch, main-wasm math exports):

| PDF | render page 512x512 @72 dpi | JIT state |
|---|---:|---|
| `kilo_3d_sdf.pdf` | 4.38 s (was >60 s for a 120 px thumbnail with interpreter) | `compiles=2, tablePatches=2, mathSource=wasm, evalCalls=0` |
| `kilo_siren_image.pdf` | 702 ms (was >60 s for a 120 px thumbnail) | `compiles=6, tablePatches=6, mathSource=wasm, evalCalls=0` |
| tiny sampled Type 4 PDF | 65 ms vs 90 ms interpreter | byte-identical output; `mathSource=wasm` |

`evalCalls=0` proves the host's JS eval path was not used; `mathSource=wasm`
proves the JIT's math calls went to the main wasm exports.

Reproduce:

```bash
# Extract a Type 4 stream (mutool -b gives the decoded, unwrapped bytes).
mutool show -b refs/misc/weird-silicon/07-kilo-pdf/dist/kilo_siren_image.pdf 6 > /tmp/siren.ps
cargo run -p torcular-ps-jit --example emit -- 2 3 /tmp/siren.ps /tmp/siren.wasm
node crates/torcular-ps-jit/examples/bench.mjs /tmp/siren.wasm 513 -1.0039 1.0039
```

Instrumented compilation (`compile_ir_instrumented`) adds a runtime sampling
ring: set `sample_period_addr(scratch)` (period 0 = off), run, then read
`sample_count_addr`, `sample_ring_count_addr` and `sample_ring_addr`; ring
entries index `Compiled.pc_map`, which carries proc/pc/source spans.  Normal
compilation emits no sampling instructions.

Unit tests use `wasmi` only as a validity/execution oracle:

```bash
cargo test -p torcular-ps-jit
cargo clippy -p torcular-ps-jit --all-targets
cargo check -p torcular-ps-jit --target wasm32-unknown-unknown

# Imported-memory + host-slot smoke test (standalone ABI, shared env.memory).
cargo run -p torcular-ps-jit --example emit -- 1 1 /tmp/square.ps /tmp/square.wasm imported
node crates/torcular-ps-jit/examples/host-demo.mjs /tmp/square.wasm
```

## 6. Renderer integration (done in this branch)

Implemented in `torcular-content` + `torcular-web`:

1. `parse_function` retains `source`, `inputs` (from `/Domain`) and `outputs`
   (from `/Range`) on `ShadingFunction::Type4`.
2. `parse_sampled_shading` builds the complete `width*height*2` grid and calls
   `eval_inputs_batch` once; on `None` it falls back to the original
   per-sample interpreter loop.
3. `torcular-web/src/ps_jit.rs` registers the executor on the first document
   open.  It compiles once per `(source, inputs, outputs)`, patches a stub
   table slot through the JS control plane, and calls `call_slot` on the hot
   path.  Worker/main/pdfjs-compat entry points call `installPsJitHost()`
   before wasm initialization.
4. Failures (no host/table, compile rejection, instantiation failure, stub
   sentinel) return `None`; content falls back with identical pixels.
5. Security: numeric-only subset, compile-time stack-depth cap (32 KiB),
   `repeat` cap, rejected unknown/dynamic operators, fixed 32 KiB scratch,
   and host module validation by `WebAssembly.Module`.

Still open:

- Inline the seven math functions into the JIT module if we want a true
  no-import module; today the imports are bound to main-wasm exports
  (wasm→wasm, no JS).
- Mesh shading vertex evaluation is not batched yet.
- Slot cache eviction/GC nudge for many documents with distinct Type 4
  programs; currently bounded at 64 entries per process.
- `restore_page_content` returns a `Compiled` module only; a host restoring
  JIT page state still copies `PageContent::context()` and its host register
  values into scratch through the address helpers (and can set the text
  presence mask via `text_presence_addr`).  A direct content-to-scratch state
  initializer is still an API gap on the `PageContent` side.
- `show` bakes the `FontMetrics` table it receives, including large width
  tables copied through passive data segments (`SCRATCH_BYTES` is now 2.75 MiB,
  with `FONT_DATA_GLOBAL=7`, `IMAGE_COUNTER_GLOBAL=8`,
  `FONT_CODE_GLOBAL_BASE=9`, `DataCountSection`/`MemoryInit` and bulk-memory
  enabled).  Runtime `define_font` changes remain VM-only.  Image dictionaries
  are now baked for static specs and for runtime alternatives selected by
  array/dict indexing or conditionals; differing specs at one sequential id
  get sorted distinct host image ids or runtime `Dynamic` dispatch keyed by a
  canonical dict hash with context-matrix fallback, preserving image matrices
  and state registers.  Bounded state-mutating `repeat`/`loop`/`for` bodies
  bake per-execution image spec/matrix sequences and support runtime `exit`
  targets (  queue overflow returns `EVAL_ERROR_COMMAND_QUEUE`), and linear
  `save`/`restore` image mutations merge.  Optional host imports extend the
  ABI without changing the 7-math-import shape when unused:
  `env.__torcular_ps_image_decode(scratch, dict_word, out_ptr) -> i32`
  (VM-compatible host decoder for runtime/unbaked image dictionaries; writes
  `[image_id, matrix[6]]`, returns 1/0/negative) and
  `env.__torcular_ps_file_op(scratch, op, a, b, out_ptr, out_cap) -> i32`
  (sandboxed PostScript file operators over the VM `FileTable`, including
  save/restore file state and bounded `HOST_FILE_ERROR_*` statuses).  Import
  and helper ordinal shifting is tested; `CompileOptions` gates them with
  `with_host_image_decode` / `with_host_file_table`; hosts that do not supply
  the imports keep the legacy module shape.  Runtime image lowering also
  covers mixed dict/scalar alternatives (Type 4 non-dict no-op and
  PostScript type errors; typed runtime numeric/bool stay non-dict), bounded
  dynamic `for` / state-changing `repeat`/`loop`/`forall` bodies with
  post-loop fixed-mode dispatch, finite `Choice` image fields expanded to
  concrete dictionaries (256-variant cap), and procedure-local host-decoded
  image sites with helper-index shifting.  Bounded stack-shape analysis
  (32 shapes, 2048 depth) preserves per-shape stacks across branches of
  differing depths, merges shared dictionary/arena state, handles
  empty-vs-nonempty image operands and `clear`/`pop`/`repeat`; runtime image
  fields also expand finite booleans, tracked integers, bounded bitwise
  `and` masks (<=64 submasks), bounded integer modulo divisors (<=128 in
  PostScript, <=255 in Type 4, any sign, preserving Type 4 `-0.0` parity and
  fixing JIT `mod` sign-of-zero), and nested `Choice` containers/string-index
  bytes in Type 4; matrix comparisons keep bit-distinct `-0.0` variants.
  Runtime `mod` (including non-power-of-two divisors) and runtime arithmetic
  compile to the generic F32 path in both modes.  Still rejected to VM: image
  fields derived from truly unbounded runtime operands or opaque `Unknown`
  dictionaries (host-decoder fallback only), shape analysis beyond 32
  shapes/2048 depth, and runtime `define_font` changes.  The workspace patch
  points `jpeg-decoder` at `vendor/jpeg-decoder` for scaled/staged DCT
  decoding; this does not alter the JIT ABI.
- Full Ghostscript/PostScript remains out of scope.
