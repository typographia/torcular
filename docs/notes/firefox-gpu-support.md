# Firefox GPU support for the PDF reader (Firefox 160)

> Checked against `~/src.firefox/firefox` (160.0, release mozconfig) and the installed
> Firefox 160.0 snap on this Linux host (2026-12-22).

## Findings

- **WebGPU is off by default on Linux release builds.** `dom.webgpu.enabled` in
  `modules/libpref/init/StaticPrefList.yaml` defaults to `true` only on Windows and
  Apple-Silicon macOS; everywhere else it is `@IS_EARLY_BETA_OR_EARLIER@`.  The release
  build sets `--enable-release` / `--enable-update-channel=release`, so the pref resolves
  to `false` on Linux.  A headless probe confirmed `typeof navigator.gpu === "undefined"`
  on the installed Firefox 160.0 Linux release.
- **WebGPU works when the pref is enabled** (`dom.webgpu.enabled=true`): the same probe
  returns `navigator.gpu === "object"` and `OffscreenCanvas.getContext("webgpu") !== null`.
  Firefox implements WebGPU on wgpu-core (Vulkan on Linux, Metal on macOS, D3D12 on
  Windows) and exposes it to dedicated workers (`WorkerNavigator includes NavigatorGPU`)
  and `OffscreenCanvas` (`dom/webgpu/CanvasContext.cpp`).  Thus a custom Firefox build or
  a user pref can turn it on, but it is not the Linux-release baseline.
- **WebGL2 is the release baseline on every target.** `webgl.enable-webgl2` defaults to
  `true`; the Linux Release probe reports `WebGL2=true`, `OffscreenCanvas.webgl2=true`,
  `MAX_TEXTURE_SIZE=16384`, and `EXT_color_buffer_float`,
  `OES_texture_float_linear`, `EXT_texture_filter_anisotropic`, etc.  `OffscreenCanvas` is
  available in dedicated workers.
- **WebGPU default limits (wgpu `Limits::default` used by Firefox)** are the WebGPU
  baseline: max 2D texture / render attachment **8192**, 8 storage buffers per shader
  stage (including vertex and fragment), 128 MiB storage buffer binding, 256 MiB buffer,
  64 KiB uniform binding, 16 vertex attributes.  WebGL2 instead has 16384-px textures,
  no storage buffers, and no compute; float RGBA32F textures are still `texelFetch`-able
  (with `EXT_color_buffer_float` for rendering).
- Firefox source files for future work: `modules/libpref/init/StaticPrefList.yaml`
  (`dom.webgpu.enabled`, `webgl.enable-webgl2`), `dom/webgpu/Instance.cpp`
  (`GPU::PrefEnabled`, worker support), `dom/webgpu/CanvasContext.cpp` (WebGPU canvas /
  OffscreenCanvas present via shared texture when `dom.webgpu.allow-present-without-readback`
  and Linux GBM dmabuf are available), `dom/webidl/WorkerNavigator.webidl`,
  `gfx/wgpu_bindings/src/client.rs` (`wgpu_client_fill_default_limits`),
  `third_party/rust/wgpu-types/src/limits.rs`.

## Decision for the GPU prototype

- Keep the CPU/wasm rasteriser as the canonical renderer and use WebGL2 as the GPU
  baseline that ships on stock Linux Firefox Release.  WebGPU is an opt-in acceleration
  path (Windows/macOS-arm64 stock Firefox, Firefox Nightly/early beta, or a pref-enabled
  custom build), never a hard requirement.
- Design GPU prototype data paths to fit **both** environments: render tiles no larger
  than 8192 px, prefer textures + vertex buffers over storage buffers/compute, and avoid
  features outside WebGPU default limits.  Such a prototype can run on WebGPU where
  available and map to WebGL2 (wgpu's GLES backend or a GLSL port) on stock Firefox.
- Windfoil's original WGSL uses storage buffers for the curve and row tables.  A
  prototype port stores the same tables in `RGBA32Float` / `RGBA32Uint` textures loaded
  with `textureLoad` and passes instances via vertex attributes, so it has no
  storage-buffer dependency and stays within the 8192-px WebGPU limit.
