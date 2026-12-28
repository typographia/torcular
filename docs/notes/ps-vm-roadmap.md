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
4. **No compatibility baggage for new page formats.** `PSPC` v20 already
   rejects v1-v19; bump versions freely when the numeric register/command layout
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
      Rust trait callbacks in the hot path.  46 opcodes: path/text/image/page
      commands `moveto` .. `eoclip` (0-19), `save_state`/`restore_state` and
      fill/stroke colour, line, dash, flat, stroke-adjust and overprint state
      commands (20-33), appended shading commands
      `show_shading`/`set_fill_shading`/`set_stroke_shading` (34-36),
      `ShowTextWide=37` for 4-byte CMap codes, tiling commands
      `SetFillPattern=38`/`SetStrokePattern=39`, soft-mask commands
      `SetSoftMask=40`/`ClearSoftMask=41`, combined path paint
      `FillStroke=42`/`EofillStroke=43`, and transparency groups
      `BeginGroup=44`/`EndGroup=45`; bounded
      queue (`HOST_COMMAND_LIMIT = 65_536`),
      drained via `take_host_commands`/`drain_host_commands`.
- [x] Add control registers for host interaction (`host_command_count`
      read-only, `device_flags` read/write) alongside `StepLimit`,
      `DebugEnabled`, `SamplePeriod`.
- [x] Serialize the numeric banks in `PSVC` v21 / `PSPS` v18 / `PSPC` v20 with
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
      Literal procedures now also materialize as tagged `TAG_PROC` values;
      supported runtime `exec`/`if`/`ifelse`/`repeat`/`loop`/`for`/`forall`/
      `stopped` dispatch through compiled per-procedure helpers (depth cap 64;
      recursion/queue/type failures return `EVAL_ERROR_*` codes).  Dynamic
      helpers may emit the full host-command graphics subset; executable
      dynamic names/runtime `Name` lookup now resolve through the dictionary
      stack; `forall` snapshots arrays/strings/dicts at loop start.
- [x] `mark`/`counttomark`/`cleartomark` (sentinel representation) and `bind`
      edge cases (number/mark/empty discard, literal procedure left for
      `exec`).
- [x] Names/strings/dictionaries/arrays/`save`/`restore`/`store`/`undef`/
      `length`/`maxlength`/`get`/`put`/`known`/`where`/`currentdict`/
      `countdictstack`/`cleardictstack` in JIT via a NaN-boxed tagged heap in
      scratch-relative wasm linear memory (mutable shared/cyclic objects,
      undo-backed `save`/`restore`, per-sample reset; `SCRATCH_BYTES = 768 KiB`
      imported-memory layout).  `N dict` records capacity so `maxlength`
      reports the allocation like Ghostscript (`<< >>` is 0), preserved in
      VM checkpoints, page snapshots and page content.  Runtime procedure values in stacks/arrays/
      dicts and dynamic `exec`/`if`/`ifelse` dispatch now work through
      `TAG_PROC` and `CallProc`; executable dynamic names and runtime `Name`
      lookup work through the dictionary stack, and dynamic `forall` snapshots
      its collection at loop start.  Procedure helpers may emit the full
      host-command graphics subset and runtime
      `repeat`/`loop`/`for`/`forall`/`stopped` (with `EVAL_ERROR_*` statuses
      for runtime failures).
- [x] `gsave`/`grestore`/`showpage` and numeric context/host registers in the
      JIT.  State lives in the scratch region (`ContextRegisters`,
      `HostRegisters`, device flags, gsave depth, page counter); the host
      preloads/drains it through the public address helpers.
- [x] Expand the deterministic VM-vs-JIT fuzz generator to cover numeric,
      stack, control, numeric graphics-state and path-construction ops, plus
      dedicated differential tests for the produced host-command stream.
- [ ] Acceptance: fuzz gate covers all VM core opcodes; no JIT rejection for
      programs in the shared core subset; Ghostscript differential suite
      extended for new operators.  Tagged data structures and dynamic
      procedure values/control frames and nested-container `forall` snapshots
      now have VM-vs-JIT differential/fuzz coverage; text (`show`) is supported
      with compile-time baked font metrics and code shapes 1..4.  The
      alpha/blend/text-render fidelity state ops also run in the JIT with the
      same context/host registers and runtime name/string blend modes.
      The PDF group/pattern/shading operators (`fillstroke`/`eofillstroke`,
      `begingroup`/`endgroup`, `setsoftmask`/`clearsoftmask`,
      `setfillpattern`/`setstrokepattern`, `setfillshading`/
      `setstrokeshading`, `showshading`) are IR ops 136-146 with VM-identical
      JIT host commands and fuzz/differential coverage.
      Sparse width overrides (codes outside the width table) are baked as
      extra width runs, embedded CMap codespace ranges split source bytes up
      to four-byte codes (emitting `ShowTextWide` plus a per-glyph
      `SetTextMatrix` snapshot beyond the exact `ShowText` range), and `/W2` vertical
      origins/horizontal fallback widths are baked for vertical `show`;
      unknown font ids without baked metrics match the VM's single-byte
      zero-width `show`/`setfont`.  Statically known PostScript `image`
      dictionaries (literal or bound via `def`/`load`, including image masks,
      filters, decode arrays and static `/ImageMatrix` values, plus sequential
      top-level sites and procedures executed once) are now baked through the
      shared VM image decoder and emit VM-identical `ShowImage` commands and
      image tables in both `VmMode::Type4` and `VmMode::PostScript`; font
      width tables beyond the static helper budget are copied via passive
      data-segment tables (`DataCountSection`/`MemoryInit`, scratch raised to
      2.75 MiB with `FONT_DATA_GLOBAL`/`IMAGE_COUNTER_GLOBAL`/
      `FONT_CODE_GLOBAL_BASE`), and boolean `setfont`/dynamic-procedure parity
      is covered.  Runtime images inside bounded `repeat`/`loop` bodies with
      stack-neutral state/static exits and bounded literal-recursion dispatch,
      same-spec dynamic-procedure image dispatch, and runtime booleans carried
      through arbitrary stack/container/procedure movement (NaN-boxed tag type
      0, `UnboxNumber` helper) now match VM in both modes.  Mutated runtime
      image dictionaries, differing image specs at the same sequential id,
      state-mutating/unresolved dynamic repeat bodies, the host
      image-decoder/rasterizer hook and PostScript file-table host I/O (all 16
      file operators reject at compile time; no host file-table memory/import
      channel exists) remain VM fallbacks.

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
- [x] Alpha/blend/text-render fidelity state: IR ops 128-135
      (`setfillalpha`/`setstrokealpha`/`setblendmode`/`settextrendermode`
      and `current*` queries) write the existing context/host registers and
      survive q/Q/checkpoints; PDF ExtGState `/ca` `/CA` `/BM` and text `Tr`
      lower to them; the JIT lowers the same ops (including runtime name/
      string blend-mode mapping and GS/restore of the registers); Canvas2D
      maps numeric blend modes to `globalCompositeOperation` and implements
      text render modes 0-7 (fill/stroke/invisible/clip variants).
