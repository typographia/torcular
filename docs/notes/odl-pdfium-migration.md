# ODL 算法迁移到 PDFium 的可行性与工作量评估

> 基于对 ODL Java 流水线每个处理步骤的深度分析，评估在 PDFium 之上重建同等能力的工作量
> See also: [[odl-java-pipeline]], [[odl-java-pipeline-page]], [[odl-java-pipeline-cross]], [[odl-migration-to-pdfium]]

## 一、架构对应关系

```
┌───────────────────────────────────────────────────┐
│  版面识别算法层 (Layout Analysis Layer)              │
│  Phase B~D: TableBorder / TextLine / Heading /     │
│  Paragraph / List / Caption / HeaderFooter / Level  │
│                                                      │
│  ← ODL 编排代码 + veraPDF WCAG algorithms            │
├───────────────────────────────────────────────────┤
│  实体/数据模型层 (Entity Layer)                       │
│  TextChunk / ImageChunk / LineArtChunk /             │
│  TextLine / BoundingBox / TableBorder / ...          │
│                                                      │
│  ← 全部来自 veraPDF WCAG → 需在 PDFium 上重建         │
├───────────────────────────────────────────────────┤
│  PDF 底层解析库                                       │
│  veraPDF (Java)              ←→  PDFium (C/C++)      │
│  COS→PD→SA→Chunks            FPDF API (fpdf_*.h)     │
│                                                      │
│  已有 Rust 绑定: kreuzberg-pdfium-render             │
└───────────────────────────────────────────────────┘
```

---

## 二、逐处理器迁移评估

### Phase 0: 内容过滤

**ContentFilterProcessor** (8步): 全部基于字符级 bbox/font API，6/8 步为低难度。合并邻近文本需自建同基线分组逻辑，替换未定义字符需 CID 字体检测。

**HiddenTextProcessor**: 文本颜色需 `FPDFText_GetFillColor` (Experimental)；背景色需页面渲染。对比度用 WCAG 2.0 公式自建。

**工作量**: ContentFilter ~400 行 / HiddenText ~300 行

---

### Phase B: 页内处理

#### B1. TableBorderProcessor

| 组件 | 来源 | 迁移评估 |
|------|------|----------|
| 表格边框检测 | veraPDF WCAG `TableBorder` (~2000 行 Java) | 🔴 需完全重写 |
| 内容映射/文本分割 | bbox 交集 + 字符级 X 坐标 | 🟡 中 |
| 结构规范化 | `TableStructureNormalizer` (6 阈值) | 🟡 中 |
| 跨页合并 | 列数+宽度匹配 ε=0.2 | 🟢 低 |

**替代**: 使用聚类表格检测 (`ClusterTableConsumer`) 路径，更简单。
**工作量**: 完整 ~2500 行 / 仅聚类路径 ~800 行

#### B2. StrikethroughProcessor

| 组件 | 数据需求 | PDFium 获取方式 |
|------|----------|-----------------|
| 水平线检测 | LineChunk.isHorizontalLine() | `FPDFPageObj_GetType == FPDF_PAGEOBJ_PATH` → 段坐标分析 |
| 表格边框排除 | StaticContainers.tableBorders | 需先完成表格检测 |
| 笔画粗细 | LineChunk.getWidth() | `FPDFPageObj_GetBounds` 宽高 |
| 文本对齐 | TextChunk.getCenterY() | `FPDFText_GetCharBox` 取中心 Y |

5 层过滤链为纯几何计算，无外部依赖。

**工作量**: ~200 行

#### B3. TextLineProcessor

Pass 1 行构建依赖 veraPDF `countOneLineProbability()` — 需基于基线/字号/重叠自建概率模型，或用简化方案: 基线 Y 差 < fontSize×0.2。Pass 2 空白插入和 Pass 3 线艺链接为纯几何。

**工作量**: 完整 ~500 行 / 简化 ~150 行

#### B4. SpecialTableProcessor

韩文正则匹配 + 2 列表格构造。纯文本+几何。

**工作量**: ~100 行

---

### Phase C: 语义检测

#### C1. ParagraphProcessor

对齐检测 + 9 轮合并。核心 `mergeLeadingProbability()` 含复杂区间概率计算。简化方案: 首行缩进 + 行距变化。

**工作量**: 完整 ~2000 行 / 简化 ~600 行

#### C2. ListProcessor

8 种编号检测算法 (阿拉伯/罗马/字母/韩文×2/无序等)，各含独立正则+状态机。延续规则回溯 500 项。

**工作量**: ~1500 行

#### C3. HeadingProcessor

标题概率 10 系数模型 + 字体稀有度统计。简化方案: 字号 > body×1.2 && 字重 > 400 → 标题。

**工作量**: 完整 ~1500 行 / 简化 ~300 行

#### C5. CaptionProcessor

距离+字号匹配 + veraPDF `imageCaptionProbability()`。简化方案: 纯距离+字号匹配。

**工作量**: 完整 ~400 行 / 简化 ~100 行

---

### Phase D: 跨页后处理

#### D1. HeaderFooterProcessor

位置过滤 (顶部/底部1/3) + 连续/交替页重复检测 + 5 种编号模式匹配。编号检测可复用 ListProcessor。

**工作量**: ~800 行

#### D5. LevelProcessor

栈式追踪，纯算法。仅依赖前面处理器输出。

**工作量**: ~200 行

---

## 三、实体模型重建

