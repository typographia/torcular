# veraPDF WCAG 表格边框检测算法

> TableBorder / TableBorderCell / TableBorderRow / ClusterTableConsumer 完整分析
> See also: [[verapdf-wcag-algorithms]], [[odl-table-detection]]

## 核心入口

`LinesPreprocessingConsumer.findTableBorders()` — 文档预处理阶段调用，结果存入 `StaticContainers.tableBordersCollection`。

## 边框检测路径

### 路径 1: LinesPreprocessingConsumer (边框线检测)

```
PDF 页面对象
  → 枚举所有路径对象 (FPDF_PAGEOBJ_PATH)
  → 筛选水平/垂直线段
  → 构建网格交叉点
  → 识别封闭矩形区域
  → 合并为 TableBorder(rows, columns)
  → 检测合并单元格 (rowspan/colspan)
```

### 路径 2: ClusterTableConsumer (空间聚类)

不依赖边框线，基于文本空间分布：

```
TextChunk → splitTextChunkByWhiteSpaces
  → 每个 word → SemanticTextNode
  → TableToken(textChunk, semanticTextNode)
  → 空间聚类 (X/Y 距离 + 字号相似度)
  → 聚类结果 → TableBorder
```

**迁移建议**: 优先实现此路径，算法更简单且不依赖线段检测。

## TableBorderCell

| 字段 | 类型 | 说明 |
|------|------|------|
| `rowNumber` | int | 行号 |
| `colNumber` | int | 列号 |
| `rowSpan` | int | 行合并数 (默认 1) |
| `colSpan` | int | 列合并数 (默认 1) |
| `contents` | List\<IObject\> | 单元格内对象 |
| `boundingBox` | BoundingBox | 边界坐标 |

### 跨列文本拆分

```java
TextChunk getTextChunkPartForRange(TextChunk chunk, double leftX, double rightX) {
    Integer start = chunk.getSymbolStartIndexByCoordinate(leftX);
    Integer end = chunk.getSymbolEndIndexByCoordinate(rightX);
    return TextChunk.getTextChunk(chunk, start, end);
}
```

一条 TextChunk 跨多列时，按列 X 边界切分为多个子 TextChunk。

## TableStructureNormalizer (ODL 自身, ~300 行)

### 触发条件

- 非 textBlock 表格
- 行数 ≤ `MAX_UNDERSEGMENTED_ROWS = 2`
- 列数 ≥ `MIN_UNDERSEGMENTED_COLUMNS = 3`
- 密集列数 ≥ 2 (`MIN_UNDERSEGMENTED_TEXT_LINES = 8` 行)

### 阈值

| 参数 | 值 | 用途 |
|------|----|------|
| `MAX_UNDERSEGMENTED_ROWS` | 2 | 最大欠分割行 |
| `MIN_UNDERSEGMENTED_COLUMNS` | 3 | 最小列数 |
| `MIN_UNDERSEGMENTED_TEXT_LINES` | 8 | 密集列最小行 |
| `OVERSIZED_CELL_LINE_COUNT` | 4 | 过大单元格 |
| `ROW_BAND_EPSILON_RATIO` | 0.6 | 行带 epsilon 比率 |
| `ROW_BAND_ASSIGNMENT_EPSILON` | 6.0 | 内容分配容差 |
| `ROW_ORDER_EPSILON` | 1.5 | 行序验证 |

### 规范化流程

1. **收集列快照** (ColumnSnapshot): 每列内容 + 文本行
2. **检测行带** (RowBand): 按 Y 坐标分组文本行
3. **重建表格**: 新 TableBorder(rowBands.size, originalColumns)
4. **质量检查**: 更多非空行 && 不减少列 && 单调行序

### 跨页表格合并

`checkNeighborTables()`:
- 列数相同
- 总宽差 < `NEIGHBOUR_TABLE_EPSILON = 0.2`
- 每列宽度差 < 同上 epsilon
- 满足 → 双向链接 `prev.setNextTable(next)`

## 迁移评估

**风险**: 🔴 高
**完整**: ~2,500 行 (含 LinesPreprocessingConsumer 重写)
**简化**: ~800 行 (仅 ClusterTableConsumer 路径)
**核心难点**: 线段→网格→封闭区域 的几何算法
