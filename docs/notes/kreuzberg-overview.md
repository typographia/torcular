# Kreuzberg 项目总览

> 高性能文档智能库 — 从 91+ 文件格式中提取文本、元数据和结构化数据
> See also: [[kreuzberg-data-parsers]], [[kreuzberg-pdf-capabilities]]

## 基本信息

| 属性 | 值 |
|------|-----|
| 语言 | Rust (核心)，多语言绑定 |
| 绑定 | Python, Node.js, Ruby, Go, Java, C#, PHP, Elixir, R, C (FFI), WASM |
| 异步 | 原生 async/await 支持 |
| 许可证 | 开源 |

## 解决什么问题

统一的文档内容提取接口，覆盖 91+ 文件格式和 248 种编程语言。
核心场景：PDF 文本提取（含 OCR 回退）、表格重建、版面分析、结构化文档解析。

## 架构

```
kreuzberg/
├── crates/
│   ├── kreuzberg/              # 核心 Rust 库
│   ├── kreuzberg-cli/          # CLI 工具
│   ├── kreuzberg-ffi/          # C FFI 接口
│   ├── kreuzberg-node/         # Node.js 绑定
│   ├── kreuzberg-py/           # Python 绑定
│   ├── kreuzberg-tesseract/    # Tesseract OCR 集成
│   ├── kreuzberg-paddle-ocr/   # PaddleOCR 集成
│   └── kreuzberg-pdfium-render/ # PDFium 渲染
├── packages/                   # 各语言包
├── docs/                       # 文档
└── test_documents/             # 测试文件
```

### 核心模块

| 模块 | 职责 |
|------|------|
| `core/` | 提取编排、MIME 检测、配置加载 |
| `extractors/` | 格式专用提取器（PDF, Office, 图片等）|
| `ocr/` | Tesseract / PaddleOCR 处理 |
| `pdf/` | PDF 专用功能 |
| `layout/` | 版面检测与分析 |
| `types/` | 结果和元数据数据结构 |
| `plugins/` | 插件扩展系统 |

## 关键依赖

| 依赖 | 用途 |
|------|------|
| pdfium-render | PDF 渲染与文本提取 |
| tree-sitter-language-pack | 248 语言代码智能分析 |
| comrak | Markdown 渲染 |
| calamine | Excel 解析 |
| lopdf | PDF 操作 |
| ONNX Runtime (ort) | 版面检测、嵌入、PaddleOCR |

## API 概览

```python
# 主要提取函数
extract_file(path, mime_type=None, config=None)
extract_bytes(content, mime_type, config=None)

# 批量处理
batch_extract_files(file_paths, config=None)

# 格式检测
detect_mime_type_from_path(path)
list_supported_formats()
```

### 结果类型

```python
ExtractionResult(
    content,           # 提取的文本
    mime_type,         # MIME 类型
    metadata,          # 元数据
    tables,            # 表格列表
    images,            # 图片列表
    pages,             # 页级内容
    elements,          # 元素列表
    document,          # 文档结构
    processing_warnings
)
```

## 核心设计特点

1. **Rust 高性能** — 零拷贝解析，并行处理
2. **多 OCR 后端** — Tesseract / PaddleOCR / EasyOCR 可选
3. **插件系统** — 自定义后处理器和 OCR 后端
4. **91+ 格式覆盖** — Office、PDF、图片、代码、邮件、学术文献
5. **多语言绑定** — Python/Node/Go/Java 等 10+ 语言
