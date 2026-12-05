# Kreuzberg OCR 后端详解

> Tesseract / PaddleOCR / EasyOCR 三后端的配置、预处理、性能对比
> See also: [[kreuzberg-pdf-capabilities]], [[kreuzberg-rtdetr-layout]]

## 统一 OCR 配置

```rust
pub struct OcrConfig {
    pub backend: String,           // "tesseract" | "paddle-ocr" | "easyocr"
    pub language: String,          // "eng", "chi_sim", "kor" 等
    pub auto_rotate: bool,         // 自动旋转检测
    pub tesseract_config: Option<TesseractConfig>,
    pub paddle_ocr_config: Option<serde_json::Value>,
    pub quality_thresholds: Option<OcrQualityThresholds>,
    pub pipeline: Option<OcrPipelineConfig>,  // 多后端流水线
}
```

### 统一输出格式

```rust
pub struct OcrElement {
    pub text: String,
    pub geometry: OcrBoundingGeometry,  // 矩形或四边形
    pub confidence: OcrConfidence,      // 检测 + 识别置信度
    pub level: OcrElementLevel,         // Word / Line / Block
    pub page_number: usize,
    pub rotation: Option<OcrRotation>,
}
```

所有后端统一转为 `OcrElement`，上层代码无需关心后端差异。

---

## 1. Tesseract 后端

- **来源**: `crates/kreuzberg/src/ocr/tesseract_backend.rs`
- **模型**: tessdata 语言数据包
- **特点**: 最完整、可配置性最高

### 核心配置

```rust
pub struct TesseractConfig {
    pub language: String,           // 默认: "eng"
    pub psm: i32,                   // 默认: 3 (Auto)
    pub oem: i32,                   // 默认: 3 (Default LSTM)
    pub min_confidence: f64,        // 默认: 0.0 (不过滤)
    pub output_format: String,      // "text"|"markdown"|"hOCR"|"tsv"
    pub enable_table_detection: bool,  // 默认: true
    pub table_column_threshold: i32,   // 默认: 50px
    pub table_row_threshold_ratio: f64, // 默认: 0.5
    pub use_cache: bool,            // 默认: true
}
```

### PSM 模式

| PSM | 说明 | 适用场景 |
|-----|------|----------|
| 0 | 仅方向检测 | — |
| 3 | 自动（默认）| 通用文档 |
| 4 | 单栏 | 单栏 PDF |
| 6 | 单块 | 表格/截图 |
| 7 | 单行 | 表单字段 |
| 11 | 稀疏文本 | 散布文字 |

### 高级 Tesseract 变量

| 变量 | 默认 | 说明 |
|------|------|------|
| `tessedit_enable_dict_correction` | true | 字典纠错 |
| `tessedit_char_whitelist` | "" | 白名单字符 |
| `tessedit_char_blacklist` | "" | 黑名单字符 |
| `language_model_ngram_on` | false | N-gram 语言模型 |
| `textord_space_size_is_variable` | true | 可变空格大小 |

### 表格检测

- 默认开启，基于 TSV 输出分析
- 列阈值: 50px
- 行阈值比率: 0.5
- 自动重建 Markdown 表格

### 输出格式

| 格式 | 说明 | 用途 |
|------|------|------|
| text | 纯文本 | 基础提取 |
| markdown | Markdown（含表格）| 文档重建 |
| hOCR | HTML 布局信息 | 精确坐标 |
| tsv | TSV 位置数据 | 表格/结构分析 |

### 性能特点

- Thread-local API 实例缓存（100MB tessdata 每线程加载一次）
- Rayon 并行批处理
- MessagePack 格式磁盘缓存
- 异步包装的同步处理

---

## 2. PaddleOCR 后端

- **来源**: `crates/kreuzberg/src/paddle_ocr/`
- **模型**: PP-OCRv5 (detection + classification + recognition)
- **推理**: ONNX Runtime（无 Python 依赖）
- **特点**: CJK 语言强，纯 Rust 实现

### 语言支持

| 脚本族 | 支持语言 |
|--------|----------|
| chinese | 中/日（简繁）|
| korean | 韩文 |
| latin | 法/德/西/意等 40+ 语言 |
| english | 英文 |
| eslav | 俄/乌/白俄 |
| arabic | 阿拉伯/波斯/乌尔都 |
| devanagari | 印地/马拉地/梵文 |
| thai | 泰文 |
| greek | 希腊文 |
| tamil | 泰米尔文 |
| telugu | 泰卢固文 |

### 预处理

- 4 角度自动旋转检测 (0°/90°/180°/270°)
- 300 DPI 归一化
- 4 点四边形坐标（支持旋转文字）

### 输出

- 结构化文本 + 边界框
- 双置信度（检测 + 识别）
- 4 点四边形坐标

### 性能

- 模型缓存: `~/.cache/kreuzberg/paddle-ocr/`
- ONNX Runtime 与 embedding 共享
- 无 Python 依赖

---

## 3. EasyOCR 后端

- **来源**: `crates/kreuzberg/src/ocr/backends/easyocr.rs`
- **实现**: Python 桥接
- **特点**: 83 语言，最广覆盖

### 语言支持

83 种语言，包括大量低资源语言。是三后端中覆盖最广的。

### 限制

- Python 绑定专用（非纯 Rust）
- 配置选项较少
- 表格检测需 Python 桥接
- 性能依赖 Python 环境

---

## 三后端对比

| 特性 | Tesseract | PaddleOCR | EasyOCR |
|------|-----------|-----------|---------|
| 实现 | C 库绑定 | ONNX (纯 Rust) | Python 桥接 |
| 语言数 | 100+ | 80+ (11 脚本族) | 83 |
| CJK | 一般 | **强** | 强 |
| 表格检测 | 内置 | 无（通过元素）| 无 |
| 配置灵活度 | **高** (15+ 参数) | 中 | 低 |
| 输出格式 | text/md/hOCR/TSV | 结构化 | 纯文本 |
| 性能 | 中（线程缓存）| **高** (ONNX) | 低 (Python) |
| 部署复杂度 | 中 | **低** (无依赖) | 高 (Python) |
| 批量处理 | Rayon 并行 | 单张 | Python 层 |

### 选型建议

| 场景 | 推荐 |
|------|------|
| 西文文档 | Tesseract (字典纠错 + 表格) |
| 中文/日文/韩文 | PaddleOCR (CJK 优化) |
| 多语言混合 | EasyOCR (最广覆盖) |
| 高性能部署 | PaddleOCR (纯 Rust/ONNX) |
| 表格密集 | Tesseract (内置表格检测) |

---

## 预处理配置

```rust
pub struct ImagePreprocessingConfig {
    pub target_dpi: i32,            // 默认: 300
    pub auto_rotate: bool,          // 默认: true
    pub deskew: bool,               // 默认: true
    pub denoise: bool,              // 默认: false
    pub contrast_enhance: bool,     // 默认: false
    pub binarization_method: String, // 默认: "otsu"
    pub invert_colors: bool,        // 默认: false
}
```

## 多后端流水线

`OcrPipelineConfig` 支持配置多后端流水线，按质量阈值自动回退：
1. 主后端处理
2. 质量检查（字母数字比率等）
3. 不达标 → 备用后端重试
