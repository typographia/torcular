use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use torcular_protocol::{
    decode_frame, encode_frame, AnalyzeRequest, AnalyzeResult, Capabilities, ColorOrder, Envelope,
    ErrorCode, Message, ModelInfo, ModelInput, Normalize, ProtocolError, Region, Stage, Table,
    PROTOCOL_VERSION,
};

use crate::model::{LayoutModel, LABELS, MODEL_SIZE};
use crate::post::postprocess;
use crate::preprocess::preprocess_rgba_crop_sized;

struct Runtime {
    model: LayoutModel,
    model_sha256: String,
}

static STATE: Mutex<Option<Runtime>> = Mutex::new(None);
static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static ERROR: Mutex<String> = Mutex::new(String::new());

fn set_error(message: impl Into<String>) {
    if let Ok(mut slot) = ERROR.lock() {
        *slot = message.into();
    }
}

fn set_output(bytes: Vec<u8>) {
    if let Ok(mut slot) = OUTPUT.lock() {
        *slot = bytes;
    }
}

fn backend_name() -> &'static str {
    #[cfg(all(target_arch = "wasm32", target_feature = "relaxed-simd"))]
    {
        "wasm-simd128-relaxed"
    }
    #[cfg(all(
        target_arch = "wasm32",
        target_feature = "simd128",
        not(target_feature = "relaxed-simd")
    ))]
    {
        "wasm-simd128"
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        "wasm-scalar"
    }
}

#[derive(Serialize)]
struct JsonCapabilities {
    protocol: u32,
    service: &'static str,
    backends: Vec<String>,
    stages: Vec<Stage>,
    labels: Vec<String>,
    max_pixels: u32,
    input_width: u32,
    input_height: u32,
    color_order: ColorOrder,
    normalize: Normalize,
    models: Vec<ModelInfo>,
}

fn capabilities_for(model_sha256: Option<&str>) -> JsonCapabilities {
    let models = match model_sha256 {
        Some(sha) => vec![ModelInfo {
            id: "pp-doclayout-v4".to_string(),
            sha256: sha.to_string(),
            task: Stage::Layout,
            input: ModelInput {
                width: MODEL_SIZE as u32,
                height: MODEL_SIZE as u32,
                color: ColorOrder::Bgr,
                normalize: Normalize::Div255,
            },
        }],
        None => Vec::new(),
    };
    JsonCapabilities {
        protocol: PROTOCOL_VERSION,
        service: "torcular-layout-wasm",
        backends: vec![backend_name().to_string()],
        stages: vec![Stage::Layout],
        labels: LABELS.iter().map(|s| (*s).to_string()).collect(),
        max_pixels: 16 * 1024 * 1024,
        input_width: MODEL_SIZE as u32,
        input_height: MODEL_SIZE as u32,
        color_order: ColorOrder::Bgr,
        normalize: Normalize::Div255,
        models,
    }
}

fn capabilities_struct(model_sha256: Option<&str>) -> Capabilities {
    let model = capabilities_for(model_sha256);
    Capabilities {
        protocol: model.protocol,
        service: model.service.to_string(),
        backends: model.backends,
        stages: model.stages,
        languages: Vec::new(),
        labels: model.labels,
        max_pixels: model.max_pixels,
        models: model.models,
    }
}

fn analyze_rgba(
    runtime: &Runtime,
    rgba: &[u8],
    width: u32,
    height: u32,
    crop: Option<(u32, u32, u32, u32)>,
    score_threshold: f32,
    input_size: usize,
) -> Result<(Vec<Region>, [f64; 5]), String> {
    if width == 0 || height == 0 {
        return Err("empty raster".to_string());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| "raster size overflow".to_string())?;
    if rgba.len() < expected {
        return Err(format!(
            "raster has {} bytes, expected at least {expected}",
            rgba.len()
        ));
    }
    let (cx, cy, cw, ch) = crop.unwrap_or((0, 0, width, height));
    if cx.saturating_add(cw) > width || cy.saturating_add(ch) > height || cw == 0 || ch == 0 {
        return Err("crop is outside the raster".to_string());
    }
    if input_size < 160 || input_size > 800 || input_size % 32 != 0 {
        return Err(format!(
            "input_size must be a multiple of 32 in 160..=800, got {input_size}"
        ));
    }
    let input = preprocess_rgba_crop_sized(
        rgba,
        width as usize,
        height as usize,
        cx as usize,
        cy as usize,
        cw as usize,
        ch as usize,
        input_size,
    );
    let forward = runtime.model.forward_model_sized(&input, input_size);
    let detections = postprocess(
        &forward.logits,
        &forward.pred_boxes,
        &forward.relative_order_logits,
        &forward.successor_order_logits,
        cw as usize,
        ch as usize,
        score_threshold,
    );
    let mut regions = Vec::with_capacity(detections.len());
    for d in detections {
        let bbox = d.bbox();
        let x0 = (bbox[0] + cx as f64).clamp(0.0, width as f64);
        let y0 = (bbox[1] + cy as f64).clamp(0.0, height as f64);
        let x1 = (bbox[2] + cx as f64).clamp(0.0, width as f64);
        let y1 = (bbox[3] + cy as f64).clamp(0.0, height as f64);
        regions.push(Region {
            label: d.label.to_string(),
            bbox: [x0, y0, x1, y1],
            order: Some(d.rank as u32),
            confidence: Some(f64::from(d.score)),
            lines: Vec::new(),
            latex: None,
        });
    }
    let warp = forward.warp.map(f64::from);
    Ok((regions, warp))
}

