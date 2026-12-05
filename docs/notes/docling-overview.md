# Docling PDF 处理项目总览

> IBM 的文档 AI 库：Docling + docling-core + docling-parse + docling-ibm-models 四组件
> See also: [[cross-pdf-comparison]], [[odl-overview]], [[mineru-overview]]

## 基本信息

| 属性 | 值 |
|------|-----|
| 语言 | Python 3.10+ |
| 许可证 | MIT |
| PDF 解析 | docling-parse (C++/QPDF) + pypdfium2 (渲染) |
| OCR | EasyOCR (默认) / Tesseract / RapidOCR / mac-OCR |
| 布局模型 | Heron (RT-DETR, DocLayNet 17 类) |
| 表格模型 | TableFormer (ResNet18 + Transformer) |
| 版本 | DoclingDocument v1.10.0 |

## 子项目结构

```
docling/
├── docling/             # 主管线：多格式 → DoclingDocument
├── docling-core/        # 数据模型：DoclingDocument + 序列化 + 分块
├── docling-parse/       # 底层解析：C++ PDF 解析器 (基于 QPDF)
└── docling-ibm-models/  # AI 模型：TableFormer + LayoutPredictor
```

---

## 处理管线

```
PDF 文件
  → pypdfium2 渲染 + docling-parse 文本提取
  → OCR (EasyOCR/Tesseract, 可选)
  → Layout Analysis (Heron/RT-DETR, 17 类)
  → Table Structure (TableFormer, FAST/ACCURATE)
  → Reading Order (ReadingOrderPredictor)
  → Assembly → DoclingDocument
  → 输出: Markdown / HTML / JSON / LaTeX / JATS / DocTags
```

### 后端选择

| 后端 | 实现 | 用途 |
|------|------|------|
| `DoclingParseDocumentBackend` | docling-parse (C++/QPDF) | 程序化 PDF 文本提取 |
| `ManagedPdfiumDocumentBackend` | pypdfium2 | PDF 渲染 + 备用文本 |

---

## docling-core: 数据模型

### DoclingDocument (Pydantic)

```python
class DoclingDocument(BaseModel):
    schema_name: str = "DoclingDocument"
    version: str = "1.10.0"
    name: str
    origin: DocumentOrigin       # 来源信息
    furniture: GroupItem          # 页眉/页脚
    body: GroupItem               # 正文内容
    groups: list[Group]           # 层级分组
    texts: list[TextItem]         # 文本元素
    pictures: list[PictureItem]   # 图片
    tables: list[TableItem]       # 表格
    key_value_items: list         # 键值对
    form_items: list              # 表单
    pages: dict[int, PageItem]    # 页面信息
```

### 序列化器

| 格式 | 序列化器 |
|------|---------|
| Markdown | `MarkdownDocumentBackend` |
| HTML | `HTMLDocumentBackend` |
| JSON | `DoclingJSONBackend` |
| LaTeX | `LatexDocumentBackend` |
| JATS | `JatsDocumentBackend` |
| 专利 XML | `PatentUsptoDocumentBackend` |
| XBRL | `XBRLDocumentBackend` |

### 分块器

| 分块器 | 用途 |
|--------|------|
| `HierarchicalChunker` | 按文档层级结构分块 |
| `HybridChunker` | 语义感知混合分块 |
| `LineChunker` | 按行分块 |
| `PageChunker` | 按页分块 |
| `CodeChunking` | 代码块专用 |

---

## docling-parse: C++ PDF 解析器

| 属性 | 值 |
|------|-----|
| 核心语言 | C++20 |
| PDF 库 | QPDF |
| 绑定 | pybind11 → Python |
| 性能 | ~0.05 秒/页 (比 V1 快 5-10x) |
| 线程 | 多线程并行解析 |

### 提取能力

| 能力 | 说明 |
|------|------|
| 文本 | 字符/词/行 三级粒度 + 精确坐标 |
| 路径 | 矢量图形 + 绘制操作 |
| 图像 | 位图 + 坐标 |
| 字体 | 字体信息 + 字符映射 |
| 页面 | CropBox/MediaBox/TrimBox |
| 元数据 | 文档信息 + XMP |
| 标注 | 表单域/超链接/目录 (TOC) |

### 关键数据模型

- `PdfDocument`: 整个 PDF 文档
- `SegmentedPdfPage`: 单页解析结果
- `PdfTextCell`: 文本单元 (char/word/line 粒度)
- `PdfPageGeometry`: 页面几何信息
- `BitmapResource`: 提取的位图

---

## docling-ibm-models: AI 模型

### LayoutPredictor (布局检测)

**架构**: RT-DETR (Real-Time Detection Transformer)
**训练数据**: DocLayNet
**许可**: MIT

#### 17 种检测类别

| 类别 | 说明 | 类别 | 说明 |
|------|------|------|------|
| caption | 图表标题 | footnote | 脚注 |
| formula | 公式 | list-item | 列表项 |
| page-footer | 页脚 | page-header | 页眉 |
| picture | 图片 | section-header | 节标题 |
| table | 表格 | text | 正文 |
| title | 标题 | code | 代码 |
| checkbox-selected | 已选框 | checkbox-unselected | 未选框 |
| form | 表单 | key-value-region | 键值区 |
| document-index | 文档索引 | | |

### TableFormer (表格结构)

**架构**: 双解码器 Transformer

```
输入 (448×448 图像)
  → ResNet18 (特征提取)
  → Transformer Encoder × 4 层
  → Tag Decoder: OTSL 结构预测
  → BBox Decoder: 单元格坐标
  → 输出: OTSL token 序列 + 单元格 bbox
```

**配置**:
- backbone: ResNet18
- hidden_dim: 512
- enc_layers: 4, dec_layers: 2
- nheads: 8

**OTSL** (Open Tag Structure Language): 自定义 token 化表格表示

**模式**: FAST (快速) / ACCURATE (精确，默认)

**训练数据**: PubTabNet (516k+), FinTabNet (112k+), TableBank (417k+)

### ReadingOrderPredictor

基于注意力的阅读顺序预测，处理:
- 正常文本流
- 列表项 (有序/无序)
- 图表标题和引用
- 跨页元素

---

## 与 ODL/Kreuzberg/MinerU 的关键差异

| 维度 | Docling | ODL | Kreuzberg | MinerU |
|------|---------|-----|-----------|--------|
| PDF 解析 | C++/QPDF | Java/veraPDF | Rust/PDFium | Python/pypdfium2 |
| 布局模型 | RT-DETR 17类 | 启发式 XY-Cut++ | RT-DETR | RT-DETR 25类 |
| 表格模型 | TableFormer | 启发式边框/聚类 | TATR/SLANeXT | SLANet+ |
| 数据模型 | DoclingDocument (Pydantic) | veraPDF IObject | 自定义 | 自定义 |
| 输出格式 | MD/HTML/JSON/LaTeX/JATS | MD/HTML/JSON | MD/HTML/JSON | MD/JSON |
| 分块支持 | 5 种分块器 | ❌ | ❌ | ❌ |
| 许可证 | **MIT** | Apache 2.0 | MIT | **AGPLv3** |
| 多格式 | PDF+DOCX+PPTX+HTML+图片 | 仅 PDF | 仅 PDF | PDF+DOCX+图片 |
