# PostScript VM/JIT roadmap

Status: working plan for the remaining PostScript VM/JIT work.  The shared IR
(`ps_ir`), VM (`ps_vm`), wasm JIT (`ps_jit`), page content/snapshot codecs and
the JS bridge are already in place; this file tracks the remaining gaps and
the order they are closed.

## Principles

1. **One IR, two equivalent targets.** VM and wasm JIT consume the same
   `PsProgram`; every feature added to one target gets a differential test
   against the other.  The VM remains the semantic reference.
2. **Numeric VM interface, no host code coupling.** Host/device interaction
   goes through numeric register banks and control registers
   (`ContextRegister`, `ControlRegister`, `DebugRegister`, and the new
   `HostRegister`/host-command protocol below), not Rust traits or host
   structs embedded in the VM.  Hosts read/write numbers; snapshots serialize
   the same numeric banks.
3. **Minimal page context.** A page jump should need only the page PS program
   and the smallest context that page depends on (`PageContent` minimal form:
   page PS + context registers).  Full VM resume snapshots are used only when
   a page genuinely depends on prior stacks/dicts/saves.
4. **No compatibility baggage for new page formats.** `PSPC` v6 already
   rejects v1-v4; bump versions freely when the numeric register/command layout
   changes.  Keep old decoders only where explicitly required.
5. **Reuse host infrastructure.** JS page content/snapshot persistence uses
   the existing unified `CacheProvider` (`viewer.cache` /
   `viewer.pageContentCache`, prefixes `ps-content|` / `ps-snapshot|`), not a
   separate wasm cache.
6. **Shift left.** Every fix adds a regression test and, where possible, a
   differential/fuzz gate or contract check.

## Phase 0 — Numeric VM/host interface contract

Goal: make all host/device interaction numeric and serializable before adding
graphics/PDF operators.

- [x] Define `HostRegister` numeric bank (56 u16 IDs, f32 values, presence
      mask) for graphics/text/path/device state not covered by
      `ContextRegister` (line cap/join/dash array, text state, path state,
      clip, blend/soft mask, overprint, flatness, page rotation/DPI, etc.).
- [x] Define numeric host-command protocol for rendering operators: fixed
      numeric opcode + eight numeric argument slots drained by the host; no
      Rust trait callbacks in the hot path.  34 opcodes: path/text/image/page
      commands `moveto` .. `eoclip` (0-19) plus `save_state`/`restore_state`
      and fill/stroke colour, line, dash, flat, stroke-adjust and overprint
      state commands (20-33); bounded queue (`HOST_COMMAND_LIMIT = 65_536`),
      drained via `take_host_commands`/`drain_host_commands`.
- [x] Add control registers for host interaction (`host_command_count`
      read-only, `device_flags` read/write) alongside `StepLimit`,
      `DebugEnabled`, `SamplePeriod`.
- [x] Serialize the numeric banks in `PSVC` v6 / `PSPS` v3 / `PSPC` v6 with
      explicit version bumps; `ContextRegisters`/`HostRegisters` keep the
      presence-mask encoding.  Old versions are rejected.
- [x] Expose the numeric banks through `TorcularPsVm` (`readHost`/`writeHost`/
      `clearHost`/`hostCommandCount`/`takeHostCommands`, `readControl`/
      `writeControl`) and document the contract in
      `ps-vm-debug-registers.md`.
- [x] Acceptance: unit tests round-trip every register slot and every host
      command opcode through checkpoints/page snapshots; no host struct/trait
      is required for a page renderer to consume VM output.

## Phase 1 — VM/JIT core equivalence

Goal: JIT accepts every core PostScript program the VM accepts (numeric,
stack, control, dictionary/array/string/save state) and produces identical
results.

- [x] Runtime `copy`/`index` with dynamic stack mode (stack shape becomes
      dynamic; subsequent numeric/stack ops still compile; control ops that
      need literal procedures reject until runtime procedures exist).
- [x] Dynamic branch shapes for `if`/`ifelse` and runtime `repeat` bodies
      that change stack shape (constant-count unrolling up to 64; runtime
      counts loop with a dynamic stack).
- [x] `loop`/`exit`/`stopped`/`forall`/`for` with literal procedures.
      Runtime procedure values remain out of scope until a JIT value heap
      exists.
- [x] `mark`/`counttomark`/`cleartomark` (sentinel representation) and `bind`
      edge cases (number/mark/empty discard, literal procedure left for
      `exec`).
