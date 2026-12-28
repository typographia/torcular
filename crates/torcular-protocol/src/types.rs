use serde::{Deserialize, Serialize};

/// Bumped when a change is not backward compatible.
pub const PROTOCOL_VERSION: u32 = 1;

/// Every message crosses the boundary in an envelope so a transport can route
/// and cancel jobs without understanding the payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Envelope {
    pub protocol: u32,
    pub job_id: String,
    pub message: Message,
}

/// The payload variants.  Adding a capability is adding a variant, never
/// changing an existing one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", content = "payload", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub enum Message {
    Hello(Hello),
    Capabilities(Capabilities),
    Analyze(AnalyzeRequest),
    Result(AnalyzeResult),
    Cancel,
    Error(ProtocolError),
}

/// First message on a channel; the service answers with [`Message::Capabilities`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Hello {
    pub protocol: u32,
    pub client: String,
    #[serde(default)]
    pub features: Vec<String>,
}

/// What the service can do right now.  The host reads this before sending work
/// and degrades to the engine heuristic when a task is missing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Capabilities {
    pub protocol: u32,
    pub service: String,
    #[serde(default)]
    pub backends: Vec<String>,
    #[serde(default)]
    pub stages: Vec<Stage>,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub max_pixels: u32,
    #[serde(default)]
    pub models: Vec<ModelInfo>,
}

/// One loaded model, pinned so both sides agree on preprocessing and labels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct ModelInfo {
    pub id: String,
    pub sha256: String,
    pub task: Stage,
    pub input: ModelInput,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct ModelInput {
    pub width: u32,
    pub height: u32,
    pub color: ColorOrder,
    pub normalize: Normalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub enum ColorOrder {
    Rgb,
    Bgr,
    Gray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub enum Normalize {
    None,
    Div255,
    MeanStd,
}

/// A pipeline stage a request may ask for and a service may advertise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub enum Stage {
    Layout,
    Det,
    Cls,
    Rec,
    Table,
    Formula,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct AnalyzeRequest {
    pub raster: PageRaster,
    /// Empty means "everything the service advertises".
    #[serde(default)]
    pub stages: Vec<Stage>,
    #[serde(default)]
    pub languages: Vec<String>,
}

/// A rendered page (or crop) plus the geometry needed to map results back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct PageRaster {
    pub page: u32,
    pub width: u32,
    pub height: u32,
    pub dpi: f64,
    pub geometry: PageGeometry,
    /// Cache key: page content hash plus the raster parameters.
    pub content_hash: String,
    pub image: BlobRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<Crop>,
}

/// Page size in PDF points and the affine from raster pixels to user space.
///
/// `to_user` maps *display points* (top-left origin, `/Rotate` already applied)
/// to user points: `ux = a*x + b*y + e`, `uy = c*x + d*y + f`.  The host fills
/// it from the engine's `display_to_user_coefficients`; the service ignores it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct PageGeometry {
    pub page_width_pt: f64,
    pub page_height_pt: f64,
    pub to_user: [f64; 6],
}

/// Pixel-space crop of the page raster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Reference into the frame's binary side buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct BlobRef {
    pub index: u32,
    pub offset: u64,
    pub length: u64,
    pub codec: Codec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub enum Codec {
    RawRgba8,
    Png,
    Webp,
    Deflate,
}

/// Result in raster pixels, top-left origin.  Never in PDF points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct AnalyzeResult {
    pub producer: String,
    pub page: u32,
    /// Echo of the request raster size; a mismatch must reject the page.
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub regions: Vec<Region>,
    #[serde(default)]
    pub tables: Vec<Table>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Region {
    pub label: String,
    pub bbox: BBox,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(default)]
    pub lines: Vec<Line>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Line {
    pub bbox: BBox,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    /// Four `(x, y)` pairs for a rotated quad; optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poly: Option<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Table {
    pub bbox: BBox,
    #[serde(default)]
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct Cell {
    pub bbox: BBox,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    #[serde(default = "one")]
    pub row_span: u32,
    #[serde(default = "one")]
    pub col_span: u32,
    #[serde(default)]
    pub header: bool,
}

fn one() -> u32 {
    1
}

/// Upper-left and lower-right corners in raster pixels: `[x0, y0, x1, y1]`.
pub type BBox = [f64; 4];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub struct ProtocolError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(default)]
    pub retryable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(
    feature = "ts",
    ts(export, export_to = "../../torcular-web/sdk/contracts/")
)]
pub enum ErrorCode {
    BadRequest,
    Unsupported,
    ModelMissing,
    BackendUnavailable,
    Timeout,
    Cancelled,
    Internal,
}
