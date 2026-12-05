# 类型驱动的管线切换机制对比

> ODL/MinerU/Docling 三大系统如何根据文档类型选择不同处理路径
> See also: [[odl-overview]], [[mineru-overview]], [[docling-overview]]

## 对比总览

| 维度 | ODL | MinerU | Docling |
|------|-----|--------|---------|
| 切换依据 | 页面内容特征 (triage) | 文件格式 + PDF 内容质量 | 输入文件格式 |
| 切换粒度 | 页面级 | 文件级 | 文件级 |
| 分类方式 | 启发式信号分析 | 文件后缀 + PDF 质量检测 | 静态格式映射 |
| 动态分类 | ✅ 是 | ✅ 是 (PDF) | ❌ 否 |
| 路径数量 | 2 (Java / Backend) | 4+ (Office / Pipeline / Hybrid / VLM) | 2 (Simple / StandardPdf) |

---

## ODL: 页面级三段式分类

### 分类结果

| TriageDecision | 含义 | 使用场景 |
|----------------|------|---------|
| `JAVA` | 简单页面，启发式处理 | 纯文本、简单表格 |
| `BACKEND` | 复杂页面，AI 后端 | 复杂表格、矢量图形、低质量 OCR |

### 7 层信号优先级 (按优先级排序)

| 优先级 | 信号名称 | 触发条件 | 路由 | 置信度 |
|--------|---------|---------|------|--------|
| 0 | CID Font 提取失败 | 替换字符率 ≥ 30% | BACKEND | 1.0 |
| 1 | TableBorder 存在 | 检测到表格边框 | BACKEND | 1.0 |
| 2 | 矢量表格检测 | 网格线 / 表格线 / 行分隔 / 对齐线 | BACKEND | 0.95 |
| 3 | 文本表格模式 | 连续可疑模式 / 高模式密度 | BACKEND | 0.9 |
| 3.5 | 大图检测 | 图片面积 ≥11% 且长宽比 ≥1.75 | BACKEND | 0.85 |
| 5 | LineChunk 比例 | LineChunk/总内容 > 30% | BACKEND | 0.8 |
| 默认 | 无特殊特征 | — | JAVA | 0.9 |

### 切换逻辑

```java
// HybridDocumentProcessor.java
if (config.getHybridConfig().isFullMode()) {
    // 全量模式：全部走后端
    triageResults = createBackendResultsForAllPages();
} else {
    // 自动模式：按页面内容动态分流
    triageResults = TriageProcessor.triageAllPages(filteredContents, config);
}

Set<Integer> javaPages = filterByDecision(triageResults, TriageDecision.JAVA);
Set<Integer> backendPages = filterByDecision(triageResults, TriageDecision.BACKEND);
```

### 处理路径

**JAVA Path**:
- `TableBorderProcessor` → `StrikethroughProcessor` → `TextLineProcessor` → `SpecialTableProcessor` → `ParagraphProcessor` → `ListProcessor` → `HeadingProcessor` → `CaptionProcessor`
- 特点：快速、确定性、低内存

**BACKEND Path**:
- 批量调用外部 AI (docling/hancom 等)，50 页一批
- `HybridSchemaTransformer` 转换结果
- 支持 fallback 到 Java Path

---

## MinerU: 文件级格式 + 质量双维度分类

### 第一维度：文件格式路由

| 格式 | 后缀 | 处理管线 | 函数 |
|------|------|---------|------|
| Office | `.docx/.pptx/.xlsx` | Office Pipeline | `office_docx_analyze()` |
| PDF | `.pdf` | Pipeline / Hybrid / VLM | 见下 |
| Image | `.png/.jpg/.webp/.tiff` | — | — |

### 第二维度：PDF 内容质量分类

**分类函数**: `pdf_classify.py:classify_hybrid()`

| 分类结果 | 判定条件 | 处理方式 |
|---------|---------|---------|
| `"txt"` | 文本型 PDF | Pipeline + 条件 OCR |
| `"ocr"` | 扫描型 / 低质量 | Pipeline / Hybrid + 全量 OCR |

#### 分类触发条件 (任一满足则走 `"ocr"`)

| 信号 | 阈值 |
|------|------|
| 字符数/页 | < 50 |
| CID Font 检测 | 存在 |
| 图片覆盖率 | ≥ 80% |
| 异常字符比例 | ≥ 3% |

### 第三维度：Backend 选择

| Backend | 适用场景 | 处理函数 |
|---------|---------|---------|
| `pipeline` | 文本型 PDF | `pipeline_analyze.py:doc_analyze_streaming()` |
| `hybrid-*` | 混合型 / VLM 增强 | `hybrid_analyze.py:doc_analyze()` |
| `vlm-*` | 纯 VLM 处理 | — |