fn analyze_request(
    runtime: &Runtime,
    request: &AnalyzeRequest,
    blob: &[u8],
) -> Result<AnalyzeResult, ProtocolError> {
    let raster = &request.raster;
    if raster.width == 0 || raster.height == 0 {
        return Err(ProtocolError {
            code: ErrorCode::BadRequest,
            message: "empty raster".to_string(),
            retryable: false,
        });
    }
    if raster.image.codec != torcular_protocol::Codec::RawRgba8 {
        return Err(ProtocolError {
            code: ErrorCode::Unsupported,
            message: "only raw_rgba8 blobs are supported by the wasm layout backend".to_string(),
            retryable: false,
        });
    }
    let offset = raster.image.offset as usize;
    let length = raster.image.length as usize;
    if offset.saturating_add(length) > blob.len() {
        return Err(ProtocolError {
            code: ErrorCode::BadRequest,
            message: "image blob reference is out of bounds".to_string(),
            retryable: false,
        });
    }
    let crop = raster.crop.map(|c| (c.x, c.y, c.width, c.height));
    let (regions, _) = analyze_rgba(
        runtime,
        &blob[offset..offset + length],
        raster.width,
        raster.height,
        crop,
        0.5,
        MODEL_SIZE,
    )
    .map_err(|message| ProtocolError {
        code: ErrorCode::BadRequest,
        message,
        retryable: false,
    })?;
    Ok(AnalyzeResult {
        producer: "torcular-layout-wasm".to_string(),
        page: raster.page,
        width: raster.width,
        height: raster.height,
        regions,
        tables: Vec::<Table>::new(),
    })
}

fn run_frame(frame: &[u8]) -> Result<Vec<u8>, String> {
    let (envelope, blob) = decode_frame(frame).map_err(|error| error.to_string())?;
    if envelope.protocol != PROTOCOL_VERSION {
        return Err(format!(
            "unsupported protocol version {}",
            envelope.protocol
        ));
    }
    let response = match envelope.message {
        Message::Hello(_) => {
            let guard = STATE
                .lock()
                .map_err(|_| "runtime lock poisoned".to_string())?;
            let sha = guard.as_ref().map(|rt| rt.model_sha256.as_str());
            Message::Capabilities(capabilities_struct(sha))
        }
        Message::Cancel => Message::Error(ProtocolError {
            code: ErrorCode::Cancelled,
            message: "synchronous wasm inference has no pending job to cancel".to_string(),
            retryable: false,
        }),
        Message::Analyze(request) => {
            let guard = STATE
                .lock()
                .map_err(|_| "runtime lock poisoned".to_string())?;
            match guard.as_ref() {
                Some(runtime) => match analyze_request(runtime, &request, &blob) {
                    Ok(result) => Message::Result(result),
                    Err(error) => Message::Error(error),
                },
                None => Message::Error(ProtocolError {
                    code: ErrorCode::ModelMissing,
                    message: "layout model is not loaded".to_string(),
                    retryable: false,
                }),
            }
        }
        Message::Capabilities(_) | Message::Result(_) | Message::Error(_) => {
            Message::Error(ProtocolError {
                code: ErrorCode::BadRequest,
                message: "unexpected message direction for a request".to_string(),
                retryable: false,
            })
        }
    };
    let envelope = Envelope {
        protocol: PROTOCOL_VERSION,
        job_id: envelope.job_id,
        message: response,
    };
    encode_frame(&envelope, &[]).map_err(|error| error.to_string())
}

#[derive(Deserialize)]
struct JsonRequest {
    #[serde(default)]
    op: String,
    #[serde(default)]
    page: u32,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default = "default_threshold")]
    score_threshold: f32,
    #[serde(default)]
    image: Option<JsonImageRef>,
    #[serde(default)]
    crop: Option<[u32; 4]>,
    #[serde(default)]
    input_size: Option<u32>,
}

fn default_threshold() -> f32 {
    0.5
}

#[derive(Deserialize)]
struct JsonImageRef {
    #[serde(default)]
    offset: u64,
    #[serde(default)]
    length: u64,
    #[serde(default)]
    codec: Option<String>,
}