- [x] `setdash` in the VM (array + phase -> dash count/slots/phase).
- [x] Group/pattern/shading host operators in shared IR and JIT: IR ops
      136-146 (`fillstroke`/`eofillstroke`, `begingroup`/`endgroup`,
      `setsoftmask`/`clearsoftmask`, `setfillpattern`/`setstrokepattern`,
      `setfillshading`/`setstrokeshading`, `showshading`); JIT pops 0/1/7
      operands and emits the same `HostCommand` arguments as the VM, with
      `group_pattern_and_shading_ops_match_vm_in_both_modes` and fuzz
      coverage.
- [x] VM text slice: host font metrics (`Vm::define_font`/JS `defineFont`),
      `setfontid`/`setfontsize`/`setfont`, `show` with `ShowText` host
      commands, text-matrix advances, and font serialization in
      `PSVC`/`PSPS`/`PSPC`.  `FontMetrics` supports four legacy source-code
      shapes (`1` fixed one-byte, `2` fixed two-byte big-endian, `3` Shift-JIS
      mixed one/two-byte, `4` GBK mixed one/two-byte), arbitrary 1..4-byte
      embedded-CMap codespace ranges (4-byte codes above the exact f32 range
      emit `ShowTextWide` with a 16+16-bit code split, preceded by a
      per-glyph `SetTextMatrix` snapshot so multi-code wide shows keep their
      own origins), sparse width/origin metadata (`/W2` CID-0 explicit origin
      handled for unmapped codes without changing mapped fallback), per-glyph
      vertical origins and vertical writing via `new_with_encoding`; PDF CID
      fonts produce dense or sparse width tables and `Identity-V` uses
      vertical widths.  VM `show` and PDF `Tj`/`TJ` lowering share
      `FontMetrics::split_codes`; `PSVC` v21/`PSPS` v18/`PSPC` v20 serialize
      the metadata.
- [x] Text/CMap edge cases: 4-byte embedded CMaps (arbitrary 1..4-byte
      codespaces) and sparse `/W2` CID-0 default origins are covered by VM/PDF
      and JS renderer tests.
- [ ] Remaining text/font work: embedded font programs/shaping.  PDF text
      lowering resolves page/form font resources.  `FontMetrics` now carries a
      sparse source-code → text map (`PSVC` v21 / `PSPS` v18 / `PSPC` v20)
      built from encoding overrides and per-font ToUnicode CMap entries
      (capped at 1024 entries per font), `fontInfo` exposes it as
      `textMap`, and Canvas2D `decodeFontText` consults it before shape
      decoding.  `FontMetrics` also carries the embedded font program and
      format (`fontData`/`fontFormat` in `fontInfo`); the Canvas2D renderer
      registers it through `FontFace` when the host provides `document.fonts`.
      Vertical glyph variants and complex shaping remain open.  The JIT executes `show`
      when font metrics are baked at compile time with legacy code shapes
      1..4, static and runtime numeric/dictionary `setfont` for baked fonts
      (including runtime code-shape changes and unknown ids), and
      `showimageid`; sparse width overrides, embedded-CMap codespace splitting
      (including `ShowTextWide` beyond the exact `ShowText` range) and vertical
      origins are baked (generated
      differential fuzz covers combined sparse overrides/codespaces/origins,
      including four-byte wide codespaces),
      while the `image` dictionary operator, over-budget width tables and
      unsupported static `setfont` operand types still fall back to the VM.
- [x] Numeric image slice: host image registry (`Vm::define_image`/JS
      `defineImage`), `showimageid` -> `ShowImage` host command with the CTM,
      PDF `Do` image XObject lowering through an image resolver, page content
      image serialization, and image codec metadata for DCT/JPX/CCITT/JBIG2
      payloads (`defineImageFiltered`/`imageFilter`).  `pdf_page_content_with_rasterizer`
      predecodes XObject **and inline** terminal codecs/masks through a host
      `ImageRasterizer` into raw RGBA `ImageSpec`s (form-scoped raw resources
      included); the web `pageContent` bridge uses `CpuImageRasterizer`, so
      Canvas2D renders DCT/JPX/CCITT/JBIG2 and SMask-backed images without a
      JS decoder.  Rasterizer-decoded `/ImageMask` stencils (XObject, inline and
      PS `image` dictionaries) keep `ImageFilter::Mask = 5` 8-bit coverage
      instead of collapsing to raw RGBA, preserving fill-colour tinting.
- [x] Non-rasterizer image pipeline: XObject and inline raw images support
      BitsPerComponent 1/2/4/8/16 (MSB-first packing, row padding, `/Decode`,
      device/Indexed/Lab/Separation/DeviceN conversion); multi-component
      Separation/DeviceN tint folding now covers 1/2/4/8/16-bit samples and a
      colour-key `/Mask` (baked into a Gray `/SMask`, ignored when an `/SMask`
      already exists), while codec-encoded DeviceN payloads still report the
      parse-time limit as a diagnostic; inline/XObject
      `/ImageMask` stencils normalize to `ImageFilter::Mask = 5` 8-bit coverage
      and paint with the current fill colour/alpha in Canvas2D, raw grayscale
      `/SMask` combines into RGBA, and non-terminal filter chains are stripped
      around DCT/JPX/CCITT/JBIG2 passthrough.  The VM image registry now
      serializes in `PSVC` v21 and `PSPS` v18 (and `PSPC` v20); JS
      `imageInfo` exposes `imageMask`/`mask`/`filterName` and `defineImageMask`.
      Non-device `/SMask` spaces that resolve to a single gray component
      (Indexed/Separation/DeviceN) and CMYK-base `/SMask`/`/Matte` convert to
      RGBA through the shared image path.  DCT, JPX, CCITT Group 3/4 and JBIG2
      payloads with non-device colour spaces decode content-side
      (`jpeg-decoder`/`hayro-jpeg2000`/`fax`/`hayro-jbig2`) and reuse the raw
      conversion path (for example Indexed/Lab/DeviceN); a JPX embedded alpha
      channel becomes coverage-mask alpha when no PDF `/SMask`/`/Mask` exists.
      Codec-image raw `/SMask`/`/Matte` and `/Mask` arrays/stencils now travel
      as `ImageAlphaMask` metadata (`Coverage` or `Ranges`, serialized in
      `PSVC` v21/`PSPS` v18/`PSPC` v20, exposed to JS as
      `imageInfo.alphaMask`) and the Canvas2D renderer applies them with
      `applyAlphaMaskToRgba`.
- [x] Sandboxed PostScript file IO: `FileTable` virtual files plus
      `%stdin`/`%stdout`/`%stderr`, host APIs `define_file`/`file_contents`/
      `stdout_bytes`/`stderr_bytes`, and operators `file`, `closefile`, `read`,
      `readline`, `readstring`, `readhexstring`, `write`, `writestring`,
      `writehexstring`, `flushfile`, `fileposition`, `setfileposition`,
      `status`, `currentfile`, `deletefile` and `renamefile`; state serialized
      in `PSVC` v21/`PSPS` v18/`PSPC` v20 with save/restore rollback and safe
      Type 4 no-ops.
