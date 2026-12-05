# ODL 跨页处理器详解 (Phase D)

> HeaderFooter / NeighborLists / NeighborTables / Level 四个跨页后处理器完整算法
> See also: [[odl-java-pipeline]], [[odl-content-filtering]]

## D1. HeaderFooterProcessor — 页眉页脚

**来源**: `HeaderFooterProcessor.java`

### 位置过滤

| 区域 | 条件 | 说明 |
|------|------|------|
| 页眉 | `bottomY < pageHeight × 2/3` | 顶部 1/3 区域 |
| 页脚 | `topY > pageHeight / 3` | 底部 1/3 区域 |

### 重复检测算法

1. 逐页逐元素递增比较（先比第 1 个元素，再比第 1+2 个...）
2. 同时检测连续页（N vs N+1）和交替页（N vs N+2）
3. 匹配条件:
   - 相同包围盒位置 (`areSameBoundingBoxesExcludingPages`)
   - 相同字号 (`NodeUtils.areCloseNumbers`)
   - 相同文本内容 OR 列表编号模式匹配

### 编号模式检测

复用 veraPDF WCAG 5 种列表编号算法:
- `ArabicNumbersListLabelsDetectionAlgorithm`（含页眉页脚特殊模式）
- `RomanNumbersListLabelsDetectionAlgorithm`
- `AlfaLettersListLabelsDetectionAlgorithm1` / `2`
- `KoreanLettersListLabelsDetectionAlgorithm`

### 结果处理

- 匹配内容 → `SemanticHeaderOrFooter` (type=HEADER/FOOTER)
- 从页面正文移除，作为独立语义对象输出

---

## D2. ListProcessor.checkNeighborLists()

链接跨页边界中断的列表。当列表在页末未结束时，检测下一页开头是否为同一列表的延续。

---

## D3. TableBorderProcessor.checkNeighborTables()

### 跨页表格合并条件

| 条件 | 阈值 |
|------|------|
| 列数相同 | — |
| 表格总宽相似 | `NEIGHBOUR_TABLE_EPSILON = 0.2` |
| 每列宽度相似 | 同上 epsilon |

满足则设置 `previousTable.setNextTable()` / `currentTable.setPreviousTable()` 双向链接。

---

## D4. HeadingProcessor.detectHeadingsLevels()

跨页分析标题层级关系。详见 [[odl-heading-list-paragraph]]

---

## D5. LevelProcessor — 统一层级结构

**来源**: `LevelProcessor.java`

### 栈式追踪算法

1. 初始空栈 `Stack<LevelInfo>`
2. 遍历所有页所有对象:
   - Heading: H1 + 首次 → "Doctitle"，其他 → "Subtitle"
   - List: `ListLevelInfo(commonPrefix, numberingStyle, maxFontSize)`
   - Table: `TableLevelInfo`（排除 text block）
   - Bullet: `TextBulletLevelInfo` 或 `LineArtBulletLevelInfo`
3. 栈操作:
   - 匹配已有 level → 复用索引，弹出更高层
   - 无匹配 → push 新 level
   - level = stack.size() + 1

### LevelInfo 类型

| 类型 | 标识字段 |
|------|----------|
| `ListLevelInfo` | commonPrefix, numberingStyle, maxFontSize |
| `TableLevelInfo` | 仅基类 left/right 坐标 |
| `TextBulletLevelInfo` | label, labelRegex, maxFontSize |
| `LineArtBulletLevelInfo` | bullet (LineArtChunk), maxFontSize |

基类: `left`, `right`, `X_GAP_MULTIPLIER = 0.3`

### 全局状态

`isDocTitleSet` — 跟踪文档标题是否已分配（防止多个 Doctitle）
