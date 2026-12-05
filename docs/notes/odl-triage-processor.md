# TriageProcessor 页面分诊算法 (ODL)

> Hybrid 模式下分析页面复杂度信号，决定路由到 Java 启发式还是 AI 后端 (Docling)
> See also: [[odl-overview]], [[odl-xy-cut-plus-plus]], [[odl-table-detection]]

## 概述

TriageProcessor 是 Hybrid 模式的"调度员"——分析每页 PDF 的特征信号，决定该页由 Java 启发式处理（快速、本地）还是路由到 AI 后端（Docling，更强但更慢）。

- **来源**: `opendataloader-pdf-core/.../hybrid/TriageProcessor.java`
- **测试**: `TriageProcessorTest.java`
- **判定结果**: `TriageDecision` 枚举 — `JAVA` 或 `BACKEND`
- **设计哲学**: 保守策略 — 倾向于发送到 BACKEND
  - 简单页误判 → BACKEND（浪费算力但可接受）
  - 复杂页误判 → JAVA（丢失 AI 能力，不可接受）

---

## 信号体系（按优先级）

### Signal 0: CID 字体提取失败

| 条件 | 置信度 | 判定 |
|------|--------|------|
| replacementRatio ≥ 0.30 | 1.0 | → BACKEND |

CID 字体（亚洲字体）提取失败率高，AI 后端 OCR 能更好处理。

### Signal 1: veraPDF 表格边框

| 条件 | 置信度 | 判定 |
|------|--------|------|
| veraPDF WCAG 检测到 TableBorder | 1.0 | → BACKEND |

直接复用 veraPDF WCAG 的表格边框检测结果，表格是最可靠的路由信号。

### Signal 2: 矢量图形表格检测

| 子信号 | 阈值 | 说明 |
|--------|------|------|
| `hasGridLines` | ≥ 3 水平 + ≥ 3 垂直线 | 网格状结构 |
| `hasTableBorderLines` | ≥ 8 条总线条 | 充足的线条暗示有线表格 |
| `hasRowSeparatorPattern` | ≥ 5 次线-文-线交替 | 行分隔模式 |
| `hasAlignedShortLines` | ≥ 2 条同 X/长度 (5%容差) | 对齐短线暗示表格列 |
| `lineArtCount` | ≥ 8 line art chunks | 大量线艺元素 |

任一子信号满足 → BACKEND (置信度 0.95)

### Signal 3: 文本模式表格

| 条件 | 置信度 | 判定 |
|------|--------|------|
| tablePatternCount ≥ 3 且 hasConsecutivePatterns | 0.9 | → BACKEND |
| patternDensity ≥ 10% 且 count ≥ 2 且 (consecutive 或 count ≥ 30) | 0.9 | → BACKEND |

检测文本排列中的可疑模式：
- 反向移动（阅读顺序异常）
- 大间隙（列间空隙）
- `maxConsecutiveStreak`: 最长连续可疑模式序列

### Signal 3.5: 大图检测 (实验 005)

| 条件 | 置信度 | 判定 |
|------|--------|------|
| 面积 ≥ 11% 页面 且 宽高比 ≥ 1.75 | 0.85 | → BACKEND |

宽幅大图片通常是表格截图或图表，需要 AI 解析。

### Signal 4: 可疑文本间隙 ~~已禁用 (实验 003)~~

原逻辑: 同一基线上的文本块之间间隙 > 3 倍文字高度。
**禁用原因**: 导致 19 个误报 (false positives)。

### Signal 5: 高线条密度

| 条件 | 置信度 | 判定 |
|------|--------|------|
| lineToTextRatio > 0.3 | 0.8 | → BACKEND |

线条密集页面暗示表格或复杂版面。

### Signal 6: 网格模式检测 ~~已禁用 (实验 004D)~~

原逻辑: ≥ 5 对齐线组 + 大间隙 (gridGapMultiplier × 文字高度)。
**禁用原因**: 导致 12 个误报。

### 默认: JAVA 快速路径

无信号命中 → JAVA (置信度 0.9)

---

## SignalAccumulator 信号采集

在单次遍历中采集所有信号（避免多轮扫描开销）：

| 采集项 | 说明 |
|--------|------|
| `lineChunkCount` / `textChunkCount` | 基础内容计数 |
| `lineToTextRatio` | 线条与文本比例 |
| `horizontalLineCount` / `verticalLineCount` | 水平/垂直线条计数 |
| `alignedLineGroups` | 对齐基线的文本组 |
| `tablePatternCount` / `patternDensity` | 可疑文本模式 |
| `maxConsecutiveStreak` | 最长连续模式 |
| `largeImageRatio` / `largeImageAspectRatio` | 最大图像面积/宽高比 |
| `replacementRatio` | CID 替换字符比率 |

---

## TriageThresholds 配置类

```java
public static class TriageThresholds {
    double lineRatioThreshold = 0.3;          // 线条密度阈值
    int alignedLineGroupsThreshold = 5;       // 对齐线组阈值 (从 3 调高)
    double gridGapMultiplier = 3.0;           // 网格间隙倍数
}
```

### 常量参数

| 参数 | 值 | 用途 |
|------|----|------|
| `MIN_LARGE_IMAGE_RATIO` | 0.11 | 图像面积 ≥ 11% 页面 |
| `MIN_IMAGE_ASPECT_RATIO` | 1.75 | 宽高比阈值 (宽图) |
| `BASELINE_EPSILON` | 0.1 | 基线对齐容差 |
| `LINE_LENGTH_TOLERANCE` | 0.05 | 线段长度匹配容差 5% |
| `MIN_CONSECUTIVE_PATTERNS` | 2 | 最短连续可疑模式 |

---

## 边界情况处理

| 场景 | 处理 |
|------|------|
| 多栏布局 | 过滤多栏干扰信号 |
| 连续模式验证 | 避免偶然模式误判 |
| 替换字符统计 | 精确计算 CID 失败率 |
| 宽高比计算 | 区分图表与装饰图 |
| 线段长度容差 | 5% 容差允许轻微不对齐 |

---

## 与 Hybrid 模式的关系

```
PDF 文档
  → 逐页处理
  → TriageProcessor 分析每页
  ├── 简单页 → JAVA 启发式（本地、快速）
  └── 复杂页 → BACKEND AI（Docling FastAPI、更强）
```

### Hybrid 模式选项

| 模式 | 行为 |
|------|------|
| `auto` | TriageProcessor 自动分诊（默认）|
| `full` | 所有页面都走 BACKEND（跳过分诊）|

---

## 迭代历史

| 实验 | 状态 | 说明 |
|------|------|------|
| 003 | **禁用** | 可疑文本间隙检测，19 个 FP |
| 004D | **禁用** | 网格模式检测，12 个 FP |
| 005 | **启用** | 大图检测 (面积 + 宽高比) |
| — | **启用** | alignedLineGroups 阈值从 3 → 5 |