- [x] PS `image` dictionary (`/Width` `/Height` `/BitsPerComponent`
      `/DataSource` `/ImageMatrix` `/Filter` `/ColorSpace`): shares the
      non-rasterizer image decode path, including `/ImageMask`, 1/2/4/8/16-bit
      samples, `/Decode`, device/Indexed/Lab/Separation/DeviceN conversion,
      grayscale or resolved-gray `/SMask`, CMYK-base `/SMask`/`/Matte`, `/Mask`
      colour-key/stencil arrays and representable `/Matte` unpremultiplication;
      DCT/JPX/CCITT/JBIG2 payloads with non-device spaces decode content-side
      (including PS `/DecodeParms` for CCITT); raw
      masks around codec payloads become `ImageAlphaMask` metadata unless the
      host installs an image decoder via `Vm::set_image_decoder`
      (`image_rasterizer_decoder(Arc<dyn ImageRasterizer>)` wraps a display
      rasterizer), which converts the PS image dictionary through the shared
      PDF image path into a raw RGBA `ImageSpec`.
- [x] Shading slice: VM `VmShading` registry
      (`define_shading`/`shading_spec`/`shadings`), axial/radial gradient kinds
      plus `VmShadingKind::Raster` for sampled (type 1) and mesh (types 4-7)
      shadings (bounded `Arc<[u8]>` RGBA samples, bounds, row order), serialized
      in `PSVC` v21 / `PSPS` v18 / `PSPC` v20 and exposed to JS as
      `shadingInfo(id)`.  PDF `/Shading` and `/PatternType 2` shading patterns
      lower through `/sh` and `/Pattern` `scn`/`SCN` (fill and stroke);
      pattern matrices anchor to the content-stream start CTM.  Append-only
      host commands 34-36 carry `[shading_id, a..f, flag]`; Canvas2D builds
      axial/radial gradients and paints cached raster shadings with
      CTM/pattern-matrix composition, current-clip/path/bbox clipping,
      extend/background clipping, alpha/blend and stroke CanvasPattern
      transforms (unsupported stroke pattern transforms skip safely).
- [x] Tiling pattern slice: PDF `/PatternType 1` colored (`PaintType 1`) and
      uncolored (`PaintType 2`, `/Pattern` base + `scn`/`SCN` tint) tiles parse
      with `/BBox`, `/XStep`, `/YStep`, `/Matrix` anchored to stream-start CTM
      (including forms), and cell content lowered into a compact serializable
      command list (per-paint state snapshots).  Append-only host commands 38/39
      (`set_fill_pattern`/`set_stroke_pattern`, args `[id, matrix a..f, 1]`;
      uncoloured patterns take their tint from the current fill/stroke paint)
      and JS `patternInfo(id)` drive Canvas2D replicated tiles with bbox
      clipping, cached device-resolution surfaces, tint, alpha/blend and stroke
      CanvasPattern transforms.  Tile cells replay shadings (opcodes 34-36),
      tiling patterns (opcodes 38/39, depth-capped nested patterns), inline
      images (`ShowImage`), combined fill+stroke and soft masks (opcodes 40/41
      with tile-sized mask scopes), merging cell
      fonts/images/shadings/patterns/soft-masks into the page tables;
      page-device commands, recursive pattern cycles and malformed content
      reject to fallback.  Serialized in `PSVC` v21 / `PSPS` v18 / `PSPC` v20.
- [x] ExtGState soft-mask slice: `/SMask` dictionaries parse `/S` alpha or
      luminosity, `/G` transparency-group form (`/BBox`, `/Matrix`, own scoped
      resources or page-scope fallback), `/BC` backdrop and `/TR`/`/TR2`
      transfer table; `/SMask /None` clears the active mask.  Group content is
      captured into a `VmSoftMask` command list (paths, text, images,
      shadings, tiling patterns and nested soft masks, depth-capped at 4),
      serialized in a page content table (`PSVC` v21 / `PSPS` v18 / `PSPC`
      v19).  Append-only host commands 40/41 select/clear the mask and
      JS `softMaskInfo(id)` exposes the table; Canvas2D renders alpha or
      luminosity masks (Rec.601 luma over `/BC`, transfer applied) into a
      cached surface scoped to the base matrix and size (page or tile cell),
      masks each mark's own layer with `destination-in` and composites the
      masked result normally over the backdrop, preserving save/restore and
      alpha/blend/shading/tiling-pattern marks.  Inlined forms executed under
      an active mask emit a mask-only group wrapper (`BeginGroup` flag 4) so
      their marks composite into one layer and are masked once, with per-mark
      alpha and group-level invocation blend.
- [x] Generated vector annotation appearances: `/Text` note icons,
      Square/Circle boxes, Ink strokes, Redact outlines and
      Highlight/Underline/Squiggly/StrikeOut quads lower the shared legacy
      generator's PDF content into VM annotation forms with converted
      `/GS` alpha/blend resources, `/BBox` placement, `/Text`'s 20x20 icon
      rect and rotation/no-rotate handling; `B`/`B*`/`b`/`b*` lower to
      `FillStroke=42`/`EofillStroke=43` (Canvas2D replays fill then stroke
      from one path in the same optional mask layer, including inside tiling
      pattern cells and soft-mask groups).
- [x] Generated FreeText and widget annotation appearances: the shared legacy
      generator's content lowers with converted ExtGState resources and
      registered VM font ids (page/AcroForm `/DR` or Helvetica fallback,
      including FreeText `/RC` rich-text runs), `/NeedAppearances` regenerates
      widgets ahead of stored `/AP`, and `Tx`/`Btn`/`Ch` fields cover text,
      check/radio/push buttons, combos and list boxes; `BMC`/`EMC` marked
      content is ignored.  Type3 `/DA` fonts convert their CharProcs and
      legacy resource scope (fonts/ExtGStates/type3 id registry) into VM
      Type3 font tables, so generated FreeText/widget appearances with Type3
      fonts lower inline too (nested Type3 scopes depth-capped).
- [x] Transparency groups: form and annotation appearance `/Group << /S
      /Transparency >>` parses `/I` isolation, `/K` knockout and `/CS`
      component class.  Named `/CS` resources resolve through the form or
      annotation appearance `/Resources` map, and page group `/CS` falls back
      to the page `/Resources /ColorSpace` dictionary.  Page-level forms emit `BeginGroup=44`/`EndGroup=45`;
      group content resets to alpha 1, Normal blend and no soft mask, Canvas2D
      paints the group into an offscreen layer and composites it once with the
      invocation alpha/blend (applying an active soft mask to the group result
      once), and isolated `/DeviceGray` groups gray the buffer with Rec.709
      luma before compositing.  Flag bit 2 marks a mask-only inline form group
      that keeps per-mark alpha and composites the masked layer at alpha 1.
      A page `/Group << /S /Transparency /CS /DeviceGray >>` wraps the page
      content in an isolated gray group (flags 3) and leaves annotation
      appearances outside it; a page `/CS` with RGB components is a no-op, and
      isolated `/DeviceCMYK` or knockout page groups reject clearly to
      fallback.  Isolated `/DeviceCMYK` form groups, knockout groups and groups
      inside tiling/soft-mask cells reject clearly to fallback.
