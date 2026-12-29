import { createWebGL2Backend } from './webgl2-backend.mjs';
// Standalone pure-wasm PP-DocLayoutV4 client.  No external JS inference
// runtime is required: hosts load one model blob and exchange one JSON request
// and one JSON response per call, matching the rvllm request shape.
//
// Browser: run this module inside a Worker and pass a message bus that calls
//   const client = await createLayoutEngine({ wasmSimdUrl, wasmUrl, modelUrl });
// WebGL2 is used automatically when available (pass `webgl2: false` to force
// the CPU/WASM path); see `client.webgl2` / `client.accelerator`.
//   const result = await client.analyze({ rgba, width, height, page, dpi });
// Node: pass bytes directly (readFileSync) or pass paths/URLs.

const DEFAULT_INPUT_SIZE = 800;

async function loadBytes(source) {
  if (source instanceof Uint8Array) return source;
  if (source instanceof ArrayBuffer) return new Uint8Array(source);
  if (ArrayBuffer.isView(source)) {
    return new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
  }
  if (typeof source !== 'string') {
    throw new Error('expected bytes, ArrayBuffer, or a path/URL');
  }
  const isNode = typeof process !== 'undefined' && process.versions?.node;
  if (isNode && !/^(https?:|data:)/.test(source)) {
    const { readFile } = await import('node:fs/promises');
    const data = await readFile(source);
    return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  }
  const response = await fetch(source);
  if (!response.ok) throw new Error(`fetch ${source}: HTTP ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

async function instantiate(source, imports) {
  if (source instanceof WebAssembly.Instance) return source;
  if (source instanceof WebAssembly.Module) return WebAssembly.instantiate(source, imports);
  if (source && typeof source === 'object' && source.exports) return source;
  const bytes = source instanceof Uint8Array ? source : await loadBytes(source);
  const module = await WebAssembly.compile(bytes);
  return WebAssembly.instantiate(module, imports);
}

const SIMD_PROBE = new Uint8Array([
  0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0,
  10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11,
]);

function hasWasmSimd() {
  try {
    return WebAssembly.validate(SIMD_PROBE);
  } catch {
    return false;
  }
}

class WasmLayoutClient {
  constructor(instance, exports, memory, capabilities, backend) {
    this.instance = instance;
    this.exports = exports;
    this.memory = memory;
    this.capabilities = capabilities;
    this.backend = backend;
    this.freed = false;
  }

  #view() {
    return new Uint8Array(this.memory.buffer);
  }

  #withBuffer(bytes, fn) {
    const length = bytes.byteLength;
    const pointer = this.exports.tl_layout_alloc(length);
    if (!pointer) throw new Error('layout wasm allocation failed');
    try {
      this.#view().set(bytes, pointer);
      return fn(pointer, length);
    } finally {
      this.exports.tl_layout_free(pointer, length);
    }
  }

  #errorText() {
    const pointer = this.exports.tl_layout_error_ptr();
    const length = this.exports.tl_layout_error_len();
    if (!pointer || !length) return 'layout wasm request failed';
    return new TextDecoder().decode(this.#view().slice(pointer, pointer + length));
  }

  #readOutput() {
    const pointer = this.exports.tl_layout_output_ptr();
    const length = this.exports.tl_layout_output_len();
    if (!pointer || !length) return new Uint8Array();
    return this.#view().slice(pointer, pointer + length);
  }

  async request(requestJson, blob = null) {
    if (this.freed) throw new Error('layout client is freed');
    let jsonText;
    let imageBytes = null;
    if (typeof requestJson === 'string') {
      jsonText = requestJson;
    } else if (requestJson && typeof requestJson === 'object') {
      if (requestJson.image instanceof Uint8Array) {
        imageBytes = requestJson.image;
        const { image, blob: _blob, ...rest } = requestJson;
        const offset = 0;
        const length = imageBytes.byteLength;
        jsonText = JSON.stringify({ ...rest, image: { offset, length, codec: 'raw_rgba8' } });
      } else {
        jsonText = JSON.stringify(requestJson);
      }
    } else {
      throw new Error('request must be JSON or an object');
    }
    if (blob instanceof Uint8Array && (!imageBytes || blob.byteLength >= imageBytes.byteLength)) {
      imageBytes = blob;
    }
    const encoder = new TextEncoder();
    const jsonBytes = encoder.encode(jsonText);
    const jsonPtr = this.exports.tl_layout_alloc(jsonBytes.byteLength);
    const blobBytes = imageBytes ?? new Uint8Array(0);
    const blobPtr = blobBytes.byteLength
      ? this.exports.tl_layout_alloc(blobBytes.byteLength)
      : 0;
    if (!jsonPtr || (blobBytes.byteLength && !blobPtr)) {
      if (jsonPtr) this.exports.tl_layout_free(jsonPtr, jsonBytes.byteLength);
      if (blobPtr) this.exports.tl_layout_free(blobPtr, blobBytes.byteLength);
      throw new Error('layout wasm allocation failed');
    }
    let status;
    try {
      const view = this.#view();
      view.set(jsonBytes, jsonPtr);
      if (blobBytes.byteLength) view.set(blobBytes, blobPtr);
      status = this.exports.tl_layout_request_json(
        jsonPtr,
        jsonBytes.byteLength,
        blobPtr,
        blobBytes.byteLength,
      );
    } finally {
      this.exports.tl_layout_free(jsonPtr, jsonBytes.byteLength);
      if (blobPtr) this.exports.tl_layout_free(blobPtr, blobBytes.byteLength);
    }
    if (status !== 0) throw new Error(this.#errorText());
    return new TextDecoder().decode(this.#readOutput());
  }

  async analyze(request) {
    const response = await this.request(request);
    return JSON.parse(response);
  }

  async capabilitiesRequest() {
    return JSON.parse(await this.request({ op: 'capabilities' }));
  }

  async analyzeFrame(frameBytes) {
    if (this.freed) throw new Error('layout client is freed');
    const bytes = frameBytes instanceof Uint8Array ? frameBytes : new Uint8Array(frameBytes);
    const pointer = this.exports.tl_layout_alloc(bytes.byteLength);
    if (!pointer) throw new Error('layout wasm allocation failed');
    let status;
    try {
      this.#view().set(bytes, pointer);
      status = this.exports.tl_layout_analyze_frame(pointer, bytes.byteLength);
    } finally {
      this.exports.tl_layout_free(pointer, bytes.byteLength);
    }
    if (status !== 0) throw new Error(this.#errorText());
    return this.#readOutput();
  }

  /** Browser convenience matching `layout-ort-web.mjs`. */
  async detectPage({ document, page = 1, dpi = 150, labels = null, scoreThreshold = 0.5, inputSize = DEFAULT_INPUT_SIZE } = {}) {
    if (!document) throw new Error('detectPage requires a document');
    const size = document.page_size(page, dpi);
    const width = size[0];
    const height = size[1];
    if (!(width > 0 && height > 0)) throw new Error(`page ${page}: empty raster`);
    const tile = Math.max(width, height);
    if (tile > 4096) throw new Error(`page ${page}: ${width}x${height} exceeds 4096px tile limit`);
    const rgba = document.render_tile(page, dpi, 0, 0, tile);
    const expected = width * height * 4;
    if (rgba.length !== expected) {
      throw new Error(`page ${page}: render_tile returned ${rgba.length}, expected ${expected}`);
    }
    const analysis = await this.analyze({
      op: 'analyze',
      page,
      width,
      height,
      dpi,
      score_threshold: scoreThreshold,
      input_size: inputSize,
      image: rgba,
    });
    const scale = dpi / 72;
    const widthPt = width / scale;
    const heightPt = height / scale;
    const names = labels ?? this.capabilities.labels ?? [];
    const regions = analysis.regions.map((region) => {
      const [x0, y0, x1, y1] = region.bbox;
      return {
        label: names[Number(region.label)] ?? region.label,
        bbox: [
          Math.max(0, Math.min(widthPt, x0 / scale)),
          Math.max(0, heightPt - y1 / scale),
          Math.max(0, Math.min(widthPt, x1 / scale)),
          Math.min(heightPt, heightPt - y0 / scale),
        ],
        order: region.order ?? null,
        confidence: region.confidence ?? null,
        lines: [],
      };
    });
    return { page, regions, tables: [], warp: analysis.warp ?? null };
  }

  free() {
    if (this.freed) return;
    this.exports.tl_layout_clear_model();
    if (this.webgl2Backend) this.webgl2Backend.dispose();
    this.freed = true;
  }
}

export const MODEL_INPUT_WIDTH = DEFAULT_INPUT_SIZE;
export const MODEL_INPUT_HEIGHT = DEFAULT_INPUT_SIZE;

export async function createLayoutEngine(options = {}) {
  const {
    wasmBytes = null,
    wasmUrl = null,
    wasmModule = null,
    wasmInstance = null,
    modelBytes = null,
    modelUrl = null,
    backend = 'auto',
  } = options;
  const webgl2 = createWebGL2Backend(options);
  const imports = {
    env: {
      tl_webgl2_available() {
        return webgl2.enabled ? 1 : 0;
      },
      tl_webgl2_slow_transfer() {
        return webgl2.slowTransfer ? 1 : 0;
      },
      tl_webgl2_pin_encoder(inputPtr, tokens, cols) {
        return webgl2.pinEncoderMatrix(inputPtr, tokens, cols);
      },
      tl_webgl2_unpin_encoder(handle) {
        webgl2.unpinEncoderMatrix(handle);
      },
      tl_webgl2_sample_value(paramsPtr) {
        return webgl2.sampleValue(paramsPtr);
      },
      tl_webgl2_self_attention(paramsPtr) {
        return webgl2.selfAttention(paramsPtr);
      },
      tl_webgl2_s2r_closure(adjPtr, n, outPtr) {
        return webgl2.s2rClosure(adjPtr, n, outPtr);
      },
      tl_webgl2_upsample2x(inputHandle, inC, inH, inW, handleOutPtr) {
        return webgl2.upsample2x(inputHandle, inC, inH, inW, handleOutPtr);
      },
      tl_webgl2_read_pinned(handle, outPtr) {
        return webgl2.readPinned(handle, outPtr);
      },
      tl_webgl2_depthwise(
        inputPtr,
        channels,
        inH,
        inW,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        kh,
        kw,
        strideH,
        strideW,
        padH,
        padW,
        dilH,
        dilW,
        outH,
        outW,
        outPtr,
        act,
      ) {
        return webgl2.depthwise(
          inputPtr,
          channels,
          inH,
          inW,
          weightsPtr,
          scalesPtr,
          biasPtr,
          outC,
          kh,
          kw,
          strideH,
          strideW,
          padH,
          padW,
          dilH,
          dilW,
          outH,
          outW,
          outPtr,
          act,
        );
      },
      tl_webgl2_conv1x1(
        inputPtr,
        inC,
        spatial,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        outPtr,
        act,
        inputHandle,
        holdOut,
        handleOutPtr,
      ) {
        return webgl2.conv(
          inputPtr,
          inC,
          spatial,
          weightsPtr,
          scalesPtr,
          biasPtr,
          outC,
          outPtr,
          act,
          inputHandle || 0,
          holdOut || 0,
          handleOutPtr || 0,
        );
      },
      tl_webgl2_conv3x3(
        inputPtr,
        inC,
        inH,
        inW,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        stride,
        outH,
        outW,
        outPtr,
        act,
        inputHandle,
      ) {
        return webgl2.conv3x3(
          inputPtr,
          inC,
          inH,
          inW,
          weightsPtr,
          scalesPtr,
          biasPtr,
          outC,
          stride,
          outH,
          outW,
          outPtr,
          act,
          inputHandle || 0,
        );
      },
      tl_webgl2_convgen(
        inputPtr,
        inC,
        inH,
        inW,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        kh,
        kw,
        strideH,
        strideW,
        padH,
        padW,
        dilH,
        dilW,
        outH,
        outW,
        outPtr,
        act,
      ) {
        return webgl2.convgen(
          inputPtr,
          inC,
          inH,
          inW,
          weightsPtr,
          scalesPtr,
          biasPtr,
          outC,
          kh,
          kw,
          strideH,
          strideW,
          padH,
          padW,
          dilH,
          dilW,
          outH,
          outW,
          outPtr,
          act,
        );
      },
      tl_webgl2_backbone_dw_block(paramsPtr) {
        return webgl2.backboneDwBlock(paramsPtr);
      },
      tl_webgl2_backbone_block(paramsPtr) {
        return webgl2.backboneBlock(paramsPtr);
      },
      tl_webgl2_csp_block(paramsPtr) {
        return webgl2.cspBlock(paramsPtr);
      },
      tl_webgl2_stems(paramsPtr) {
        return webgl2.stems(paramsPtr);
      },
      tl_webgl2_linear_pair(paramsPtr) {
        return webgl2.linearPair(paramsPtr);
      },
      tl_webgl2_backbone_dw_chain(paramsPtr) {
        return webgl2.backboneDwChain(paramsPtr);
      },
      tl_webgl2_conv1x1_pair(
        inputPtr,
        inC,
        spatial,
        w1Ptr,
        s1Ptr,
        b1Ptr,
        midC,
        w2Ptr,
        s2Ptr,
        b2Ptr,
        outC,
        outPtr,
        act1,
        act2,
      ) {
        return webgl2.conv1x1Pair(
          inputPtr,
          inC,
          spatial,
          w1Ptr,
          s1Ptr,
          b1Ptr,
          midC,
          w2Ptr,
          s2Ptr,
          b2Ptr,
          outC,
          outPtr,
          act1,
          act2,
        );
      },
      tl_webgl2_bottleneck(
        inputPtr,
        inC,
        inH,
        inW,
        w3Ptr,
        s3Ptr,
        b3Ptr,
        w1Ptr,
        s1Ptr,
        b1Ptr,
        outC,
        outPtr,
      ) {
        return webgl2.bottleneck(
          inputPtr,
          inC,
          inH,
          inW,
          w3Ptr,
          s3Ptr,
          b3Ptr,
          w1Ptr,
          s1Ptr,
          b1Ptr,
          outC,
          outPtr,
        );
      },
      tl_webgl2_mlp(
        inputPtr,
        tokens,
        fc1w,
        fc1s,
        fc1b,
        fc2w,
        fc2s,
        fc2b,
        inC,
        hidden,
        outC,
        outPtr,
        act,
      ) {
        return webgl2.mlp(
          inputPtr,
          tokens,
          fc1w,
          fc1s,
          fc1b,
          fc2w,
          fc2s,
          fc2b,
          inC,
          hidden,
          outC,
          outPtr,
          act,
        );
      },
      tl_webgl2_linear_direct(
        inputPtr,
        tokens,
        weightsPtr,
        scalesPtr,
        biasPtr,
        rows,
        cols,
        outPtr,
      ) {
        return webgl2.linearDirect(
          inputPtr,
          tokens,
          weightsPtr,
          scalesPtr,
          biasPtr,
          rows,
          cols,
          outPtr,
        );
      },
      tl_webgl2_linear(
        inputPtr,
        tokens,
        weightsPtr,
        scalesPtr,
        biasPtr,
        rows,
        cols,
        outPtr,
      ) {
        return webgl2.linear(
          inputPtr,
          tokens,
          weightsPtr,
          scalesPtr,
          biasPtr,
          rows,
          cols,
          outPtr,
        );
      },
      tl_webgl2_encoder_head(
        inputPtr,
        tokens,
        cols,
        maskPtr,
        encW,
        encS,
        encB,
        encRows,
        lnW,
        lnB,
        eps,
        scW,
        scS,
        scB,
        scRows,
        scoresOutPtr,
        statesHandleOutPtr,
      ) {
        return webgl2.encoderHead(
          inputPtr,
          tokens,
          cols,
          maskPtr,
          encW,
          encS,
          encB,
          encRows,
          lnW,
          lnB,
          eps,
          scW,
          scS,
          scB,
          scRows,
          scoresOutPtr,
          statesHandleOutPtr,
        );
      },
      tl_webgl2_gather_rows(handle, indicesPtr, count, outPtr) {
        return webgl2.gatherRows(handle, indicesPtr, count, outPtr);
      },
      tl_webgl2_reset() {
        webgl2.reset();
      },
    },
  };
  let instance = null;
  if (wasmInstance) {
    instance = wasmInstance;
  } else if (wasmModule) {
    instance = await instantiate(wasmModule, imports);
  } else if (wasmBytes) {
    instance = await instantiate(wasmBytes, imports);
  } else if (wasmUrl) {
    instance = await instantiate(wasmUrl, imports);
  } else {
    throw new Error('createLayoutEngine needs wasmBytes, wasmUrl, or wasmModule');
  }
  const exports = instance.exports;
  const memory = exports.memory;
  if (!memory) throw new Error('layout wasm does not export memory');
  webgl2.setMemory(memory);
  webgl2.setExports(exports);
  const required = [
    'tl_layout_alloc',
    'tl_layout_free',
    'tl_layout_load_model',
    'tl_layout_request_json',
    'tl_layout_output_ptr',
    'tl_layout_output_len',
    'tl_layout_error_ptr',
    'tl_layout_error_len',
    'tl_layout_clear_model',
  ];
  for (const name of required) {
    if (typeof exports[name] !== 'function') {
      throw new Error(`layout wasm is missing export ${name}`);
    }
  }
  const modelSource = modelBytes ?? modelUrl;
  if (!modelSource) throw new Error('createLayoutEngine needs modelBytes or modelUrl');
  const model = await loadBytes(modelSource);
  const ptr = exports.tl_layout_alloc(model.byteLength);
  if (!ptr) throw new Error('layout wasm model allocation failed');
  let status;
  try {
    new Uint8Array(memory.buffer).set(model, ptr);
    status = exports.tl_layout_load_model(ptr, model.byteLength);
  } finally {
    exports.tl_layout_free(ptr, model.byteLength);
  }
  const backendId = exports.tl_layout_backend ? exports.tl_layout_backend() : 1;
  const backendName =
    backendId === 3 ? 'wasm-simd128-relaxed' : backendId === 2 ? 'wasm-simd128' : 'wasm-scalar';
  if (status !== 0) {
    const errPtr = exports.tl_layout_error_ptr();
    const errLen = exports.tl_layout_error_len();
    const message =
      errPtr && errLen
        ? new TextDecoder().decode(new Uint8Array(memory.buffer).slice(errPtr, errPtr + errLen))
        : 'model load failed';
    throw new Error(message);
  }
  const placeholder = new WasmLayoutClient(instance, exports, memory, {}, backendName);
  placeholder.webgl2Backend = webgl2;
  const capabilities = await placeholder.capabilitiesRequest();
  placeholder.capabilities = capabilities;
  placeholder.backend = backend && backend !== 'auto' ? backend : backendName;
  placeholder.webgl2 = webgl2.enabled;
  placeholder.accelerator = placeholder.webgl2 ? 'webgl2' : 'cpu';
  return placeholder;
}

export async function createLayoutEngineAuto(options = {}) {
  const { wasmSimdUrl, wasmSimdBytes, wasmUrl, wasmBytes, ...rest } = options;
  if ((wasmSimdUrl || wasmSimdBytes) && hasWasmSimd()) {
    try {
      return await createLayoutEngine({
        wasmSimdUrl,
        wasmSimdBytes,
        ...('wasmSimdBytes' in options ? { wasmBytes: wasmSimdBytes } : { wasmUrl: wasmSimdUrl }),
        ...rest,
      });
    } catch {
      // fall through to the baseline module
    }
  }
  return createLayoutEngine({ wasmUrl, wasmBytes, ...rest });
}

export { WasmLayoutClient, hasWasmSimd };
