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
| `host_command_count` | integer (`u64`, read-only) | `0` | Pending numeric host commands queued by the VM. |
| `device_flags` | integer (`u64`) | `0` | Page-boundary/device flag bits, serialized in checkpoints and gsave state. |

## Numeric host registers (read/write)

`HostRegister` is a fixed 56-slot `f32` bank with a presence mask (same
encoding style as `ContextRegisters`; only written slots are serialized).
The unwritten CTM slots (`matrix_a`, `matrix_d`) read as the identity matrix;
other unset slots read as zero.
Hosts read/write through `Vm::read_host`/`Vm::write_host` or JS
`readHost`/`writeHost`; the VM never calls host code for these values.
Named slots (append-only numeric IDs):

- path/device: `line_cap`, `line_join`, `dash_count`, `dash_0`..`dash_7`,
  `flatness`, `stroke_adjust`, `page_rotation`, `device_dpi`, `page_box_x`,
  `page_box_y`, `page_box_width`, `page_box_height`, `output_intent`;
- colour/compositing: `fill_color_space`/`stroke_color_space` (`1` gray,
  `3` RGB, `4` CMYK), `blend_mode` (VM `setblendmode`),
  `soft_mask`, `overprint`, `fill_cyan`/`fill_magenta`/`fill_yellow`/
  `fill_black`, `stroke_cyan`/`stroke_magenta`/`stroke_yellow`/`stroke_black`;
- text: `text_font`, `text_size`, `text_leading`, `text_rise`,
  `text_render_mode`, `text_char_spacing`, `text_word_spacing`,
  `text_horizontal_scale`, `text_matrix_a`..`text_matrix_f`;
- path/clip state: `path_x`, `path_y`, `path_start_x`, `path_start_y`,
  `path_subpath_count`, `clip_x`, `clip_y`, `clip_width`, `clip_height`.

## Numeric host-command protocol