- [x] `showpage` emits the numeric `ShowPage` host command and stops the
      VM/JIT sample; the page counter and context/host banks travel with
      checkpoints/page snapshots.
- [x] Host rendering protocol: VM emits `save_state`/`restore_state` and
      colour/line/dash state commands before path/paint commands;
      `TorcularPsVm.runRenderCommands` returns commands paired with the
      per-instruction register snapshot; `ps-renderer.js` implements a
      Canvas2D consumer (user-space paths painted with the paint-time CTM,
      CMYK/RGB/gray, stroke/dash, clip/even-odd clip, text, raw/DCT/JPX and
      predecoded RGBA images,       crop box/rotation).  Embedded glyph faces register through `FontFace`
      and contiguous same-style runs on the VM baseline batch into one
      `fillText`/`strokeText` string when `measureText` matches the VM
      advances, with bounded horizontal scaling when shaping changes the run
      width and per-glyph fallback on larger divergence; vertical glyph
      variants/complex shaping and inline terminal codecs without a host
      rasterizer remain host gaps.
- [x] JIT parity for the implemented numeric state/path operators: the JIT
      writes the same context/host banks and appends the same host commands to
      a bounded linear-memory queue; `jit_path_and_state_stream_matches_the_vm`
      compares commands and registers against the VM.  `CompileOptions`
      (`compile_ir_for_mode`/`compile_with_mode`/`compile_page_content_with_mode`)
      selects `VmMode::PostScript`, where the JIT now emits the same appended
      save/restore, colour-space/colour, line/dash/flat/stroke-adjust/
      overprint and `ShowPage` argument commands as the VM, with static
      command-budget checks (`JIT_HOST_COMMAND_CAPACITY = 48`, state stride
      336 bytes); Type 4 defaults suppress those commands.  VM-vs-JIT
      differential tests cover both modes, registers and command streams.
- [ ] Acceptance: a PS page program renders through both VM and JIT with
      identical numeric command streams/context registers; snapshots restore
      mid-page state.  VM/JIT command streams and registers now match in both
      modes and the VM→Canvas2D render path is wired; `PageContent` now stores
      the JIT emit mode in its header (`from_jit_with_mode`) so lazy
      recompilation preserves the protocol; runtime `gsave` overflow
      reporting remains.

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
      Cal/ICCBased/Indexed/Lab/Separation/DeviceN (interpreter colour-space
      parser + tint transforms; nearest-device or gray-tint fallback),
      `gs` ExtGState line width/cap/join/miter/dash/overprint (fill/stroke
      overprint fields no longer mask each other), Form XObjects inlined with
      implicit save/restore, form `Matrix`, `BBox` clip, form-scoped resources
      and nested forms (depth capped), and XObject colour-space resolution.
      Inline images (`BI`/`ID`/`EI`) register unique image ids and emit
      `showimageid`: raw/Flate/ASCII85 and DCT/JPX/CCITT/JBIG2 payloads,
      device/Indexed/Lab/Separation/DeviceN inline colour conversion (8-bit),
      resource-named colour spaces, merged with XObject image tables.
      With a host rasterizer, inline images also predecode terminal codecs,
      image masks/SMask, low bit depths and non-device spaces to raw RGBA,
      using raw resource scopes; without a rasterizer the converter also
      handles 1/2/4/8/16-bit samples, image masks, device/Indexed/Lab/
      Separation/DeviceN colour conversion and raw grayscale SMask alpha.
      ExtGState alpha/blend and text render modes now lower to the fidelity
      ops; axial/radial and sampled/mesh `/Shading` plus `/PatternType 2`
      shading patterns lower through the shading registry and `/Pattern`
      `scn`/`SCN` for fill and stroke; Type3 CharProcs lower inline with the
      glyph/font/text matrices (bounded nested Type3 depth), and annotation
      `/AP /N` appearance streams append after page content with Screen
      visibility flags, `/Rect`/`/BBox`/`/Matrix`, `/AS` state, page rotation
      and OCG filtering.  Lab custom whitepoints and ICC/Cal profile
      conversion remain rejected/approximated; generated FreeText and widget
      appearances (including Type3 `/DA` fonts) now lower; knockout
      form/page/annotation groups and DeviceCMYK groups (two ink passes, image
      marks) are lowered, while ICCBased CMYK groups, CMYK shadings/masks,
      nested CMYK groups and non-DeviceCMYK marks reject to legacy.
- [ ] Full PDF content lowering to VM tokens/dictionaries (Ghostscript-style
      PDF interpreter model), including colour spaces, ExtGState, fonts,
      images and resource dictionaries on `dicts`.
- [x] Lower Type3 CharProcs and stored annotation appearance frames in the VM
      slice (inline lowering with bounded recursion; annotation visibility,
      placement, state and resources), generated vector annotation
      appearances, and generated FreeText/widget appearances (including Type3
      fonts), plus knockout and DeviceCMYK transparency groups.  Full VM
      execution frames without Rust recursion remain under the next bullet.
- [ ] Resource scopes, graphics-state stack and Forms as VM execution frames
      (no Rust recursion).  Colour-space/ExtGState/Form lowering is inlined at
      compile time.
- [ ] Emit `DisplayList`/`LayoutPage` as per-page output separate from
      snapshots; keep page-level differential tests against the legacy path.
      `ps_vm::layout_page_from_page_content` now records VM `ShowText`/
      `ShowTextWide` glyphs into a `LayoutPage` (text map plus WinAnsi/UTF-16BE/Shift-JIS/GBK decode,
      full text-matrix linear part for rotated/scaled glyph styles and advances,
      per-glyph `SetTextMatrix` snapshots for wide shows, `group()` runs), and
      `ps_vm::display_list_from_page_content` converts VM path/paint host
      commands into `DrawOp::Path` with CTM-transformed micro-point segments,
      fill/stroke colours/alphas, line/dash style and blend mode.  `ShowText`
      and `ShowTextWide` now convert too (embedded TrueType/OpenType/Type1/CFF
      programs and unembedded standard-width fallback fonts, render modes
      0-7, wide/per-glyph matrices, vertical metrics, fill/stroke patterns,
      alpha/blend and active clip/group/soft-mask nesting), with the text
      converter isolated in `ps_vm/output/text.rs`.  Tiling-pattern and
      soft-mask cell command lists now convert `ShowText`/`ShowTextWide`,
      per-glyph matrices, clip frames and save/restore (uncolored cells force
      outline text), and the explicit `endtext` IR/PDF `ET` boundary reuses
      host opcode `EndText=11` so clip-mode text (4-7) flushes exactly at text
      object end.  `FontMetrics` now carries base name, descriptor
      flags/weights/italic angle, `/Differences` glyph names, predefined and
      embedded CMap source→CID maps, CID→GID and identity/UTF-16/standard-CID
      flags (PSVC 21 / PSPS 18 / PSPC 20), covering unembedded substitute
      selection, Differences and composite CMaps/CIDToGID in the display-list
      converter.  Tiling/soft-mask cells now also convert nested groups,
      images, fill/stroke, shadings, tiling patterns, soft masks and CMYK
      groups; unregistered fonts and the unsupported CMYK/ICC/shading/mask
      combinations above still reject to legacy.  Knockout groups use
      `BeginGroup` flag bit 3 and CMYK ink-pass groups flag bit 4 (append-only
      args, no format-version change); `ps_vm/output/text.rs` and
      `ps_vm/output.rs` stay under the lint file-size caps via helper modules.
      Raw/DCT/JPX/CCITT/JBIG2
      images with coverage/range alpha metadata become `DrawOp::Image`, `sh`
      shadings become `DrawOp::Shading`, fill/stroke shading and tiling
      patterns become clipped `DrawOp::Shading`/`DrawOp::TilingPattern` ops
      (tiling cells converted to display lists, stroke patterns clipped to the
      stroke band), path-only isolated/gray groups are wrapped in
      `DrawOp::Group`, mask-only inlined-form groups apply their soft mask once
      to the group, and every group frame restores the invocation mask, `q`/`Q`-scoped clip paths
      become `DrawOp::Clip`, and active soft masks wrap path/image/shading
      marks with `DrawOp::SoftMask` (path/image mask cells converted).  Page-level differential tests compare
      VM `LayoutPage` text glyphs/positions/advances and VM `DisplayList`
      path/text ops against the legacy `Interpreter` on simple PDF pages;
      broader differential corpus and non-text cell ops remain open.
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
- [x] PS page prefetch/priority pipeline (`createPsPagePipeline`): cached
      PSPC prepare stage with bounded background concurrency, deduped pages,
      reserved interactive jump slot and lower-priority prefetch cancellation,
      serialized per-side VM restore/render, epoch invalidation with no stale
      cache writes, jump upgrade of an in-flight prefetch, and timing/counters
      (`psMetrics()` + debug registers) for cache/worker-fetch/store/restore/
      render/total latency.  Viewer prefetches neighbouring visible pages.
