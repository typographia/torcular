# Kreuzberg PDF 相关功能

> PDF 提取、OCR、版面分析的技术细节
> See also: [[kreuzberg-overview]], [[kreuzberg-data-parsers]], [[cross-pdf-comparison]]

## 1. PDF 文本提取

### 提取引擎

- **PDFium** (`kreuzberg-pdfium-render`) — 主要提取引擎
- **lopdf** — 辅助 PDF 操作
- **PDF_oxide** — 可选，改善字间距处理

### 提取能力

| 能力 | 说明 |
|------|------|
| 原生文本 | PDF 内嵌文本直接提取 |
| OCR 回退 | 无文本层时自动 OCR |
| 字体编码修复 | 检测并处理编码问题 |
| 页面旋转 | 剥离 /Rotate 元数据正确提取 |
| 加密 PDF | RC4/AES 密码尝试 |
| 嵌入文件 | PDF 附件/Portfolio 提取 |
| 页级内容 | 按页提取，带页码标记 |

### 提取策略

1. 优先从 PDF 文本层直接提取
2. 检测字体编码问题，尝试修正
3. 若文本层缺失/异常，回退到 OCR
4. 支持 `force_ocr` 强制全部 OCR
5. 支持 `force_ocr_pages` 指定页 OCR

---

## 2. OCR 能力

### 支持的 OCR 后端

| 后端 | 说明 | 特点 |
|------|------|------|
| **Tesseract** | `kreuzberg-tesseract` | 全语言支持、hOCR 输出、PSM 模式 |
| **PaddleOCR** | `kreuzberg-paddle-ocr` | ONNX Runtime 推理、表格检测 |
| **EasyOCR** | Python 绑定专用 | Python 生态集成 |

### Tesseract 详细功能

- **语言**: 通过 tessdata 支持所有 Tesseract 语言
- **页面分割模式 (PSM)**: 可配置
- **输出**: hOCR 结构化文本 / TSV 表格输出
- **表格重建**: 从 TSV 输出重建表格结构
- **置信度评分**: 每个识别结果的置信度

### PaddleOCR 详细功能

- **推理**: ONNX Runtime，无需 Python 依赖
- **表格检测**: 内置表格识别能力
- **批量处理**: Lazy loading + 批量推理

### 图像预处理

| 处理 | 说明 |
|------|------|
| DPI 缩放 | 72-600 DPI 可配置 |
| 二值化 | 阈值法 / 自适应 |
| 倾斜校正 | 自动纠偏 |
| 降噪 | 噪声过滤 |
| 对比度增强 | 提升识别率 |

### OCR 配置项

```python
OcrConfig(
    backend="tesseract",          # tesseract | paddle-ocr | easyocr
    languages=["eng", "chi_sim"], # 语言代码
    psm=3,                        # 页面分割模式
    dpi=300,                      # 渲染 DPI
    confidence_threshold=0.5,     # 最低置信度
    enable_preprocessing=True,    # 启用预处理
    enable_table_detection=True,  # 启用表格检测
)
```

---

## 3. 版面分析 / 文档结构解析

### 检测模型

- **RT-DETR** (通过 ONNX Runtime)
- 基于深度学习的目标检测

### 检测元素

| 元素类型 | 说明 |
|----------|------|
| 标题 (Headings) | 层级识别 |
| 代码块 (Code blocks) | 编程代码区域 |
| 公式 (Formulas) | 数学公式 |
| 表格 (Tables) | 表格区域 |
| 图片 (Figures) | 图片区域 |

### 版面分析流程

1. 将 PDF 页渲染为图片
2. RT-DETR 模型检测各区域类型和边界框
3. 对文本区域直接提取文本
4. 对图片区域执行 OCR
5. 对表格区域执行表格重建
6. 重建文档层级结构

### 内容层分类

| 层级 | 说明 |
|------|------|
| Header | 页眉 |
| Body | 正文 |
| Footer | 页脚 |
| Footnote | 脚注 |

### 空间关系

- 每个元素带**边界框** (bounding box)
- 元素间的**空间关系**被保留
- 支持多栏布局的重排

---

## 4. 表格提取与重建

### 算法

- **TATR** (Table Attention Transformer Recognition)
- 基于注意力机制的表格结构识别

### 能力

- 边界检测（有线表格）
- 无线表格推理
- 合并单元格处理
- 嵌套表格识别
- 表格 → 结构化数据输出

---

## 5. 其他 PDF 功能

### 注解提取

- 链接注解
- 高亮注解
- 文本注解
- 图章注解

### 书签/大纲

- 提取 PDF 书签树
- 输出为 URI 链接列表

### 图片提取

- 嵌入图片提取
- 图片元数据（尺寸、色彩空间、DPI）

### 加密支持

- RC4 加密
- AES 加密
- 多密码尝试

---

## 6. PDF 相关配置

```python
PdfConfig(
    extract_annotations=True,   # 提取注解
    extract_images=True,        # 提取图片
    passwords=["pass1"],        # 加密密码列表
    layout=LayoutConfig(...),   # 版面检测配置
)
```