Rendering operators do not call host traits/callbacks.  The VM queues bounded
numeric commands (`HostCommand { opcode: u16, args: [f32; 8] }`,
`HOST_COMMAND_ARGS = 8`, `HOST_COMMAND_LIMIT = 65536`) and the host drains
them with `host_command_count()`/`host_commands()`/`take_host_commands()` /
`drain_host_commands()` (JS: `hostCommandCount`/`takeHostCommands`).
`HostCommandOpcode` numeric IDs are append-only:
`MoveTo=0`, `LineTo`, `CurveTo`, `ClosePath`, `Rect`, `NewPath`, `Fill`,
`Eofill`, `Stroke`, `Clip`, `BeginText`, `EndText`, `ShowText`, `ShowImage`,
`SetFont`, `SetTextMatrix`, `SetPageDevice`, `ShowPage=17`, `Concat=18`,
`Eoclip=19`, `SaveState=20`, `RestoreState=21`, `SetFillColorSpace=22`,
`SetStrokeColorSpace=23`, `SetFillColor=24`, `SetStrokeColor=25`,
`SetLineWidth=26`, `SetLineCap=27`, `SetLineJoin=28`, `SetMiterLimit=29`,
`SetDash=30`, `SetFlat=31`, `SetStrokeAdjust=32`, `SetOverprint=33`,
`ShowShading=34`, `SetFillShading=35`, `SetStrokeShading=36`,
`ShowTextWide=37`, `SetFillPattern=38`, `SetStrokePattern=39`,
`SetSoftMask=40`, `ClearSoftMask=41`, `FillStroke=42`, `EofillStroke=43`,
`BeginGroup=44`, `EndGroup=45` on the page protocol; lowered PDF
`B`/`B*`/`b`/`b*` and generated vector annotation forms execute
`fillstroke`/`eofillstroke` VM operators that emit the combined commands with
no arguments (Canvas2D replays fill then stroke from one path inside the same
optional soft-mask layer).  Transparency groups use `begingroup`/`endgroup`
operators: `BeginGroup` args are `[flags]` (bit 0 isolated, bit 1 isolated
gray group, bit 2 mask-only inline form group, bit 3 knockout, bit 4 CMYK ink
pass), carry the invocation state snapshot, and `EndGroup` composites the
group layer once with that style and the active soft mask; `/Group` content
starts at alpha 1, Normal blend and no mask, while mask-only form groups keep
per-mark alpha and composite at alpha 1 with the invocation blend.  Knockout
form/page/annotation groups are supported (isolated and non-isolated);
DeviceCMYK groups record two ink passes (`DrawOp::CmykGroup`) with image
marks, while ICCBased CMYK groups, CMYK shadings/masks/nested CMYK groups and
non-DeviceCMYK marks stay on legacy fallback.  Tiling/soft-mask cells replay
nested groups, images, fill/stroke, shadings, tiling patterns, soft masks and
CMYK groups.
Tiling pattern selection commands carry `[pattern_id, matrix a..f, 1]` (the
pattern tile is exposed to JS as cached `patternInfo(id)` with bounds, steps,
command list and coloured flag; an uncoloured pattern reads its tint from the
current fill/stroke paint colour).  Tile cells replay shading commands 34-36,
nested tiling patterns 38/39, soft-mask selections 40/41 and `ShowImage`;
recursive pattern cycles are rejected (nesting depth capped at 8) and tile
soft masks render into tile-sized scopes with the tile base matrix.
Soft-mask selection carries `[mask_id, 0..]`
(`clear_soft_mask` has zero args; `None` selects unmasked painting).  The VM
pattern and soft-mask tables are serialized with `PSVC` v21/`PSPS` v18/`PSPC` v20.
`softMaskInfo(id)` exposes `{bbox, luminosity, backdrop, transfer, commands}`
where `commands` use the same `{opcode, args, state}` layout as tiling pattern
commands; mask commands are captured with the form `/Matrix` composed into the
CTM at `/SMask` selection.  Mask groups replay tiling patterns (opcodes
38/39) and nested soft-mask selections (opcodes 40/41, depth-capped at 4);
Canvas2D applies alpha or Rec.601 luminosity (over `/BC`,
then `/TR`) per mark in a temporary layer and composites the result normally.
`ShowText` args are `[font_id, text a..f, code]` (codes with an exact f32
value); `ShowTextWide` carries `[font_id, code_hi16, code_lo16, 0,0,0,0,0]`
and reads the text matrix from the command state snapshot (`state.text[7..13]`
are `text_matrix_a..f` after the seven existing text fields), so arbitrary
4-byte CMap codes travel exactly.  `EndText` (opcode 11, IR `endtext` / PDF
`ET`) is emitted at each text-object end; converters use it to flush clip-mode
text (render modes 4-7) at the exact object boundary, and pattern/soft-mask
cell command lists now carry text commands too.  `ShowImage` args are
`[image_id, ctm a..f, 0]`.  Shading commands carry
`[shading_id, matrix a..f, flag]`: `ShowShading` paints the current clip with
the current CTM, `SetFillShading`/`SetStrokeShading` select a shading pattern
with the pattern matrix (flag bit 0 paints `/Background`), and a subsequent
fill/stroke paints the current path with it; color/line ops clear the
respective shading paint.  The VM shading registry is populated with
`Vm::define_shading(id, VmShading)` (axial/radial kinds plus `Raster` for
sampled/mesh shading pixels, matrix, stops, extend flags, background, bbox; JS
`shadingInfo(id)`) and serialized in `PSVC` v21/`PSPS` v18/`PSPC` v20.  The page-protocol state commands are emitted in
PostScript mode and suppressed in Type 4 mode: `gsave`/`grestore` append
`SaveState`/`RestoreState`; `SetFill/StrokeColorSpace` args are `[space]`;
`SetFill/StrokeColor` args are `[space, c0..c3]` (1 = gray, 3 = RGB, 4 = CMYK);
line/flat/stroke-adjust/overprint commands carry `[value]`; `SetDash` carries
`[phase, count, d0..d5]` (at most six entries in the command, full pattern in
the `dash_*` host registers).  Register image samples with
`Vm::define_image(id, ImageSpec { width, height, components, data, alpha })`
(JS `defineImage`/`imageData`/`clearImages`); `showimageid` emits `ShowImage`
with the current CTM.  `defineImageFiltered` registers DCT/JPX/CCITT/JBIG2
payloads (`ImageFilter` 1-4) and `imageFilter(id)` reports the codec;
`defineImageMask`/`ImageFilter::Mask = 5` stores 8-bit coverage (0 transparent,
255 paints current fill colour).  `imageInfo(id)` also returns `filterName`,
`imageMask`, `mask` and `alphaMask` (`{kind: "coverage", width, height, data,
matte}` or `{kind: "ranges", bits, components, ranges, matte}` for raw
`/SMask`/`/Matte` and `/Mask` metadata attached to codec payloads; the Canvas2D
renderer applies it with `applyAlphaMaskToRgba`).  Image tables (including mask
stencils and alpha metadata) travel in
`PSVC` v21, `PSPS` v18 and `PageContent` (`PSPC` v20).  Non-rasterizer image
lowering normalizes 1/2/4/8/16-bit raw samples with `/Decode` and colour-space
conversion; raw grayscale `/SMask` combines into RGBA and image masks paint
with the current fill colour/alpha in Canvas2D.
The queue is part of `PSVC` checkpoints and `PSPS` page snapshots; minimal
`PageContent` starts with an empty queue (host-level commands are re-emitted
when the page runs).