- [x] Names/strings/dictionaries/arrays/`save`/`restore`/`store`/`undef`/
      `length`/`maxlength`/`get`/`put`/`known`/`where`/`currentdict`/
      `countdictstack`/`cleardictstack` in JIT via a NaN-boxed tagged heap in
      scratch-relative wasm linear memory (mutable shared/cyclic objects,
      undo-backed `save`/`restore`, per-sample reset; `SCRATCH_BYTES = 768 KiB`
      imported-memory layout).  Runtime procedure values, executable dynamic
      names and `exec` remain rejected to the VM fallback.
- [x] `gsave`/`grestore`/`showpage` and numeric context/host registers in the
      JIT.  State lives in the scratch region (`ContextRegisters`,
      `HostRegisters`, device flags, gsave depth, page counter); the host
      preloads/drains it through the public address helpers.
- [x] Expand the deterministic VM-vs-JIT fuzz generator to cover numeric,
      stack, control, numeric graphics-state and path-construction ops, plus
      dedicated differential tests for the produced host-command stream.
- [ ] Acceptance: fuzz gate covers all VM core opcodes; no JIT rejection for
      programs in the shared core subset; Ghostscript differential suite
      extended for new operators.  Tagged data structures now have VM-vs-JIT
      differential/fuzz coverage; the open JIT gap is runtime procedure values
      and executable dynamic names (`exec`).

## Phase 2 — PostScript graphics/device operators

Goal: VM and JIT can execute page-rendering PostScript through the numeric
host protocol.

- [x] Path construction/painting: `newpath`, `moveto`, `lineto`, `curveto`,
      `closepath`, `rect`, `fill`, `eofill`, `stroke`, `clip` emit numeric
      host commands; path registers (`path_x`/`path_y`/`path_start_*`/
      `path_subpath_count`) track the current point; `concat` composes the
      current matrix and emits a numeric `Concat` command.  `gsave`/`grestore`
      restore the graphics-state banks.
- [x] Numeric colour/line state operators writing `ContextRegister`/
      `HostRegister` slots: `setrgbcolor`, `setgray`, `setlinewidth`,
      `setlinecap`, `setlinejoin`, `setmiterlimit`, `setflat`,
      `setstrokeadjust`, `setoverprint`.
- [x] `setcmykcolor`, `setcharspacing`, `setwordspacing`,
      `sethorizontalscale`, `settextmatrix` and the matching `current*`
      queries (VM + JIT).
- [x] `setdash` in the VM (array + phase -> dash count/slots/phase).
- [x] VM text slice: host font metrics (`Vm::define_font`/JS `defineFont`),
      `setfontid`/`setfontsize`/`setfont`, `show` with per-byte `ShowText`
      host commands, text-matrix advances, and font serialization in
      `PSVC`/`PSPS`/`PSPC`.
- [ ] Remaining text/font work: CID/two-byte encodings, embedded font
      programs/shaping, text rendering modes.  PDF text lowering resolves
      page/form font resources; the JIT still rejects `show`/fonts and runtime
      procedure values.
- [x] Numeric image slice: host image registry (`Vm::define_image`/JS
      `defineImage`), `showimageid` -> `ShowImage` host command with the CTM,
      PDF `Do` image XObject lowering through an image resolver, page content
      image serialization, and image codec metadata for DCT/JPX/CCITT/JBIG2
      payloads (`defineImageFiltered`/`imageFilter`).
- [x] PS `image` dictionary (`/Width` `/Height` `/BitsPerComponent`
      `/DataSource` `/ImageMatrix` `/Filter` `/ColorSpace`) lowers to the
      numeric image registry with codec metadata for Raw/Flate/DCT/JPX/CCITT/
      JBIG2 payloads; image masks, colour-space filter pipelines and file IO
      remain.
- [x] `showpage` emits the numeric `ShowPage` host command and stops the
      VM/JIT sample; the page counter and context/host banks travel with
      checkpoints/page snapshots.
- [x] Host rendering protocol: VM emits `save_state`/`restore_state` and
      colour/line/dash state commands before path/paint commands;
      `TorcularPsVm.runRenderCommands` returns commands paired with the
      per-instruction register snapshot; `ps-renderer.js` implements a
      Canvas2D consumer (user-space paths painted with the paint-time CTM,
      CMYK/RGB/gray, stroke/dash, clip/even-odd clip, text, raw/DCT/JPX
      images, crop box/rotation).  Embedded glyph faces and CCITT/JBIG2 image
      decoding remain host gaps.