### 条件 OCR 逻辑

```python
# hybrid_analyze.py
def ocr_classify(pdf_bytes, parse_method='auto') -> bool:
    if parse_method == 'auto':
        return classify(pdf_bytes) == 'ocr'  # 内容质量分类
    elif parse_method == 'ocr':
        return True
    return False

def _should_enable_vlm_ocr(ocr_enable, language, inline_formula_enable):
    return (
        ocr_enable
        and language in ["ch", "en"]
        and inline_formula_enable
        and not force_pipeline
    )
```

### 处理路径

**Office Pipeline**: 直接格式转换，无版面分析

**Pipeline (文本型)**:
1. PDF → pypdfium2 渲染
2. Layout 模型 (PP-DocLayoutV2) 检测区域
3. 条件 OCR (`parse_method='ocr'` 或分类结果为 `'ocr'`)
4. 表格识别 / 公式识别 / 阅读顺序

**Hybrid (混合型)**:
1. VLM 初步分析
2. 内容质量分类决定是否 OCR
3. Layout 模型 + OCR + 表格 + 公式

---

## Docling: 静态格式映射

### 格式枚举 (InputFormat)

```python
class InputFormat(str, Enum):
    DOCX, PPTX, HTML, IMAGE, PDF, ASCIIDOC, MD, CSV, XLSX,
    XML_USPTO, XML_JATS, XML_XBRL, METS_GBS, JSON_DOCLING,
    AUDIO, VTT, LATEX
```

### 格式 → 管线映射 (静态配置)

| 格式组 | 管线 | Backend | 特点 |
|--------|------|---------|------|
| 结构化 | `SimplePipeline` | `DeclarativeDocumentBackend` 子类 | 直接转换，无版面分析 |
| 复杂 | `StandardPdfPipeline` | `PaginatedDocumentBackend` 子类 | 多阶段版面分析 |

**SimplePipeline 格式**: CSV, DOCX, XLSX, PPTX, HTML, MD, 所有 XML 变体

**StandardPdfPipeline 格式**: PDF, IMAGE, METS_GBS

### 切换逻辑

```python
# document_converter.py
class DocumentConverter:
    def __init__(self, format_options: Dict[InputFormat, FormatOption] = None):
        # 格式到管线/后端的静态映射
        format_to_default_options = {
            InputFormat.CSV: CsvFormatOption(),
            InputFormat.PDF: PdfFormatOption(),
            # ...
        }

    def _get_pipeline(self, doc_format: InputFormat):
        fopt = self.format_to_options.get(doc_format)
        return fopt.pipeline_cls  # SimplePipeline 或 StandardPdfPipeline
```

### StandardPdfPipeline 内部条件逻辑

虽然是静态映射，但 `StandardPdfPipeline` 内部有条件逻辑：

```python
# 根据配置启用不同处理阶段
if self.pipeline_options.do_ocr:
    self.ocr_model = self._make_ocr_model()

if self.pipeline_options.do_table_structure:
    self.table_model = TableFormer()

if self.pipeline_options.do_code_enrichment or self.pipeline_options.do_formula_enrichment:
    self.enrichment_pipe.append(CodeFormulaVlmModel())
```

### 关键差异

**Docling 不做运行时内容分类**：
- 无类似 ODL 的 "triage" 机制
- 无类似 MinerU 的 PDF 质量检测
- `has_text` / `has_images` 仅用于页面几何分析，非管线切换决策

---

## 设计理念对比

| 系统 | 设计哲学 |
|------|---------|
| **ODL** | 保守策略：简单页面走快速路径，不确定的走 AI。减少漏检表格 |
| **MinerU** | 自适应：根据 PDF 质量自动选择是否 OCR，支持手动覆盖 |
| **Docling** | 简化：静态格式映射，配置驱动，避免复杂分类逻辑 |

---

## 迁移启示

如果要在 PDFium 上构建类似的类型切换机制：

1. **ODL 的 TriageProcessor 值得参考** — 7 层信号系统很精细，但代码量大 (~2000 行)
2. **MinerU 的 PDF 质量检测实用** — 字符数/图片覆盖率/CID Font 三项指标足够简单有效
3. **Docling 的静态映射简单可维护** — 但缺乏对混合型 PDF 的自适应处理

**推荐方案**：
- 轻量级：复制 MinerU 的 PDF 质量检测 (约 200 行)
- 完整版：实现 ODL 的简化版 Triage (只保留 TableBorder/大图/表格模式 3 个信号)