- [x] Per-page PS fallback in the viewer: a `page-content` fetch/restore/render
      failure marks the page, cancels pending PS work, drops its cached PSPC,
      and re-renders it through the worker raster path while keeping the
      already-requested text/link layers.  Fallback pages skip PS on later
      jumps/prefetches; `psMetrics().fallback` and `ps.pages_fallback` /
      `ps.fallback.*` debug registers expose the last error, phase and skipped
      retries.
- [x] Record PS page-jump benchmark numbers with the reproducible
      `tools/bench-ps-page-jump.mjs` harness (headless Chrome + real wasm
      viewer).  Median of 5 runs on the rotated fixture: PS cold wall 11.5 ms
      (pipeline 6.9 ms), warm 5.8 ms (pipeline 2.8 ms), worker canvas2d cold
      9.4 ms; final recorded run 8.6/6.7 ms PS and 10.4 ms worker.  No JS or
      console errors; prefetch-driven cached jump verified.
- [x] Cross-version policy: `PSPC` v20 (and `PSVC` v21/`PSPS` v18) reject old
      versions; the migration policy is documented in `ps-vm-design.md`
      ("Format version and migration policy").
- [x] Acceptance: page jump benchmark shows fast-start from cached minimal
      content; dual-side tests prove no state leakage; invalidation tests.
      The pipeline/benchmark harness records warm jumps below cold (median
      5.8 ms vs 11.5 ms wall) and the JS tests cover dual-side caching,
      prefetch priority, invalidation and jump upgrades.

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
      `PSVC` v21, `PSPS` v18, `PSPC` v20).  The legacy `CheckpointHostCodec` slot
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
      full corpus gates.  The deterministic VM-vs-JIT fuzz generator now also
      covers the fidelity state ops, gray/RGB/CMYK paint variants and
      `eofill`/`eoclip`; a dedicated parity test covers `setfillalpha`/
      `setstrokealpha`/`settextrendermode`/`setblendmode` and `current*`
      queries in both modes.  Quick gate after the latest release rebuild: text
      55/60 pass (5 skip: 1 damaged + 4 encryption-unsupported), raster 30/30
      pass, item 55/60 ok plus 1 damaged and 4 pre-existing Adobe PubSec
      `encryption-unsupported` handlers (the canonical gate intentionally
      exits 1 on those).
- [ ] Acceptance: memory tests for save/restore, host codec round-trip,
      debugger contract tests, full corpus/perf gates green.  Perf-lint strict
      is at 0 violations with `--allow-policy-edit` ack for the existing
      baseline edit; the encryption gate failure is unrelated to PS work.

## Current status snapshot (2026-12-24)

Done: shared binary IR; VM core + observability; wasm JIT Type4 subset with
runtime repeat/roll, dynamic branch shapes, loop/exit/stopped/for/forall,
mark/counttomark/cleartomark and parity fixes; JIT tagged heap for literal
names/strings/arrays/dicts/`save`/`restore` (scratch-relative, `SCRATCH_BYTES`
= 768 KiB, shared/cyclic objects, per-sample reset), tagged runtime procedure
values + dynamic `exec`/`if`/`ifelse`/`repeat`/`loop`/`for`/`forall`/`stopped`/
recursion and full host-command graphics helpers through
`TAG_PROC`/`CallProc` with `EVAL_ERROR_*` statuses;
numeric JIT graphics state, `gsave`/`grestore`, `showpage`, host-command
queue, baked-font `show` with code shapes 1..4 (plus text-register presence),
instrumented sampling PC ring, and PostScript-mode host-state command parity
via `CompileOptions` (46 protocol opcodes, `SetDash`, 336-byte gsave stride,
48-command static budget); e-graph optimizer; `ContextRegisters` (25) +
`HostRegisters` (56) + `device_flags`; `PSVC` v21; `PSPS` v18; `PSPC` v20
minimal/full page content, fonts/images/shadings/patterns/soft-masks and
transparency groups (fixed 1/2-byte,
mixed Shift-JIS/GBK codes, embedded CMap codespaces, vertical
origins/horizontal metrics), `PageContent::from_page_source` and
`pdf_page_content`/`pdf_page_content_with_rasterizer`; PDF resource lowering
for colour spaces (device/Cal/ICC/Indexed/Lab/Separation/DeviceN), ExtGState
(line/dash/overprint/alpha/blend), text render modes, Form XObjects, inline
images (converter plus rasterizer-predecoded XObject/inline terminal images
and masks), non-rasterizer 1/2/4/8/16-bit raw/XObject/inline images, image
masks and raw grayscale SMask alpha, axial/radial shadings, sampled/mesh
raster shadings and `/PatternType 2` shading patterns, Type3 CharProcs and
stored/generated annotation appearances (vector shapes, FreeText and widgets);
lazy/ranged documents
resolve the page closure before lowering PSPC;
JS `TorcularPsVm` bridge with host register/command access,
`runRenderCommands` state snapshots, `sourceMap`, `imageInfo`
(mask/filter metadata), `fontInfo` (code shape/vertical), `shadingInfo`
(axial/radial gradient and raster shading specs), `patternInfo` (tiling tile
commands/tint), `softMaskInfo` (mask-group commands, luminosity/backdrop/
transfer), context/host watchpoints and save GC; Canvas2D
`ps-renderer.js` with save/restore clip tracking, crop/rotation fix, code-shape
text decoding (WinAnsi/UTF-16BE/Shift-JIS/GBK) and vertical-origin support,
imageDecoder hook plus mask-stencil tinting, axial/radial gradient and raster
shading fills/strokes plus `sh` current-clip painting, replicated tiling
pattern fills/strokes, alpha/luminosity soft-mask layers with `/BC`/transfer
tables, blend-mode mapping and text render modes 0-7 (clip modes persist as
glyph boxes from host text metrics or the em fallback across following marks in page, tile and mask layers);
viewer `?ps=1` page-jump render path with `createPsPagePipeline` prefetch/
priority scheduling, per-page worker-raster fallback for unsupported pages,
and `psMetrics()` latency/fallback harness; `tools/bench-ps-page-jump.mjs`
headless real-wasm benchmark; worker `page-content`/geometry; debugger
source-line breakpoints; unified JS `CacheProvider` reuse; VM-vs-JIT fuzz gate
(numeric/control/state/path/tagged data/dynamic procedures/nested `forall`
snapshot mutation and generated save/restore mutations) plus PostScript/Type4
command-stream/register differential
tests; Ghostscript core differential suite; perf-lint strict gate at 0
violations.