- [x] JIT parity for the implemented numeric state/path operators: the JIT
      writes the same context/host banks and appends the same host commands to
      a bounded linear-memory queue; `jit_path_and_state_stream_matches_the_vm`
      compares commands and registers against the VM.
- [ ] Acceptance: a PS page program renders through both VM and JIT with
      identical numeric command streams/context registers; snapshots restore
      mid-page state.  The VM→Canvas2D render path is wired; JIT page command
      stream parity for the new state commands remains open.

## Phase 3 — PDF content operator migration to VM

Goal: PDF page content runs on the VM (and JIT where applicable) instead of
the legacy `interp` path.

- [x] Narrow PDF path/state lowering (`ps_vm/pdf.rs`,
      `compile_pdf_content`, `PageContent::from_pdf_content`): `q`/`Q`, `cm`,
      line state, `d`, device colours (`g`/`G`/`rg`/`RG`/`k`/`K`),
      path construction/painting (including `v`/`y`), clipping and simple
      one-byte text (`Tf`/`Td`/`Tj`/`TJ`/`'`/`"` with a font resolver) and
      image XObjects (`Do` with an image resolver) map to VM operators/host
      commands; unsupported resource/CID operators
      reject so the caller keeps the legacy interpreter.
- [x] PDF resource lowering slice (`ps_vm/pdf_resources.rs`,
      `pdf_page_content`): `cs`/`CS`/`sc`/`scn`/`SC`/`SCN` for device/
      Cal/ICCBased/Indexed/Separation/DeviceN (nearest-device or gray-tint
      fallback), `gs` ExtGState line width/cap/join/miter/dash/overprint, and
      Form XObjects inlined with implicit save/restore, form `Matrix`,
      `BBox` clip, form-scoped resources and nested forms (depth capped).
      Alpha/blend/soft-mask fields are parsed but not emitted; patterns,
      shadings, inline images, Lab and CID/Type3 remain rejected to legacy
      fallback.
- [ ] Full PDF content lowering to VM tokens/dictionaries (Ghostscript-style
      PDF interpreter model), including colour spaces, ExtGState, fonts,
      images and resource dictionaries on `dicts`.
- [ ] Resource scopes, graphics-state stack, Forms, Type3 CharProcs,
      annotation appearances as VM execution frames (no Rust recursion).
      Colour-space/ExtGState/Form lowering is inlined at compile time; Type3
      and annotation appearance frames remain.
- [ ] Emit `DisplayList`/`LayoutPage` as per-page output separate from
      snapshots; keep page-level differential tests against the legacy path.
- [ ] Keep legacy `interp` as semantic reference until corpus parity; add
      page-level differential tests.
- [ ] Acceptance: PDF corpus raster/text gates pass with VM path; legacy
      `interp` only compiled behind feature for comparison.

## Phase 4 — Page-level content/snapshot and reader integration

Goal: reader page jumps restore minimal page context + page PS and render
fast, with dual original/translated VMs.

- [x] Page-local PS compilation path (`PageContent::from_page_source` /
      `from_page_source_spanned`) so minimal `PageContent` embeds only that
      page's program IR, not a document-wide program.
- [x] Minimal `PageContent` (page PS + context) is the scheduler's default
      cache entry (`savePage` without `{ full: true }`); full `PageSnapshot`
      is used only when the page depends on prior VM state.
- [x] Dual-VM page scheduler (`viewer.createPageScheduler` /
      `createPageJumpScheduler`): independent original/translated VMs,
      per-side `sourceKey|side|page` keys plus revision/epoch, and
      `invalidate(revision)` that drops cached entries and VMs.
- [x] `TorcularDocument.pageContent(page)` builds minimal `PSPC` content from
      a PDF page (lowered VM program + resolved fonts/images); the scheduler
      can store it through `viewer.pageContentCache`.
- [x] Wire PSPC content into the actual page-jump render path:
      `viewer.html?ps=1` (or `?render=ps`) routes visible pages through
      `ensureRenderedPs` → dual-VM scheduler/cache → `restorePageContent` →
      `runRenderCommands` → Canvas2D; the worker answers `page-content`
      requests with PSPC bytes and crop-box/rotation geometry.
- [ ] Prefetch/priority scheduling for PS pages and measure jump latency.
- [x] Cross-version policy: `PSPC` v6+ (and `PSVC` v6/`PSPS` v3) reject old
      versions; the migration policy is documented in `ps-vm-design.md`
      ("Format version and migration policy").
- [ ] Acceptance: page jump benchmark shows fast-start from cached minimal
      content; dual-side tests prove no state leakage; invalidation tests.