在算法迁移前，需在 PDFium 上重建 veraPDF WCAG 的实体模型：

| 实体 | 关键字段 | PDFium 数据源 | 工作量 |
|------|----------|---------------|--------|
| `TextChunk` | value, bbox, fontSize, fontWeight, color | `FPDFText_Get*` | ~400 |
| `ImageChunk` | bbox, width, height, data | `FPDFPageObj_Image` + `GetBounds` | ~200 |
| `LineArtChunk` | bbox, path segments, stroke | `FPDFPageObj_Path` + segment API | ~300 |
| `TextLine` | TextChunk[], baseline | 同基线字符分组 | ~150 |
| `BoundingBox` | leftX, rightY, w, h | `FPDFText_GetCharBox` | ~50 |
| `TableBorder` | rows, cells, bbox | 自建 | ~300 |
| `Semantic*` | Paragraph/Heading/Caption/List | 自建 | ~200 |

**总计**: ~1600 行 C++ / ~1200 行 Rust

---

## 四、Kreuzberg 已有基础设施

项目内 `kreuzberg/crates/kreuzberg-pdfium-render/` 已提供：

| 已有组件 | 对迁移的价值 |
|----------|-------------|
| `PdfPageTextChar` (字符级 bbox/font) | ✅ 直接可用，替代 TextChunk 基础字段 |
| `PdfPageTextSegment` (文本区域) | ✅ 可作为 TextLine 基础 |
| `PdfPageImageObject` (图片对象) | ✅ 直接可用 |
| `PdfPagePathObject` (路径对象) | ✅ 可作 LineArtChunk 基础 |
| `PdfRect` (矩形) | ✅ 直接可用 |
| `PdfMatrix` (变换) | ✅ 坐标变换已支持 |
| FFI 绑定 (动态/静态/WASM) | ✅ 跨平台已支持 |

**节省工作量**: 实体模型层约 40% 可直接复用。

---

## 五、风险矩阵

| 风险项 | 级别 | 说明 |
|--------|------|------|
| PDFium 数据充分性 | 🟢 低 | 字符级 bbox/font/weight/color 均可获取 |
| ~~COS 级访问缺失~~ | 🟢 **无影响** | 版面分析不需要遍历 COS 字典，详见 [[odl-pdfium-cos-analysis]] |
| ~~原始操作符缺失~~ | 🟢 **已覆盖** | PDFium 已解析所有操作符并通过结构化 API 暴露 |
| Experimental API | 🟡 中 | `FPDFText_GetFillColor/GetFontWeight` 为 Experimental，但 unlikely to be removed |
| 实体模型重建 | 🟢 低-中 | ~1000 行，Kreuzberg 绑定可复用 40%，PDFium 已完成操作符解析 |
| veraPDF WCAG 算法重写 | 🔴 高 | 表格边框/列表编号/段落合并/标题概率 ~6000 行核心算法 |
| 参数调优 | 🔴 高 | 50+ 硬编码阈值需在目标语言 PDF 上重新验证 |
| Tagged PDF | 🟢 低 | `fpdf_structtree.h` 已完全覆盖，可跳过全部启发式 |

---

## 六、工作量估算

### 按组件汇总

| 组件 | 行数(完整) | 行数(简化) | 优先级 |
|------|-----------|-----------|--------|
| 实体模型 | 1,000 | 600 | P0 |
| ContentFilter | 600 | 400 | P0 |
| TextLineProcessor | 500 | 150 | P0 |
| TableBorderProcessor | 2,500 | 800 (聚类路径) | P1 |
| ParagraphProcessor | 2,000 | 600 | P1 |
| ListProcessor | 1,500 | 500 | P1 |
| HeadingProcessor | 1,500 | 300 | P1 |
| CaptionProcessor | 400 | 100 | P2 |
| HeaderFooterProcessor | 800 | 400 | P2 |
| StrikethroughProcessor | 200 | 200 | P2 |
| SpecialTableProcessor | 100 | 100 | P2 |
| LevelProcessor | 200 | 200 | P2 |
| **总计** | **~12,000** | **~4,800** | — |

### 分阶段策略

| 阶段 | 内容 | 行数 | 交付物 |
|------|------|------|--------|
| **P0: 数据层** | 实体模型 + ContentFilter + TextLine | ~1,600 | 字符→文本行管线 |
| **P1: 结构检测** | 表格 + 段落 + 列表 + 标题 | ~3,200 | 语义化文档结构 |
| **P2: 完善后处理** | Caption + HeaderFooter + Level + Strikethrough | ~900 | 完整版面分析 |
| **P3: Tagged PDF** | fpdf_structtree 集成 | ~500 | 结构树直接解析 |
| **P4: 输出生成** | JSON/Markdown/HTML | ~800 | 多格式输出 |

---

## 七、关键结论

1. **可行**: PDFium API 提供了字符级 bbox/font/color/weight 等全部所需数据，数据层无障碍
2. **Kreuzberg 基础设施可复用**: `kreuzberg-pdfium-render` 已有 40% 的实体模型
3. **Tagged PDF 零成本**: `fpdf_structtree.h` 对 tagged PDF 完全绕过启发式算法
4. **主要风险**: veraPDF WCAG 核心算法 (表格/列表/段落/标题) 的 6000+ 行需完全重写
5. **简化策略可大幅降低工作量**: 用规则替代概率模型，从 12,000 行降至 ~4,800 行