Wave 3 (2026-12-26): closed JIT runtime image/repeat gaps — scanner hashes
canonical runtime image dictionaries (nested dict/array/string/bool/name),
merges conditional/dictionary-get alternatives and branch/save-restore state,
assigns distinct host image ids when specs differ at one sequential site, and
dispatches by dict hash or baked matrix; state-mutating bounded
`repeat`/`loop`/`for` bodies bake per-execution specs and execute runtime
`exit` targets (queue overflow stays `EVAL_ERROR_COMMAND_QUEUE`).  Host
image-decoder/rasterizer hooks remain VM-only with an explicit JIT diagnostic.
VM `FileTable` is now a public bounded host API (`define_file`, open/close,
read/write/seek/positioned I/O, delete/rename, validation, standalone `PSFT`
v1 codec) with wasm bindings; PDF forms lower once per invocation into VM
procedure frames stored in `__torcular_pdf_forms /fN { ... }` and execute
through ordinary `get exec` frames preserving `/Matrix`, BBox clip, `/Group`,
`gsave`/`grestore` and resource scope, with depth-8/cycle rejection.
Pure-Rust `rustybuzz` shaping is the default for page/rich text (Arabic
joining, complex LTR, GPOS, RTL visual order) without native HarfBuzz, and
1:1 vertical runs substitute `vert`/`vrt2` glyph ids while keeping `/W2`
advances.  XFA gained a sandboxed JS event/field layer (`xfa.form`, global
field values, load `initialize`→`formReady`→`calculate` fixpoint, SOM-path
updates applied to layout/painter), AcroForm JS gained live field/doc/event
objects and AF helpers with validate/format/calculate value write-back in web
and CLI.  Translation M4 gained `LayoutAnalysis` JSON/OCR-line/table synthesis,
real placed `out_region` association boxes, over-graphic line handling and an
opt-in `--qa-ink` ink-coverage diagnostic.  PubSec now supports encrypted
PKCS#8/PBES1/PBES2/PKCS#12/legacy PEM keys, PFX data/encryptedData/signed
authSafe variants (RSA/EC signers), CMS OAEP and P-256/P-384 ECDH recipients,
and AES/3DES/RC2/RC4 content ciphers; PFX `envelopedData` authSafe returns the
external-recipient-key diagnostic.  DCT decoding is staged/cancellable through
the vendored jpeg-decoder; render scratch buffers are pooled.  Verification:
content 868 lib + 2/10/4/5/4 integration, ps-jit 70 eval + 20 fuzz, render
123 default/124 `freetype-text` + 12 DCT, freetype 8, layout 128, write 299,
js 13/28 qjs, xfa 145, cli 77 + integration, web 71/72 xfa+js-qjs, engine 5,
perf-lint strict 0, sdk-consistency OK, tsc strict OK.

Wave 4 (2026-12-26): shaping now splits mixed LTR/RTL show strings into bidi
runs, shapes vertical complex/reordered scripts, applies vertical
`vpal`/`vkrn` metrics and clamps offsets while keeping PDF `/W2` advances and
logical extraction.  PubSec decrypts PFX `envelopedData` authSafe with an
external recipient key (RSA PKCS#1/OAEP, ECDH P-256/P-384, AES/3DES/RC2/RC4
content ciphers, MAC checks; CLI `--pubsec-recipient-key[-password]`,
`TORCULAR_PUBSEC_RECIPIENT_KEY_PASSWORD`, engine `OpenOptions` fields) and
unwraps RSA-KEM/KDF2/KDF3, `id-alg-CMSRC2wrap` and one-pass ECMQV/MQV
recipients.  XFA gained a bounded Rust FormCalc interpreter (field paths,
arithmetic/comparison/logic, `if/then/else`, `rawValue` assignment),
explicit validate/click/mouse-enter/mouse-exit/change triggers, `resetData`
template-default restoration, per-instance repeated-field SOM updates and web
trigger APIs; script-updated controls/repeated instances are painted through
layout updates.  AcroForm JS now executes catalog `/OpenAction` and `/AA`
events plus page `/AA` open/close, exposes rich-text event/field properties,
`app`/`doc` bulk helpers, `getArray`/button helpers and `AFDate_*`/
`AFParseDateEx`, with explicit wasm `runOpenAction`/`runDocumentAction`/
`runPageAction` and pending form-state updates.  Renderer large layer regions
always crop to exact device bounds (no >=90% full-canvas fallback), pooled
scratch masks/vectors cover clip/stroke/glyph/stencil paths, and large
soft-mask/clip/tinted-image/nested/knockout cases have full-canvas pixel
parity tests.  Verification: content 883 lib + 2/10/4/5/4 integration, render
129 default/130 `freetype-text` + 12 DCT, js 16/37 qjs, xfa 156, cli 77 +
integration (8 PubSec), web 76 xfa+js-qjs, engine 5, perf-lint strict 0.
CI test job was repaired: apt X11/xkbcommon dev libs, link tests outside the
4G limiter, `--exclude torcular-cli` default-feature workspace tests plus a
separate CLI run, and Python/refs prepared before tests; the native Windows job passed the
CJK fallback fix (`origin` candidate markers for PingFang/Songti/Heiti/
Hiragino/Kaiti).  macOS is now explicitly unsupported and has no CI job.

