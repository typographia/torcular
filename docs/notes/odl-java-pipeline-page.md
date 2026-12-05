# ODL 页内处理器详解 (Phase B)

> TableBorder / Strikethrough / TextLine / SpecialTable 四个页内处理器的完整算法
> See also: [[odl-java-pipeline]], [[odl-table-detection]]

## B1. TableBorderProcessor — 表格边框

**来源**: `TableBorderProcessor.java`

1. 从 `StaticContainers.getTableBordersCollection()` 获取 veraPDF WCAG 检测到的表格
2. 嵌套深度保护: `ThreadLocal<Integer>` 计数器，`MAX_NESTED_TABLE_DEPTH = 10`
3. 内容映射: 将 `TextChunk`/`LineArtChunk` 分配到对应单元格
   - 跨单元格 TextChunk 按 X 坐标拆分 (`getTextChunkPartForRange`)
   - 线艺与单元格交集阈值: `LINE_ART_PERCENT = 0.9`
   - 表格前后剩余文本保留为独立内容
4. 结构规范化 (`TableStructureNormalizer`):

| 参数 | 值 | 用途 |
|------|----|------|
| `MAX_UNDERSEGMENTED_ROWS` | 2 | 最大欠分割行数 |
| `MIN_UNDERSEGMENTED_COLUMNS` | 3 | 最小欠分割列数 |
| `MIN_UNDERSEGMENTED_TEXT_LINES` | 8 | 密集列最小文本行 |
| `OVERSIZED_CELL_LINE_COUNT` | 4 | 过大单元格阈值 |
| `ROW_BAND_EPSILON_RATIO` | 0.6 | 行带 epsilon 比率 |
| `ROW_ORDER_EPSILON` | 1.5 | 行序验证容差 |

5. 规范化流程: 收集列快照 → 收集行带 → 重建表格 → 质量检查
   - 更多非空行
   - 不减少列数
   - 单调行序
   - 更少过大单元格

---

## B2. StrikethroughProcessor — 删除线（可选）

**来源**: `StrikethroughProcessor.java`

**五层过滤链**:

| 层 | 条件 | 阈值 |
|----|------|------|
| 1. 表格边框排除 | `isTableBorderLine(line)` | 属于表格则跳过 |
| 2. 粗细过滤 | `line.getWidth() / textHeight` | > `1.3` 则拒绝 |
| 3. 垂直对齐 | `|lineY - textCenterY|` | 容差 = `textHeight × 0.2` |
| 4. 水平覆盖 | `overlapWidth / textWidth` | < `0.8` 则拒绝 |
| 5. 宽度比 | `lineWidth / textWidth` | > `1.5` 则拒绝 |

- 每条水平线最多匹配 1 个 TextChunk
- 匹配文本包裹 `~~` markdown，设置 `isStrikethroughText` 防重
- 典型删除线粗细 ≈ 0.04× 文字高度；>1.3× 为背景填充

---

## B3. TextLineProcessor — 文本行聚合

**来源**: `TextLineProcessor.java`

### Pass 1 — 行构建

- 遍历内容流中的 TextChunk
- 调用 veraPDF `ChunksMergeUtils.countOneLineProbability()` 计算同行概率
- 阈值: `ONE_LINE_PROBABILITY = 0.75`
- 分行条件: `概率 < 0.75` 或 `hiddenText` 状态变化

### Pass 2 — 空白插入

- 按 `leftX` 排序 TextChunk（`TEXT_CHUNK_COMPARATOR`）
- 间隙阈值: `fontSize × TextChunkUtils.TEXT_LINE_SPACE_RATIO`
- 间隙处或原始空白后插入空格 Chunk，保持文本间距

### Pass 3 — 线艺项目符号链接

- 条件 1: `lineArt.getRightX() ≤ textLine.getLeftX()`（符号在左侧）
- 条件 2: `lineArt.height < LIST_LABEL_HEIGHT_EPSILON × textLine.height`（高度相近）
- 满足则设置 `connectedLineArtLabel`

---

## B4. SpecialTableProcessor — 特殊表格

**来源**: `SpecialTableProcessor.java`

- 正则: `\(?(수신|경유|제목)\)?.*` 匹配韩文公文关键词
- 收集连续匹配行 → 构造 `TableBorder(rows × 2列)`
- 有冒号行: 按冒号拆分为两个 `TableBorderCell`
- 无冒号行: 单元格合并两列 (colspan=2)
- 最终调用 `TableBorderProcessor.normalizeAndProcessTableBorder()` 归一化