## Host font metrics and text commands

Text needs glyph advances, which are host/font data rather than VM state.
Register a numeric font id with `Vm::define_font(id, FontMetrics { widths,
default_width, .. })` (JS `defineFont(id, Float32Array, defaultWidth[, codeBytes])`;
`codeBytes` is 1 by default or 2 for fixed two-byte/CID codes).  `FontMetrics::new_with_encoding`
adds the variable/vertical source-code shapes: `1` fixed one-byte, `2` fixed
two-byte big-endian, `3` Shift-JIS mixed one/two-byte and `4` GBK mixed
one/two-byte, plus a vertical flag.  Advances are text-space units at font size
1, indexed by source code; `show` and PDF `Tj`/`TJ` share the same code
splitter.  `setfontid` and `setfontsize` set `text_font`/`text_size`; `setfont`
also accepts a number or a dictionary with a numeric `/FontId`.  `show` walks
the string as source codes and emits one `ShowText` host command per code
(codes outside the exact f32 range use `ShowTextWide` with a 16+16-bit split):

```text
args = [font_id, text_matrix_a, b, c, d, e, f, code]
```

The VM advances the text matrix by
`(width*size + char_spacing + word_spacing) * horizontal_scale/100` for
horizontal text, or along the text matrix's vertical axis (`c`/`d`) with no
horizontal scaling for vertical text.  Word spacing applies to one-byte code
`0x20`.  `FontMetrics` also carries arbitrary 1..4-byte embedded-CMap codespace
ranges (all u32 codes are supported through `ShowTextWide`), sparse width
overrides for larger codes, and per-glyph vertical origins `(v1x, v1y)` with
the `/DW2` default.  Explicit `/W2` CID-0 origins apply to unmapped codes;
mapped codes without `/W2` keep their horizontal width/2 plus the `/DW2`
default y.  For vertical
text the VM shifts only the emitted `ShowText`/`ShowTextWide` paint matrix by
the origin vector while the text matrix advances by the vertical width.  The font table
is serialized in `PSVC` v21/`PSPS` v18/`PSPC` v20; the code-shape byte still
carries the vertical flag, with the codespace/origin metadata after the width
table.  JS `TorcularPsVm.fontInfo(id)` returns `{id, codeBytes, vertical,
textMap?}` for the renderer (`null` when unregistered); `textMap` is a sparse
source-code → text object collected from the PDF font's ToUnicode/encoding
overrides when it differs from the shape default.  PDF-lowered metrics also
carry `baseName`, descriptor flags/weights/italic angle, `hasWidths`, sparse
`/Differences` glyph names, predefined/embedded CMap source→CID maps,
`CIDToGIDMap`, and identity/Unicode/standard-CID flags so host text conversion
matches legacy encoding and substitute selection.  When the PDF embeds a font
program, `fontFormat` (`truetype`/`opentype`/`type1`/`cff`) and `fontData`
(Uint8Array) expose it for host `FontFace` registration.  The Type 4 JIT tagged heap accepts
names/strings/arrays/dictionaries and `save`/`restore` with recursive `forall`
snapshots, and executes `show` when font metrics are baked at compile time
(the font-aware compile APIs and page-content fonts); static and runtime
numeric/dictionary/boolean `setfont` for baked fonts are supported, as are
embedded-CMap codespaces, sparse overrides, vertical origins and large width
tables via passive data-segment font tables (`SCRATCH_BYTES` now reserves
2 MiB after the 768 KiB heap, with `FONT_DATA_GLOBAL`/`IMAGE_COUNTER_GLOBAL`
and `FONT_CODE_GLOBAL_BASE` helper globals).  Runtime font-definition changes,
unbaked `show`, dynamic images in repeat/loop/dynamic-`exec` dispatch, and the
host image-decoder/rasterizer hook remain VM fallbacks.
`text_presence_addr(scratch)` exposes the text-register presence mask used by
baked-font `show` to reproduce VM unset defaults.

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

