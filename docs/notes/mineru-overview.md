# MinerU PDF 处理项目总览

> OpenDataLab 的 AI 驱动 PDF 文档解析引擎，MinerU + PDF-Extract-Kit + DocLayout-YOLO 三组件
> See also: [[cross-pdf-comparison]], [[odl-overview]]

## 基本信息

| 属性 | 值 |
|------|-----|
| 语言 | Python 3.10-3.13 |
| 许可证 | AGPLv3 |
| 最新版 | 3.0.0 (2026-03-29) |
| PDF 库 | pypdfium2 (渲染) + PyMuPDF (操作) |
| OCR | PaddleOCR (109 语言) |
| 布局模型 | PP-DocLayoutV2 (RT-DETR) |
| 表格模型 | SLANet+ |
| 公式模型 | PP-FormulaNet+M → LaTeX |
| 评分 | OmniDocBench 86.2 |

## 子项目结构

```
mineru/
├── MinerU/              # 主管线：PDF → Markdown/JSON
├── PDF-Extract-Kit/     # 模型工具箱：布局/表格/公式/OCR
└── DocLayout-YOLO/      # YOLO-v10 文档布局检测模型
```

### 关系

- **PDF-Extract-Kit**: 模型工具箱，提供布局检测/公式识别/表格识别/OCR 等独立任务
- **MinerU**: 完整解决方案，组合 PDF-Extract-Kit 的模型 + 工程优化 + 内容重建
- **DocLayout-YOLO**: PDF-Extract-Kit 使用的布局检测模型

---

## 处理管线

```
PDF 文件
  → pypdfium2 渲染为图像
  → PP-DocLayoutV2 布局检测 (25 种元素)
  → 按区域分流:
     ├─ 文本区域 → PaddleOCR (109 语言)
     ├─ 表格区域 → SLANet+ (有线/无线表格)
     ├─ 公式区域 → PP-FormulaNet+M → LaTeX
     └─ 图片区域 → 直接提取
  → 阅读排序 (Global Pointer 注意力模型)
  → 输出: Markdown / JSON / HTML
```

### 后端模式

| 模式 | 说明 |
|------|------|
| **pipeline** | 原生 PDF 处理 (滑动窗口，64 页/窗) |
| **vlm** | 视觉语言模型后端 (高精度) |
| **hybrid** | VLM + 原生文本混合 |
| **office** | DOCX 原生解析 (3.0 新增，10x 提速) |

---

## 布局检测: PP-DocLayoutV2

**架构**: RT-DETR + HGNet-v2，58.5M 参数

### 25 种检测类别

| 类别 | 类别 | 类别 |
|------|------|------|
| doc_title | paragraph_title | abstract |
| text | image | table |
| chart | display_formula | inline_formula |
| formula_number | header | footer |
| footnote | reference | seal |
| ... | | |

### 后处理

- 框去重: IoU > 0.9
- 嵌套公式合并
- 公式类型分类 (display vs inline)
- 置信度阈值: 0.4-0.5 (按类型)

---

## 表格检测: SLANet+

**两阶段**:

1. **分类**: 区分有线表格 vs 无线表格 (Paddle Table Classification)
2. **结构识别**: SLANet+ → 单元格检测 → HTML 重建

**特性**: 旋转处理 (0°/90°/180°/270°)、跨页合并、行内图片、合并单元格

---

## DocLayout-YOLO

**架构**: YOLO-v10 + G2L_CRM (Global-to-Local Controllable Residual)

### 数据集

| 数据集 | 类别数 | 预训练效果 |
|--------|--------|-----------|
| DocLayNet | 11 | mAP 79.7 (DocSynth300K 预训练) |
| D4LA | 27 | mAP 70.3 |

### DocLayNet 11 类

caption, footnote, formula, list-item, page-footer, page-header, picture, section-header, table, text, title

### 预训练: DocSynth-300K

113GB 合成文档数据集，使用 Mesh-candidate BestFit (2D 装箱) 算法生成，提供 +2.0 mAP 提升。

---

## 与 ODL/Kreuzberg 的关键差异

| 维度 | MinerU | ODL | Kreuzberg |
|------|--------|-----|-----------|
| 布局方法 | **AI 模型** (RT-DETR/YOLO) | **启发式** (XY-Cut++) | **AI 模型** (RT-DETR) |
| 表格方法 | **AI 模型** (SLANet+) | **启发式** (边框/聚类) | **AI 模型** (TATR/SLANeXT) |
| 标题检测 | **AI 模型** (25类检测) | **概率模型** (10系数) | **AI 模型** (RT-DETR) |
| PDF 库 | pypdfium2 | veraPDF | PDFium (Rust 绑定) |
| OCR | PaddleOCR 109 语言 | EasyOCR 80+ 语言 | Tesseract/PaddleOCR/EasyOCR |
| 公式支持 | ✅ LaTeX 输出 | ❌ | ❌ |
| 语言 | Python | Java | Rust |
| 许可证 | AGPLv3 | Apache 2.0 | MIT |

**核心区别**: MinerU 完全依赖 AI 模型进行版面分析，而非启发式算法。这意味着更高的准确率但需要 GPU。