## Phase 5 — Save/restore memory, host codec, observability, verification

- [x] Page-jump allocation reclamation: `Vm::reset_for_page` clears and
      shrinks operands/exec/saves/dicts/gstates/host commands; minimal
      `PageContent::restore_vm` uses it.  The browser JIT host reuses a
      thread-local scratch buffer instead of allocating per batch.
- [x] Save-object invalidation/GC: `Vm::gc_saves` drops frames no reachable
      save object can restore, releases unreachable later-frame dict snapshots,
      and keeps undo logs needed by an earlier live frame; `reset_for_page`
      reclaims per-page allocations.  Array/string/dict undo remains intact.
- [x] Numeric register serialization for page-device state
      (`ContextRegisters`/`HostRegisters`/`device_flags`/host commands in
      `PSVC` v6, `PSPS` v3, `PSPC` v6).  The legacy `CheckpointHostCodec` slot
      remains available for optional opaque host payloads.
- [x] VM context/host watchpoints (`set_context_watchpoint`/
      `set_host_watchpoint`, `RunOutcome::Breakpoint`/`StepOutcome::Breakpoint`)
      and the JS bridge setters/clears.
- [x] JIT sampling/PC-map integration: `compile_ir_instrumented` emits a
      per-instruction counter and ring of `pc_map` indices; hosts set the
      period/read the ring through the public state addresses.
- [x] Debugger UI/source-level stepping: `ps-debugger.html` exposes load/run/
      step, breakpoints/watchpoints, register/stack/host-command/trace views,
      current source span, `sourceMap()` gutter breakpoints and current-line
      highlight.
- [x] `perf-lint` scope integrity: classified `torcular-typeset` (strict),
      `torcular-docmodel`/`torcular-ps-jit` (relaxed), refreshed the ratchet
      baseline for the current tree, and the strict gate passes
      (`tools/perf-lint.sh --allow-policy-edit`; the policy edit is the
      one-time acknowledgement).
- [ ] Broader Ghostscript differential suite and VM-vs-JIT fuzz coverage;
      page-jump benchmarks and full corpus gates.
- [ ] Acceptance: memory tests for save/restore, host codec round-trip,
      debugger contract tests, full corpus/perf gates green.

## Current status snapshot (2026-12-23)

Done: shared binary IR; VM core + observability; wasm JIT Type4 subset with
runtime repeat/roll, dynamic branch shapes, loop/exit/stopped/for/forall,
mark/counttomark/cleartomark and parity fixes; JIT tagged heap for literal
names/strings/arrays/dicts/`save`/`restore` (scratch-relative, `SCRATCH_BYTES`
= 768 KiB, shared/cyclic objects, per-sample reset); numeric JIT graphics
state, `gsave`/`grestore`, `showpage`, host-command queue and instrumented
sampling PC ring; e-graph optimizer; `ContextRegisters` (25) +
`HostRegisters` (56) + `device_flags`; numeric `HostCommand` protocol (34
opcodes including save/restore and colour/line state); `PSVC` v6; `PSPS` v3;
`PSPC` v6 minimal/full page content, fonts/images, `PageContent::from_page_source`
and `pdf_page_content`; PDF resource lowering for colour spaces/ExtGState/Form
XObjects; JS `TorcularPsVm` bridge with host register/command access,
`runRenderCommands` state snapshots, `sourceMap`, `imageInfo`, context/host
watchpoints and save GC; Canvas2D `ps-renderer.js`, viewer `?ps=1` page-jump
render path, worker `page-content`/geometry, debugger source-line
breakpoints; unified JS `CacheProvider` reuse for page content/snapshots;
VM-vs-JIT fuzz gate (numeric/control/state/path/tagged data) plus differential
command stream/register comparison; Ghostscript core differential suite
extended with graphics-state cases; perf-lint strict gate refreshed.

Open: JIT runtime procedure values and executable dynamic names (`exec`);
CID/two-byte text, embedded glyph faces/shaping and text rendering modes;
image masks/colour-space filter pipelines/file IO and CCITT/JBIG2 Canvas
decoding; patterns/shadings/inline images/Lab/CID-Type3 in PDF resource
lowering, alpha/blend/soft masks, Type3/annotation VM frames and
DisplayList/LayoutPage parity; JIT page command-stream parity for the new
state commands; page-jump PS benchmarks/prefetch; broader Ghostscript
differential/fuzz coverage and final full corpus gate.

Next: finish the v6/v3/v6 memory/Rust/JS test gates and full corpus pass for
this round, then close the remaining engine gaps in the order above.
