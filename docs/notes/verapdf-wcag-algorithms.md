# veraPDF WCAG 核心算法深度分析

> ODL 依赖的 veraPDF WCAG 4 大核心算法完整分析
> See also: [[odl-pdfium-migration]], [[odl-java-pipeline]], [[verapdf-wcag-table]], [[verapdf-wcag-list]], [[verapdf-wcag-merge]], [[verapdf-wcag-heading]]

## 概述

ODL 直接使用 veraPDF WCAG (`org.verapdf.wcag.algorithms`) 的算法，无中间层。这 4 个模块合计 ~7500 行 Java，是迁移到 PDFium 的最高风险项。

---

## 综合迁移工作量

| 算法 | 完整行数 | 简化行数 | 核心难点 | 详情 |
|------|---------|---------|----------|------|
| TableBorder | ~2,500 | ~800 (聚类) | 线段→网格→封闭区域 | [[verapdf-wcag-table]] |
| ListLabels (8种) | ~1,500 | ~800 (前4种) | 8 套正则+状态机 | [[verapdf-wcag-list]] |
| ChunksMerge | ~2,000 | ~600 (3轮) | 9 轮渐进合并策略 | [[verapdf-wcag-merge]] |
| HeadingProb | ~1,500 | ~300 (规则) | 10 系数+稀有度统计 | [[verapdf-wcag-heading]] |
| **合计** | **~7,500** | **~2,500** | — | — |

### 简化策略建议

| 算法 | 简化方案 | 精度损失 |
|------|---------|---------|
| TableBorder | 仅用聚类路径，跳过边框检测 | 有线表格精度下降 |
| ListLabels | 仅实现 Arabic + Bullet + Alfa + Roman | 韩文文档不支持 |
| ChunksMerge | 仅保留 JUSTIFY + LEFT + 兜底 3 轮 | 居中/右对齐段落合并不准 |
| HeadingProb | 字号+字重规则替代概率模型 | 多字号文档标题识别率下降 |

### 关键阈值汇总

| 常量 | 值 | 来源 | 用途 |
|------|----|------|------|
| `HEADING_PROBABILITY` | 0.75 | HeadingProcessor | 标题判定 |
| `ONE_LINE_PROBABILITY` | 0.75 | TextLineProcessor | 同行判定 |
| `DIFFERENT_LINES_PROBABILITY` | 0.75 | ParagraphProcessor | 段落合并 |
| `LIST_ITEM_PROBABILITY` | 0.70 | ListProcessor | 列表项延续 |
| `MAX_LIST_INTERVAL_LOOKBACK` | 500 | ListProcessor | 最大回溯 |
| `MAX_NESTED_TABLE_DEPTH` | 10 | TableBorderProcessor | 嵌套深度 |
| `NEIGHBOUR_TABLE_EPSILON` | 0.2 | TableBorderProcessor | 跨页表格 |
| `LINE_ART_PERCENT` | 0.9 | TableBorderProcessor | 线艺交集率 |
| `fontSizeRarityBoost` | 0.5 | TextNodeStatistics | 字号稀有度 |
| `fontWeightRarityBoost` | 0.3 | TextNodeStatistics | 字重稀有度 |
| Alignment delta | `fontSize × 0.2` | ParagraphProcessor | 对齐容差 |
