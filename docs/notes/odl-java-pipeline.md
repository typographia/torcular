# ODL Java 处理流水线

> TriageProcessor 路由 JAVA 后的完整处理流程：从原始 PDF 对象到语义化输出
> See also: [[odl-triage-processor]], [[odl-layout-detection]], [[odl-heading-list-paragraph]]

## 概述

完整流水线分 **Phase 0~E** 共六阶段:

```
Phase 0: filterAllPages()     → 内容清洗（所有页面）
Phase A: ClusterTable          → 聚类表格（可选）
Phase B: 页内处理              → 逐页处理（表格/删除线/文本行/特殊表格）
Phase C: 语义检测              → 段落/列表/标题/ID/图表标题
Phase D: 跨页后处理            → 页眉页脚/跨页延续/层级
Phase E: 输出生成              → 排序/清理/多格式输出
```

- **来源**: `HybridDocumentProcessor.java`
- **线程模型**: 顺序处理（`StaticContainers`/`StaticLayoutContainers` 使用 `ThreadLocal`）
- **配置项**: `clusterTableMethod`, `detectStrikethrough`, `readingOrder`, `fallbackToJava`

### 线程本地状态 (StaticLayoutContainers)

| 容器 | 用途 |
|------|------|
| `currentContentId` | 全局内容 ID 计数器 |
| `headings` | 跨页标题追踪 |
| `imageIndex` | 图像文件编号 |
| `contrastRatioConsumer` | 隐藏文本检测 |
| `imagesDirectory` | 图像输出目录 |
| `replacementCharRatios` | 逐页字符替换比率 |

---

## Phase 0: 内容过滤 — filterAllPages()

所有页面进入 Triage 之前，`ContentFilterProcessor` 统一清洗。`HiddenTextProcessor` 检测低对比度文本 (< 1.2)。详见 [[odl-content-filtering]]

---

## Phase A: 预处理 — ClusterTableProcessor（可选）

| 条件 | `config.isClusterTableMethod() == true` |
|------|------------------------------------------|
| 算法 | veraPDF WCAG `ClusterTableConsumer` 聚类表格检测 |
| 时机 | 在标准流水线之前，提供替代表格检测路径 |

---

## Phase B: 页内处理（逐页顺序）

五个步骤顺序执行，每页独立。完整算法细节 → **[[odl-java-pipeline-page]]**

| 步骤 | 处理器 | 核心逻辑 |
|------|--------|----------|
| B1 | **TableBorderProcessor** | veraPDF 表格边框 → 内容映射 → 拆分跨单元格文本 → 结构规范化 |
| B2 | **StrikethroughProcessor**（可选） | 5层过滤链 → `~~` markdown 标记 |
| B3 | **LineChunk 过滤** | 移除所有 LineChunk（已由 B1/B2 消费） |
| B4 | **TextLineProcessor** | 3-pass: 行构建(0.75概率) → 空白插入 → 线艺符号链接 |
| B5 | **SpecialTableProcessor** | 韩文公文正则 → 2列表格构造 |

---

## Phase C: 语义检测（逐页后处理）

| 步骤 | 处理器 | 输出 | 详情 |
|------|--------|------|------|
| C1 | ParagraphProcessor | `SemanticParagraph` | [[odl-heading-list-paragraph]] |
| C2 | ListProcessor | `PDFList` + `ListItem` | [[odl-heading-list-paragraph]] |
| C3 | HeadingProcessor | `SemanticHeading` | [[odl-heading-list-paragraph]] |
| C4 | DocumentProcessor.setIDs() | 唯一 ID | — |
| C5 | CaptionProcessor | `SemanticCaption` | 见下文 |

### C5. CaptionProcessor — 图表标题关联

**来源**: `CaptionProcessor.java`

1. 设置索引，按序遍历
2. 遇到 `ImageChunk`（非 subtle）或 `TableBorder` → 创建 `SemanticFigure`
3. 取前/后最近 `SemanticTextNode` 作候选
4. veraPDF `CaptionUtils.imageCaptionProbability()` 计算概率
5. 取更高概率候选，阈值 `CAPTION_PROBABILITY = 0.75`

| 参数 | 值 | 用途 |
|------|----|------|
| `CAPTION_PROBABILITY` | 0.75 | 最低关联概率 |
| `CAPTION_VERTICAL_OFFSET_RATIO` | 1.0 | 垂直包围盒扩展 |
| `CAPTION_HORIZONTAL_OFFSET_RATIO` | 1.0 | 水平包围盒扩展 |
| `SUBTLE_IMAGE_RATIO_THRESHOLD` | 0.01 | 极窄图像忽略 |

关联成功: 文本节点 → `SemanticCaption`，`linkedContentId` 指向图片。

---

## Phase D: 跨页后处理

完整算法细节 → **[[odl-java-pipeline-cross]]**

| 步骤 | 处理器 | 核心逻辑 |
|------|--------|----------|
| D1 | HeaderFooterProcessor | 顶部/底部1/3区域 + 连续/交替页重复检测 → HEADER/FOOTER |
| D2 | ListProcessor.checkNeighborLists | 跨页列表延续 |
| D3 | TableBorderProcessor.checkNeighborTables | 列数+宽度匹配(ε=0.2) → 双向链接 |
| D4 | HeadingProcessor.detectHeadingsLevels | 跨页标题层级 |
| D5 | LevelProcessor | 栈式追踪 → Doctitle/Subtitle + 统一层级编号 |

---

## Phase E: 输出生成

```
XYCutPlusPlusSorter (阅读排序)
  → ContentSanitizer (正则内容清理)
  → JsonWriter / MarkdownGenerator / HtmlGenerator / TextGenerator / PDFWriter
```

详见 [[odl-output-formats]]

**ContentSanitizer**: 基于正则的内容安全清理，跨 TextChunk 重叠替换，应用于所有语义对象。

**替代管线 — TaggedDocumentProcessor**: Tagged PDF 直接读取 `PDDocStructTree`，按语义类型创建对象，**跳过所有启发式算法**。等效于 PDFium `fpdf_structtree.h`。

---

## HybridDocumentProcessor 完整调用序列

```
Phase 0: filterAllPages()
  → ContentFilterProcessor (清洗所有页面)
  → HiddenTextProcessor (可选)

Phase A: processJavaPath() 入口
  → ClusterTableProcessor (如果启用)

Phase B: 逐页处理
  → TableBorderProcessor → StrikethroughProcessor (可选)
  → remove LineChunk → TextLineProcessor → SpecialTableProcessor

Phase C: applyJavaPagePostProcessing (逐页)
  → ParagraphProcessor → ListProcessor → HeadingProcessor
  → setIDs → CaptionProcessor

Phase D: postProcess (跨页)
  → HeaderFooterProcessor → ListProcessor (再跑一次)
  → checkNeighborLists → checkNeighborTables
  → detectHeadingsLevels → LevelProcessor

Phase E: 输出
  → XYCutPlusPlusSorter → ContentSanitizer → 多格式输出
```

### JAVA/BACKEND 合并

`mergeResults()`: 逐页检查，JAVA 优先，无 JAVA 结果用 BACKEND。

### 配置项

| 配置 | 影响 |
|------|------|
| `hybrid` | 后端类型 (docling/hancom/off) |
| `clusterTableMethod` | 启用聚类表格检测 |
| `detectStrikethrough` | 启用删除线检测 |
| `readingOrder` | "xycut"(默认) 或 "off" |
| `fallbackToJava` | BACKEND 失败回退 JAVA |