fn run_json_request(json_bytes: &[u8], blob: &[u8]) -> Result<Vec<u8>, String> {
    let request: JsonRequest =
        serde_json::from_slice(json_bytes).map_err(|e| format!("bad JSON request: {e}"))?;
    let op = if request.op.is_empty() {
        "analyze"
    } else {
        request.op.as_str()
    };
    match op {
        "capabilities" | "hello" | "health" => {
            let guard = STATE
                .lock()
                .map_err(|_| "runtime lock poisoned".to_string())?;
            let sha = guard.as_ref().map(|rt| rt.model_sha256.as_str());
            serde_json::to_vec(&capabilities_for(sha)).map_err(|e| e.to_string())
        }
        "analyze" => {
            let guard = STATE
                .lock()
                .map_err(|_| "runtime lock poisoned".to_string())?;
            let runtime = guard
                .as_ref()
                .ok_or_else(|| "layout model is not loaded".to_string())?;
            let image = request
                .image
                .as_ref()
                .ok_or_else(|| "analyze JSON requires image {offset,length}".to_string())?;
            if let Some(codec) = &image.codec {
                if codec != "raw_rgba8" {
                    return Err(format!("unsupported image codec {codec}"));
                }
            }
            if request.width == 0 || request.height == 0 {
                return Err("analyze JSON requires width and height".to_string());
            }
            let offset = image.offset as usize;
            let length = image.length as usize;
            if offset.saturating_add(length) > blob.len() {
                return Err("image blob reference is out of bounds".to_string());
            }
            let crop = request.crop.map(|c| (c[0], c[1], c[2], c[3]));
            let input_size = request.input_size.map(|v| v as usize).unwrap_or(MODEL_SIZE);
            let (regions, warp) = analyze_rgba(
                runtime,
                &blob[offset..offset + length],
                request.width,
                request.height,
                crop,
                request.score_threshold,
                input_size,
            )?;
            let result = AnalyzeResult {
                producer: "torcular-layout-wasm".to_string(),
                page: request.page,
                width: request.width,
                height: request.height,
                regions,
                tables: Vec::new(),
            };
            let mut value = serde_json::to_value(&result).map_err(|e| e.to_string())?;
            if let serde_json::Value::Object(map) = &mut value {
                map.insert("warp".to_string(), json!(warp));
            }
            serde_json::to_vec(&value).map_err(|e| e.to_string())
        }
        other => Err(format!("unknown layout op {other}")),
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_alloc(len: u32) -> u32 {
    if len == 0 {
        return 0;
    }
    unsafe {
        let layout = std::alloc::Layout::from_size_align_unchecked(len as usize, 1);
        std::alloc::alloc(layout) as u32
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_free(ptr: u32, len: u32) {
    if ptr == 0 || len == 0 {
        return;
    }
    unsafe {
        let layout = std::alloc::Layout::from_size_align_unchecked(len as usize, 1);
        std::alloc::dealloc(ptr as *mut u8, layout);
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_load_model(ptr: u32, len: u32) -> i32 {
    if ptr == 0 || len == 0 {
        set_error("empty model buffer");
        return -1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) }.to_vec();
    let digest = Sha256::digest(&bytes);
    let sha256: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    match LayoutModel::load(bytes) {
        Ok(model) => match STATE.lock() {
            Ok(mut slot) => {
                crate::quant::webgl2_reset();
                *slot = Some(Runtime {
                    model,
                    model_sha256: sha256,
                });
                0
            }
            Err(_) => {
                set_error("runtime lock poisoned");
                -1
            }
        },
        Err(error) => {
            set_error(error);
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_clear_model() {
    crate::quant::webgl2_reset();
    if let Ok(mut slot) = STATE.lock() {
        *slot = None;
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_analyze_frame(ptr: u32, len: u32) -> i32 {
    if ptr == 0 || len == 0 {
        set_error("empty frame");
        return -1;
    }
    let frame = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    match run_frame(frame) {
        Ok(output) => {
            set_output(output);
            0
        }
        Err(error) => {
            set_error(error);
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_request_json(
    json_ptr: u32,
    json_len: u32,
    blob_ptr: u32,
    blob_len: u32,
) -> i32 {
    if json_ptr == 0 || json_len == 0 {
        set_error("empty JSON request");
        return -1;
    }
    let json = { unsafe { std::slice::from_raw_parts(json_ptr as *const u8, json_len as usize) } };
    let blob = if blob_ptr == 0 || blob_len == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(blob_ptr as *const u8, blob_len as usize) }
    };
    match run_json_request(json, blob) {
        Ok(output) => {
            set_output(output);
            0
        }
        Err(error) => {
            set_error(error);
            -1
        }
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_output_ptr() -> u32 {
    OUTPUT
        .lock()
        .map(|buffer| buffer.as_ptr() as u32)
        .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn tl_layout_output_len() -> u32 {
    OUTPUT.lock().map(|buffer| buffer.len() as u32).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn tl_layout_error_ptr() -> u32 {
    ERROR
        .lock()
        .map(|buffer| buffer.as_ptr() as u32)
        .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn tl_layout_error_len() -> u32 {
    ERROR.lock().map(|buffer| buffer.len() as u32).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn tl_layout_backend() -> u32 {
    if backend_name() == "wasm-simd128-relaxed" {
        3
    } else if backend_name() == "wasm-simd128" {
        2
    } else {
        1
    }
}

#[no_mangle]
pub extern "C" fn tl_layout_input_size() -> u32 {
    (MODEL_SIZE as u32) | ((MODEL_SIZE as u32) << 16)
}
