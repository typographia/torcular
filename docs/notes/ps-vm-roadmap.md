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
      Rust trait callbacks in the hot path.  20 opcodes (`moveto` .. `showpage`, `concat`, `eoclip`), bounded queue (`HOST_COMMAND_LIMIT = 65_536`), drained via
      `take_host_commands`/`drain_host_commands`.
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
- [ ] Names/strings/dictionaries/arrays/`save`/`restore`/`store`/`undef`/
      `length`/`maxlength`/`get`/`put`/`known`/`where`/`currentdict`/
      `countdictstack`/`cleardictstack` in JIT (tagged heap/value
      representation in wasm linear memory; shared semantics with VM).  The
      JIT continues to reject these and the VM is the fallback.
- [x] `gsave`/`grestore`/`showpage` and numeric context/host registers in the
      JIT.  State lives in the scratch region (`ContextRegisters`,
      `HostRegisters`, device flags, gsave depth, page counter); the host
      preloads/drains it through the public address helpers.
- [x] Expand the deterministic VM-vs-JIT fuzz generator to cover numeric,
      stack, control, numeric graphics-state and path-construction ops, plus
      dedicated differential tests for the produced host-command stream.
- [ ] Acceptance: fuzz gate covers all VM core opcodes; no JIT rejection for
      programs in the shared core subset; Ghostscript differential suite
      extended for new operators.  Names/strings/dicts remain the open JIT
      gap.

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
- [ ] Remaining text/font work: CID/two-byte encodings, font-resource
      resolution, text rendering modes, image/device operators.  The JIT still
      rejects `show`/`setdash` until it has a tagged heap.
- [x] Numeric image slice: host image registry (`Vm::define_image`/JS
      `defineImage`), `showimageid` -> `ShowImage` host command with the CTM,
      PDF `Do` image XObject lowering through an image resolver, page content
      image serialization, and image codec metadata for DCT/JPX/CCITT/JBIG2
      payloads (`defineImageFiltered`/`imageFilter`).
- [ ] PS `image`/colour-space filters, image masks and file IO; real device
      output consumption remains host work.
- [x] `showpage` emits the numeric `ShowPage` host command and stops the
      VM/JIT sample; the page counter and context/host banks travel with
      checkpoints/page snapshots.  Real device output consumption remains
      host work.
- [x] JIT parity for the implemented numeric state/path operators: the JIT
      writes the same context/host banks and appends the same host commands to
      a bounded linear-memory queue; `jit_path_and_state_stream_matches_the_vm`
      compares commands and registers against the VM.
- [ ] Acceptance: a PS page program renders through both VM and JIT with
      identical numeric command streams/context registers; snapshots restore
      mid-page state.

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
- [ ] Full PDF content lowering to VM tokens/dictionaries (Ghostscript-style
      PDF interpreter model), including colour spaces, ExtGState, fonts,
      images and resource dictionaries on `dicts`.
- [ ] Resource scopes, graphics-state stack, Forms, Type3 CharProcs,
      annotation appearances as VM execution frames (no Rust recursion).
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
      is used only when the page depends on prior VM state.  The render-path
      consumer remains open.
- [x] Dual-VM page scheduler (`viewer.createPageScheduler` /
      `createPageJumpScheduler`): independent original/translated VMs,
      per-side `sourceKey|side|page` keys plus revision/epoch, and
      `invalidate(revision)` that drops cached entries and VMs.  Actual
      page-jump render wiring remains open.
- [x] `TorcularDocument.pageContent(page)` builds minimal `PSPC` content from
      a PDF page (lowered VM program + resolved fonts/images); the scheduler
      can store it through `viewer.pageContentCache`.
- [ ] Wire that content into the actual page-jump render path; prefetch and
      priority scheduling; measure jump latency.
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
- [ ] Debugger UI/source-level stepping host work.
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
mark/counttomark/cleartomark and parity fixes; numeric JIT graphics state,
`gsave`/`grestore`, `showpage` and a bounded host-command queue; e-graph
optimizer; `ContextRegisters` (25) + `HostRegisters` (56) +
`device_flags`; numeric `HostCommand` protocol; `PSVC` v6; `PSPS` v3;
`PSPC` v6 minimal/full page content, fonts/images, `PageContent::from_page_source`
and `pdf_page_content`;
JS `TorcularPsVm` bridge with host register/command access and context/host
watchpoints; unified JS `CacheProvider` reuse for page content/snapshots;
VM-vs-JIT fuzz gate (numeric/control/state/path) plus differential command
stream/register comparison; Ghostscript core differential suite extended
with graphics-state cases.

Open: JIT tagged heap for names/strings/dictionaries/arrays/`save`/`restore`
(the VM remains the fallback); CID/two-byte text, font-resource resolution,
image/XObject/device operators; full PDF colour-space/ExtGState/Form lowering
and DisplayList parity; viewer page-jump render wiring and benchmarks;
debugger UI and JIT sampling; full corpus gates.

Next: the VM-side text/font/PDF-text and save-GC slices are in; the remaining
engine work is the JIT tagged heap, image resources and full PDF resource
lowering, then the viewer render path.  Phase 5 is host/debugger integration
and corpus verification.