Wave 5 (2026-12-26): JIT now has optional host imports for compiled
PostScript: `env.__torcular_ps_image_decode(scratch, dict_word, out_ptr)`
lets hosts decode runtime/unbaked image dictionaries through a
VM-compatible decoder (returns `[image_id, matrix[6]]`, 28 bytes), and
`env.__torcular_ps_file_op(scratch, op, a, b, out_ptr, out_cap)` implements
sandboxed PostScript file operators against the VM `FileTable` (including
save/restore file state and bounded error codes); the 7-math-import ABI
stays unchanged when unused, optional imports shift helper indices
coherently, and `CompileOptions::with_host_image_decode` /
`with_host_file_table` gate them (examples in `ps-jit-host.mjs` and web).
VM colour/group metadata now carries ICC profiles, intent/BPC, group
profiles, shading source ink samples, image ICC profiles and soft-mask
metadata (protocol **PSVC v22 / PSPS v19 / PSPC v21**, IR/host opcodes
148–152 `setfillprofile`, `setstrokeprofile`, `setrenderintent`,
`setblackpoint`, `begingroupmeta`, host registers extended to 60); PDF lowering
supports ICCBased/DeviceN CMYK groups, CMYK shadings and soft masks, nested
CMYK groups and ICC fill/image/shading parity, with non-DeviceCMYK marks using
the documented normal-group fallback.  XFA scripting now writes script/UI field
updates back into `/XFA` datasets and template defaults (including repeated
`[n]` siblings and XFDF packets), adds FormCalc aggregates/string/date/time
builtins and indexed/wildcard references, explicit trigger APIs and CLI
`torcular xfa --run-load|--trigger|--update --out`, plus web
`xfa_write_updates`/`xfa_run_load_scripts_and_write`/
`xfa_run_trigger_and_write`.  AcroForm JS adds `/AA /DP`, doc/page metadata,
recorded non-executed side effects, rich-text/widget properties, calculate →
validate → format chains with rollback, utility/color helpers and provider
error classification.  Verification: content 894 lib + integration, ps-jit
78 eval + 22 fuzz + 3 host unit, render 130 + 12 DCT, js 18/42 qjs, xfa 168,
write 300, cli 77 + integration, web 79/86 xfa+js-qjs, engine 5, perf-lint
strict 0, sdk-consistency OK (166/157), tsc strict OK.  wasm bundle rebuilt
(15 MiB), page 175 worker cold visible 34.7 ms (display 19.8/raster 10.6),
scanned page 2 88.3 ms (raster 80.0).

Wave 6 (2026-12-26): JIT runtime image lowering now handles mixed
dict/scalar alternatives with VM parity (Type 4 non-dict no-op, PostScript
type errors for other image types; typed runtime numeric/bool values stay
non-dict operands, while unbounded dict operands still reject or use the
host decoder), bounded dynamic `for` / state-changing `repeat`/`loop`/
`forall` bodies (including early no-emission iterations and post-loop
fixed-mode dispatch), finite `Choice` image fields expanded into concrete
dictionaries with hash dispatch (256-variant cap), and host-decoded image
sites inside procedures with image+file helper-index shifting and
save/restore, sequential-id and queue-capacity parity.  AcroForm JS action
results now carry typed `FieldMutation`/`WidgetMutation` edits (`mutations`
JS array, `ChoiceItem`, `FaceText`) and `torcular-write` exposes
`apply_field_mutation`/`apply_field_mutations`/`write_with_form_state`;
web queues mutations from field/document/page actions and
calculate→validate→format chains into pending form state, applying them to
`form_fields`/`collected_form_fields`/XFDF/save while rolling back rejected
validate mutations and preserving read-only guards.  Writeback covers
rich-text `/RV`+derived `/V`, choice `/Opt`/`/I`/`/V` including multi-select,
checkbox/radio exports `/V`+`/AS` (fallback when a widget lacks `/AP`
states), widget `/MK` CA/RC/AC, C/BG/BC, button captions/icons and
push-button appearance regeneration, and flags/readOnly/required/maxLen/Q/DV/
DA, in both incremental and full saves with appearance baking.  Verification:
content 894 lib + integration, ps-jit 86 eval + 25 fuzz, js 21/46 qjs, web
84/91 xfa+js-qjs, write 307 (1 ignored), cli 77 + integration, engine 5,
perf-lint strict 0, sdk-consistency OK (166/157), tsc strict OK; wasm release
bundle rebuilt (15 MiB).

Wave 7 (2026-12-26): PDF Form XObject and Type3 CharProc lowering now uses
bounded per-invocation LRU frame caches (64 form / 256 Type3 keys;
object/effective-resource/soft-mask/depth/context keys with dependency-gated
variants, conservative CTM-anchored pattern/shading/soft-mask splitting);
repeated lowering of 400 forms dropped 127.8ms→9.2ms with 93% smaller encoded
content and 4000 Type3 glyphs 1069ms→93ms with 90% smaller content.
Metadata-free ICC transforms gained `icc_cache`: exact Gray 256 tables,
Matrix/TRC linearization/matrix sharing, allocation-free CLUT evaluation and
4096-slot lock-free exact memo caches for 8-bit RGB/CMYK LUTs (1M repeated RGB
LUT 415ms→5.88ms, Matrix/TRC 112→27ms, Gray 73→1.5ms; float paths bypass).
The vendored `jpeg-decoder` now offers `DecodeScale` {1/1,1/2,1/4,1/8} and
`scale_to_fit`, wired into capped/staged DCT decode in the renderer
(4000×3000 4:2:0 photo: cap=1024 drops RGBA transient 48MB uncapped / 12MB
before to 3MB, 21.6ms vs 26.5ms; full-resolution pixels unchanged).
XFA FormCalc adds finance/date-time/clock host builtins, explicit HTTP policy
hook (default rejects, no network I/O), and per-instance repeated
template-script expansion/writeback.  AcroForm adds `event.richValue` setter
tracking, embedded icon artwork (`/MK /I|/RI|/IX` + appearance regeneration),
and widget rect/rotation edits with rollback/read-only guards.  Native
`layout detect --analysis-out` exports the portable translation
`LayoutAnalysis` (y flip/clamp/order/confidence, DocLayoutV4 label mappings)
and `translate-dual --analysis` accepts detector JSON directly; `tools/
t7-manifest.{sh,mjs}` adds the canonical wasm32 RGBA hash manifest gate.
Verification: vendor jpeg-decoder 9 unit + 8 integration + 2 doc; content 904
lib + integration; ps-jit 86 eval + 25 fuzz; render 133 lib (134
`freetype-text`) + 17 dct_stage; display 56; xfa 174; js 23/50 qjs; write 313
(1 ignored); web 89/97 `xfa,js-qjs`; cli 109 tests; layout 100; engine 5;
workspace check all-targets; perf-lint strict 0; sdk-consistency OK (166/157);
tsc strict OK; wasm release bundle rebuilt (16 MiB); T7 manifest generate/check
verified; `layout detect --analysis-out` → `translate-dual --analysis` smoke
on `tricky.pdf` translated 2/2 paragraphs.