Watchpoints (control-plane, not serialized in checkpoints):
`set_context_watchpoint(register)` / `set_host_watchpoint(register)` stop
`run`/`run_limited` with `RunOutcome::Breakpoint` and `step` with
`StepOutcome::Breakpoint` after an instruction changes that register;
`clear_context_watchpoint`/`clear_host_watchpoint`/`clear_watchpoints`
remove them.  The JS bridge exposes `setContextWatchpoint`/
`setHostWatchpoint` and the matching clear calls; `step()` returns 3 for a
watchpoint stop.  `gcSaves`/`saveFrameCount` expose save-frame reclamation.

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
original.setContextWatchpoint('line_width');
original.setHostWatchpoint('path_x');
const outcome = original.run();       // 0 Completed, 1 PageBoundary, 2 Breakpoint
original.step();                      // 0 Executed, 1 PageBoundary, 2 Completed, 3 Watchpoint
original.readControl('debug_enabled');
original.readDebug('stack_peak');
original.readOpcodeCount(opcode);
original.trace();                     // [{step, proc, pc, opcode, stackDepth}]
original.samples();
original.lastError();                 // null | {error, proc, pc, step, stackDepth, executionDepth, source}
original.currentSpan();               // null | {start, end, line, column}
original.checkpoint();                // PSVC v21 bytes
original.restoreCheckpoint(bytes);
original.readContext('fill_alpha');
original.writeContext('fill_alpha', 0.5);
original.readHost('text_size');       // numeric host/device register
original.writeHost('text_size', 12);
original.clearHost();
original.defineFont(1, new Float32Array(256), 0); // 1-byte widths
original.defineFont(2, new Float32Array(65536), 0, 2); // fixed 2-byte CID codes
original.hostCommandCount();
original.takeHostCommands();          // [{opcode, name, args:[...]}]
original.runRenderCommands(1000000);// {outcome, steps, commands:[{opcode,name,args,state}]}
original.sourceMap();                 // [{proc, pc, start, end, line, column}]
original.imageInfo(imageId);          // {width, height, components, filter, data}
original.pageSnapshot();              // compact PSPS v18 bytes (IR excluded)
original.restorePageSnapshot(bytes);  // digest checked against loaded program
original.pageContent();               // self-contained PSPC v20 (IR + context + snapshot)
original.pageProgramContent();        // minimal PSPC v20 (page PS + context only)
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
carry a 32-byte program digest that restore verifies.  `PSVC` accepts only
v21, `PSPS` only v18 and `PSPC` only v20; old version bytes are rejected.

## Sandboxed PostScript files

`Vm` keeps a `FileTable` of host-registered virtual files plus `%stdin`,
`%stdout` and `%stderr` (no host filesystem access).  Hosts use
`define_file`/`file_contents`/`file_exists`/`remove_file`/`stdout_bytes`/
`stderr_bytes`; PostScript operators `file`, `closefile`, `read`, `readline`,
`readstring`, `readhexstring`, `write`, `writestring`, `writehexstring`,
`flushfile`, `fileposition`, `setfileposition`, `status`, `currentfile`,
`deletefile` and `renamefile` operate on tagged file dictionaries.  The file
numeric/soft-mask tables and handle positions are serialized in `PSVC` v21/`PSPS` v18/`PSPC` v20
and roll back with `save`/`restore`; Type 4 mode treats them as safe no-ops.
`runRenderCommands(limit)` steps the VM inside wasm and returns host commands
paired with the per-instruction register snapshot (CTM, fill/stroke colour,
line/dash/alpha, text state, page box); `outcome` is 0 completed, 1 page
boundary, 2 breakpoint, 3 step limit.  `sourceMap()` enumerates every IR
instruction span and `imageInfo(id)` exposes image codec metadata/payload for
the Canvas2D renderer.

## Source spans and JIT PC map

- IR compiled through `parse_ps_program_spanned`/`compile_program_spanned`
  stores one `SourceSpan { start, end, line, column }` per instruction; errors
  expose it in `last_error().source`.
- `torcular-ps-jit` emits `Compiled.pc_map` (`proc`, `pc`, wasm body
  instruction index, source span) and a `torcular.pcmap` wasm custom section
  for sampling profilers/stack unwinders.  `compile_ir_instrumented` emits a
  per-instruction counter and a 256-entry ring of `pc_map` indices; hosts arm
  it through the public sample-period/count/ring addresses (0 = off).  Prefer
  host sampling for production hot paths.

## Trace record/replay

`cargo run -p torcular-content --example ps_vm_trace -- --record FILE SOURCE`
records a `PSRT` bundle (initial unit-host checkpoint + trace frames);
`--replay FILE` restores the checkpoint, executes again and compares frames.

## Snapshot recommended for host debuggers

Take a snapshot only on demand (never per instruction): control registers,
debug register table, current source span, last error report, retained trace
ring, retained sample ring, opcode histogram, and checkpoint bytes if needed.
