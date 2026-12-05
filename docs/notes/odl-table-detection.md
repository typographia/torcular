# 表格检测算法 (ODL)

> OpenDataLoader PDF 的多策略表格识别 — 边框法 + 聚类法 + 结构归一化
> See also: [[odl-xy-cut-plus-plus]], [[kreuzberg-table-detection]]

## 概述

ODL 提供三套表格检测策略，覆盖有线表格、无线表格和分割不当的表格。
基于 veraPDF 的 WCAG 算法构建，后处理用启发式修复。

---

## 1. Border 方法（默认）

- **来源**: `TableBorderProcessor.java`
- **原理**: 基于 veraPDF WCAG 算法检测到的 TableBorder

### 处理流程

```
1. 获取 veraPDF 检测的 TableBordersCollection
2. 将内容对象分配到表格单元格
3. 分裂跨单元格的文本块
4. 递归处理嵌套表格（最深 10 层）
5. 处理邻居表格（相邻同结构表格合并）
```

### 关键参数

| 参数 | 值 | 说明 |
|------|-----|------|
| `LINE_ART_PERCENT` | 0.9 | 线条艺术判定阈值 |
| `NEIGHBOUR_TABLE_EPSILON` | 0.2 | 邻居表格距离容差 |
| `MAX_NESTED_TABLE_DEPTH` | 10 | 最大嵌套深度（防栈溢出）|

### 文本分裂

当文本块跨越多个单元格时：
1. 按单元格边界切割文本
2. 保留表格前后文本
3. 单元格内文本分别处理

### 嵌套表格

- Thread-local 深度跟踪
- 超过 10 层自动终止（防 StackOverflow）
- 递归应用全部布局处理器到单元格内容

---

## 2. Cluster 方法

- **来源**: `ClusterTableProcessor.java`
- **原理**: 基于空间聚类识别表格结构

### 处理流程

```
1. 创建 ClusterTableConsumer
2. 将文本块转为 TableToken 对象
3. Consumer 通过空间关系识别表格聚类
4. 聚类 → TableBorder 转换
```

### 适用场景

- 无线表格（无边框线的表格）
- 文本对齐暗示的表格结构
- 混合有线/无线表格

### 当前限制

- 仅支持文本聚类（图片处理已注释）
- 作为 `--table-method cluster` 选项启用

---

## 3. SpecialTableProcessor（韩文表格）

- **来源**: `SpecialTableProcessor.java`

### 检测模式

```
正则: \\(?(수신|경유|제목)\\)?.*
匹配: 수신(收件), 경유(经由), 제목(标题)
```

### 处理逻辑

1. 扫描匹配韩文表格标题的行
2. 匹配行创建为 2 列表格
3. 无冒号 → 单单元格行
4. 有冒号 → 两单元格行

---

## 4. TableStructureNormalizer — 结构归一化

- **来源**: `TableStructureNormalizer.java`
- **用途**: 修复分割不当的表格（行过少但列多内容多）

### 触发条件

全部满足才触发:
- 行数 ≤ 2
- 列数 ≥ 3
- 文本行数 ≥ 8

### 归一化算法

```
1. 列快照 (Column Snapshots)
   → 按垂直条带收集内容分布

2. 行带检测 (Row Bands)
   → 水平方向归并内容

3. 质量评估
   → 对比原始 vs 重建表格质量
   指标: 非空行/列数、行序单调性

4. 重建
   → 用更好的结构替换原表格
```

### 关键参数

| 参数 | 值 | 说明 |
|------|-----|------|
| `MAX_UNDERSEGMENTED_ROWS` | 2 | 最大欠分割行数 |
| `MIN_UNDERSEGMENTED_COLUMNS` | 3 | 最少列数 |
| `MIN_UNDERSEGMENTED_TEXT_LINES` | 8 | 最少文本行数 |
| `ROW_BAND_EPSILON_RATIO` | 0.6 | 行对齐容差 |
| `OVERSIZED_CELL_LINE_COUNT` | 4 | 过大单元格判定 |

---

## AbstractTableProcessor 基类

提供共享的表格检测基础设施:

| 方法 | 功能 |
|------|------|
| `getPagesWithPossibleTables()` | 检测可疑文本块模式 |
| `processTables()` | 主表格处理入口 |

### 基类参数

| 参数 | 值 |
|------|-----|
| `Y_DIFFERENCE_EPSILON` | 0.1 |
| `X_DIFFERENCE_EPSILON` | 3 |
| `TABLE_INTERSECTION_PERCENT` | 0.01 |

---

## 处理管线中的位置

```
ContentFilter → TriageProcessor
  → ClusterTableProcessor (如果 table-method=cluster)
  → TableBorderProcessor (默认或之后)
  → SpecialTableProcessor (韩文表格)
  → TableStructureNormalizer (修复)
  → HeaderFooter → List → Paragraph → Heading
```

表格检测在版面分析的**早期**执行，为后续处理器提供结构化数据。