Wave 8 (2026-12-26): JIT bounded stack-shape analysis (16 shapes/512 depth)
preserves per-shape stacks across unequal-depth branches, merges shared
dict/arena state, handles empty/non-empty image operands and
`clear`/`pop`/`repeat`; runtime image fields add finite booleans/tracked
integers, bounded bitwise `and`/power-of-two modulo (<=64), nested `Choice`
containers/string-index bytes and `-0.0`-preserving matrix variants (ps-jit 91
eval + 27 fuzz).  XFA adds bounded `Eval`/`Parse`, URL/HTML/XML plus
Base64/Hex `Encode`/`Decode`, `UnitType`/`UnitValue`, deterministic v4 `Uuid`,
`var`/`for`/`while`/`break`/`continue`/`elseif` (xfa 178).  AcroForm
regenerates checkbox/radio per-state `/AP /N` streams on geometry/rotation
edits, embeds CMYK JPEG and 16-bit/Adam7 PNG artwork, and records
`buttonImportIcon` as an explicit unsupported effect (js 23/51 qjs, write 318
(1 ignored), web 89/98 `xfa,js-qjs`).  PubSec gains P-521 ECDH recipients
(PKCS#8/SEC1 keys, SPKI match, OpenSSL CMS fixture) and lazy text scans:
`LazyDocument::open_file_with_pubsec_key` + engine shared unlock helper after
a transient full-file key unwrap (content 905, engine 6, CLI pubsec 8).
`crates/torcular-web/examples/layout-ort-web.mjs` provides the injectable
ORT-Web layout channel with 800×800 BGR preprocessing and `LayoutAnalysis`
decoding (3 Node tests, plus a Node run with onnxruntime-web 1.31.1 on
`doclayoutv3.onnx` returning the tricky.pdf region within ~0.1pt of native); `tools/doclaynet-coverage.py` gains direct-mode
fallback; T7 tooling hardens malformed manifests and `--bindings=DIR`.  CI now
checks layout-head feature/release build, vendored JPEG tests, JS/XFA/layout
feature tests, wasm core and ORT-Web helper tests.  Verification: content 905
lib; ps-jit 91+27; render 133; display 56; xfa 178; js 23/51; write 318 (1
ignored); web 89/98; syntax 56; engine 6; layout 100/128 feature; CLI 110;
workspace check all-targets; perf-lint strict 0; sdk-consistency OK (166/158);
tsc strict OK; wasm release 16 MiB rebuilt/deployed; T7 manifest regenerated;
release CLI with layout-head ran `doclayoutv3.onnx` on `tricky.pdf`.

Wave 9 (2026-12-26): PubSec CMS adds KEKRecipientInfo (AES-128/192/256
wrap/wrap-pad, CMS3DESwrap, CMSRC2wrap) and PasswordRecipientInfo (PBKDF2
SHA-1/224/256/384/512 with bounded iterations/salt/keyLength and RFC 3211
id-alg-PWRI-KEK double-CBC), with engine `OpenOptions.pubsec_recipient_kek` /
`pubsec_recipient_password` and CLI `--pubsec-recipient-kek` /
`--pubsec-recipient-kek-id` (hex) / `--pubsec-recipient-password`; fixtures include OpenSSL-generated CMS and
encrypted PDFs (content 910, engine 7, CLI pubsec 11).  XFA adds host timezone
offset hooks with localized Date/Time rollover and bounded foreach/return/exit
(xfa 180).  XFA FormCalc adds user-defined functions with parameters, hoisting
(call-before-definition/mutual recursion), cross-event script sharing (including separate trigger runs),
`do ... end` block statements, recursion bounds and job state writes (xfa
182).  AcroForm JS expands document/page-label/page-rotation/page-box/page-word/field-page/field-rect/field-flags/field-doc/field-userName/field-submitName/field-lineWidth/field-borderStyle/field-colors/widget-colors/widget-border-style/widget-initial-rotation/button-initial-captions/button-initial-icons/setAction-writeback/getAction-deleteAction/getPageBoxes/exportAsXFDFStr/exportAsFDFStr/setPageBoxes/deletePages/movePage/newPage/extract-insert-replace-effects/getPrintParams/doc-info-writeback/file-effect-apis/data-object-effect-apis/field-kind-predicates/OCG/app/field/widget APIs,
persists per-widget annotation `/F` flags independently of field-level
flags, exposes `/BS`/`/Border` width/style/dash/radii in annotation data, and queues OCG visibility changes into `/OCProperties` (including OCG
`/Usage /View /ViewState`) through the mutation queue (`WidgetInfo.annotationFlags` in the SDK;
content 910, js 57 qjs, write 320, web 100)
(js 25/56 qjs, write 319 + 1 ignored, web 90/100 `xfa,js-qjs`).  TeX formula
rendering helper hardens kpathsea paranoid file modes and shell escape
environment.  Verification: engine/CLI/content/JS/write/web/XFA suites as
above, tsc strict OK, perf-lint strict 0, sdk-consistency OK (166/158), wasm
release bundle rebuilt (16 MiB).

Open: JIT still rejects image dictionaries whose fields derive from truly
unbounded runtime operands or opaque `Unknown` dictionaries (host-decoder
fallback only), bounded stack-shape analysis beyond 16 shapes/512 depth,
non-power-of-two PostScript modulo / arbitrary runtime arithmetic, and
runtime `define_font` changes; PDF Form XObject and Type3
CharProc frames now reuse bounded per-invocation caches (64 form / 256 Type3
keys, dependency-gated variants; measured ~14x/~11.5x lower time and ~93%/~90%
smaller encoded content), but caches are not shared across pages/documents and
CTM-anchored patterns/shadings/soft masks still need separate variants;
progressive/multi-scan DCT still retains full-resolution i16 coefficient planes
until EOI and caps below the 1/8 scale fall back to 1/8 plus box downsample
(lossless JPEG scaling is rejected); ICC LUT misses (unique photo colours) and
float/CMYK-group links bypass the 8-bit memo cache; wasm worker cross-thread
cancellation remains host/UI work; remaining AcroForm gaps (buttonImportIcon still does not import/replace
file-path imports and 16-bit/high-bit-depth lossless JPEG artwork now embeds as 16-bit Flate images, complete
Acrobat UI scripting API, Boa fallback) and exotic XFA FormCalc
functions/timezone rendering (`Eval`/`Parse`/`Encode`/`Decode`/`percent-format`/`Unit*`/`JSON`/
`Uuid` and bounded loops are now closed; remaining UTC-only timezone,
`do`, cross-script function definitions, transient unsupported
encodings; rendering still intentionally does not execute scripts implicitly);
non-DeviceCMYK marks in CMYK groups intentionally fall back to the normal
group path; translation TeX engine/CDM gating and ORT-Web wasm / release
sidecar channel; broader Ghostscript differential/fuzz coverage (the expanded
suite has 1 documented ignored reference discrepancy, string save/restore; dictionary `maxlength`
capacity, `store` operand order, negative-half `round` and `exit` inside
`for`/`forall` now match Ghostscript, with additional `count`/`clear`/`mark`/
array/dictionary capacity, bitwise `and`/`or`/`not`/`bitshift`, `cvr`,
hex/octal string literals, nested array/dictionary values and nested `store`
cases plus randomized negative half-integer `round` expressions) and the pre-existing Adobe PubSec encryption gate (P-192/P-224/P-256/P-384/P-521 ECDH/ECMQV plus AES-GCM/CCM and
KEKRecipientInfo/PasswordRecipientInfo are now supported; non-NIST curves, OtherRecipientInfo kinds and other KARI
schemes reject with explicit diagnostics; PBKDF2 salt only `specified`; content 919 / pubsec 47).  AcroForm remaining gaps include
page-word quads being word-level axis-aligned boxes and no Boa fallback.

Next: close remaining engine gaps in the order above; resolve/document the
encryption gate failures.
