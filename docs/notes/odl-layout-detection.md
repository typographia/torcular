# ODL 版面识别算法深度分析

> OpenDataLoader PDF 的版面/布局识别全流程

- **来源**: opendataloader-pdf + veraPDF WCAG algorithms
- **论文参考**: arXiv:2504.10258 (XY-Cut++)

## 处理管线总览

```
PDF 文件
  │
  ├─ veraPDF 解析 ──▶ COS 对象 / PD 页面
  │
  ├─ ContentFilterProcessor ──▶ 去重/去装饰/去背景
  │
  ├─ TriageProcessor ──▶ 页面复杂度判断 → Java/AI 路由
  │
  ├─ XY-Cut++ Sorter ──▶ 阅读顺序排列
  │
  ├─ TableBorderProcessor ──▶ 边框法表格检测
  │   ClusterTableProcessor ──▶ 聚类法表格检测
  │   SpecialTableProcessor ──▶ 韩文特殊表格
  │
  ├─ HeadingProcessor ──▶ 标题检测 + 层级分配
  │
  ├─ ListProcessor ──▶ 有序/无序列表检测
  │
  ├─ ParagraphProcessor ──▶ 段落合并（9 轮）
  │
  └─ HeaderFooterProcessor ──▶ 页眉页脚检测
```

---

## 1. ContentFilterProcessor — 内容过滤

**源文件**: `ContentFilterProcessor.java`, `TextProcessor.java`

### 11 步过滤管线

| 步骤 | 方法 | 阈值/参数 | 说明 |
|------|------|----------|------|
| 1 | `removeSameTextChunks` | 交集 > 50%, 宽高差 < 0.0001 | 去除重复文本块 |
| 2 | `removeNullObjectsFromList` | — | 清理空引用 |
| 3 | `removeTextDecorationImages` | top: 0.3h, bottom: 0.1h, left: 0.1h, right: 1.5h | 去除文本装饰图片 |
| 4 | `filterTinyText` (可选) | height ≤ 1.0pt | 过滤微小文本 |
| 5 | `filterOutOfPageContents` (可选) | 页面边界 | 过滤页外内容 |
| 6 | `mergeCloseTextChunks` | 距离 ≤ 0.1 × height | 合并相邻同样式文本 |
| 7 | `trimTextChunksWhiteSpaces` | — | 去首尾空白 |
| 8 | `splitTextChunksByWhiteSpaces` | — | 按空白字符拆分 |
| 9 | 替换字符率检测 | U+FFFD ≥ 30% → 警告 | CID 字体质量检测 |
| 10 | `replaceUndefinedCharacters` | — | 替换 U+FFFD |
| 11 | `processBackgrounds` | w > 0.5×pageW && h > 0.1×pageH 或反向 | 去除背景矩形 |

### 背景检测公式

```
isBackground = (width > 0.5 * pageWidth AND height > 0.1 * pageHeight)
            OR (width > 0.1 * pageWidth AND height > 0.5 * pageHeight)
```

检测大的水平/垂直矩形为背景装饰线框。

---

## 2. TriageProcessor — 页面分流

**源文件**: `TriageProcessor.java`

### 6 类信号

| 信号类别 | 检测内容 | 权重倾向 |
|---------|---------|---------|
| CID 字体失败 | ToUnicode 映射缺失 | → AI 后端 |
| 表格边框 | veraPDF WCAG 检测到的表格边框 | → AI 后端（最强信号） |
| 矢量图形 | LineArtChunk 数量/面积 | → AI 后端 |
| 文本模式 | 正则匹配特定模式 | → AI 后端 |
| 大图 | ImageChunk 面积占比 | → AI 后端 |
| 线密度 | 线条数量/密度 | → AI 后端 |

### 决策逻辑

- **保守偏向 BACKEND (AI)**：宁可多路由到 AI 也不要遗漏复杂页面
- `auto` 模式：TriageProcessor 自动判断
- `backend` 模式：全部路由到 AI
- `default` 模式：全部用 Java 启发式

---

## 3. XY-Cut++ 阅读顺序

**源文件**: `XYCutPlusPlusSorter.java`

### 核心参数

| 参数 | 值 | 说明 |
|------|-----|------|
| `DEFAULT_BETA` | 2.0 | 跨布局元素宽度阈值倍数 |
| `DEFAULT_DENSITY_THRESHOLD` | 0.9 | 密度比高于此值优先水平切割 |
| `OVERLAP_THRESHOLD` | 0.1 | 最小水平重叠比（相对较窄框） |
| `MIN_OVERLAP_COUNT` | 2 | 被认定为跨布局元素至少重叠 2 个其他元素 |
| `MIN_GAP_THRESHOLD` | 5.0 pt | 最小间隙，小于此不执行切割 |
| `NARROW_ELEMENT_WIDTH_RATIO` | 0.1 | 宽度 < 10% 区域宽的元素视为离群值 |

### 4 阶段流程

#### Phase 1: 识别跨布局元素 (`identifyCrossLayoutElements`)

```
if objects.count < 3 → 跳过
threshold = beta × maxWidth
for each obj:
    if obj.width >= threshold AND hasMinimumOverlaps(obj, objects, 2):
        mark as cross-layout
remove cross-layout from working set
```

- `hasMinimumOverlaps`：检查对象水平方向与至少 N 个其他对象重叠 ≥ 10%
- 效果：标题行、跨栏图片等被提取出来单独处理

#### Phase 2: 计算密度比 (`computeDensityRatio`)

```
regionArea = boundingBox(allObjects).area
totalArea = sum(obj.boundingBox.area)
densityRatio = min(1.0, totalArea / regionArea)
```

- densityRatio > 0.9 → 优先水平切割（文字密集，先分行）
- densityRatio ≤ 0.9 → 优先垂直切割（文字稀疏，先分列）

#### Phase 3: 递归分割 (`recursiveSegment`)

```
function recursiveSegment(objects, region):
    hCut = findBestHorizontalCut(objects)  // 投影法：按 Y 排序，找最大间隙
    vCut = findBestVerticalCut(objects)    // 投影法：按 X 排序，找最大间隙
    
    // 过滤窄离群值（页码、脚注标记桥接列间距）
    if vCut.gap < MIN_GAP_THRESHOLD and objects.count >= 3:
        filter objects with width < 0.1 × regionWidth
        retry vertical cut
    
    // 选择切割方向
    if both valid: choose direction with larger gap
    if one valid: use it
    if neither valid: sortByYThenX (fallback)
    
    // 安全检查
    if split produces only 1 group: fallback to sortByYThenX
    
    // 递归
    recurse into each subgroup
```

- 水平切割：按 Y 坐标排序对象，找相邻对象间的最大垂直间隙
- 垂直切割：按 X 坐标排序，找相邻对象间的最大水平间隙
- 窄元素过滤：避免页码等窄元素桥接列间距导致漏切

#### Phase 4: 合并跨布局元素 (`mergeCrossLayoutElements`)

```
sort cross-layout elements by Y (top to bottom)
merge-sort interleaving with main list by topY
```

---

## 4. 标题检测 — HeadingProcessor

**源文件**: `HeadingProcessor.java`, `TextNodeStatistics.java`
**veraPDF 依赖**: `NodeUtils.java`

### 核心参数

| 参数 | 值 | 说明 |
|------|-----|------|
| `HEADING_PROBABILITY` | 0.75 | 标题概率阈值 |
| `HEADING_SIZE_FACTOR` | 1.5 | 字号需为邻居 1.5 倍才获额外加成 |
| 主字体字号范围 | [10.0, 13.0] pt | 判定为 body text 的字号 |
| 标题字号范围 | [10.0, 32.0] pt | 判定为 heading 的字号 |
| 字号稀有度乘数 | 0.5 | 越稀有越大加成 |
| 主字体字重范围 | [395, 405] | 正常体（400=normal） |
| 标题字重范围 | [400, 900] | 400-900（normal-bold-black） |
| 字重稀有度乘数 | 0.3 | 越稀有越大加成 |

### 评分函数（10 系数模型）

```
score = baseProbability(from NodeUtils)
      + fontSizeRarity × 0.5
      + fontWeightRarity × 0.3
      + (if bulleted) 0.1
```

#### NodeUtils.headingProbability — 与邻居比较

**同字体参数** (7 个): `{0.55, 0.15, 0.55, 0.4, 0.5, 0.15, 0.1}`
**异字体参数** (7 个): `{0.46, 0.1, 0.4, 0.23, 0.35, 0.1, 0.1}`

| 维度 | 同字体权重 | 异字体权重 | 判定逻辑 |
|------|-----------|-----------|---------|
| 字重更大 | +0.55 | +0.46 | weight > neighbor + ε |
| 字重更小 | −0.15 | −0.10 | neighbor weight > mine + ε |
| 字号大很多 | +0.55 | +0.40 | size > neighbor.maxSize + ε |
| 字号小很多 | −0.40 | −0.23 | neighbor.maxSize > mine + ε |
| 字号稍大 | +0.50 | +0.35 | size > neighbor.size + ε |
| 字号稍小 | −0.15 | −0.10 | neighbor.size > mine + ε |
| 颜色不同 | +0.10 | +0.10 | textColor ≠ neighborColor |
| 全大写 | +0.25 | +0.25 | ALL CAPS vs neighbor not |
| 全大写(反) | −0.20 | −0.20 | neighbor ALL CAPS vs mine not |
| 行数惩罚 | max(0, 1−0.0291×(lines−1)²) | — | 单行=1.0, 7行≈0.0 |

#### DataLoader 专用加成

| 信号 | 加成 |
|------|------|
| 整行宽度 | +0.3 |
| 行首位置 | +0.05 |
| 非首非尾 | −0.1 |
| 阿拉伯数字开头 | +0.15 |
| 初始标题节点 | +0.27 |
| 跨页惩罚 | −0.5 |
| 字号 ≥ 1.5×邻居 | +0.2 (额外) |
| 垂直间距 ≥ 0.5×自身高度 | +0.2 |

### 层级分配

1. 按 TextStyle（编码字体属性+颜色）分组到 TreeMap
2. 按 TreeMap 键排序（自然序）
3. 每个 distinct TextStyle 分配递增层级（从 1 开始）
4. 无颜色信息的标题：找字号最近的层级

### 稀有度计算 (ModeWeightStatistics)

```
1. 统计每个字号/字重的出现频率
2. 找出 mode（最频繁值，限定在主范围 [10,13]/[395,405]）
3. 收集所有 > mode 且在标题范围内的值，升序排列
4. boost = (index+1) / n  (越稀有越高的 boost)
5. 最终加成 = boost × 0.5(字号) 或 × 0.3(字重)
```

---

## 5. 段落检测 — ParagraphProcessor

**源文件**: `ParagraphProcessor.java`
**veraPDF 依赖**: `ChunksMergeUtils.java`

### 核心参数

| 参数 | 值 | 说明 |
|------|-----|------|
| 合并概率阈值 | 0.75 | 低于此值不合并 |
| 行距比范围 (DataLoader) | [0.7, 2.2] | baseline/fontSize 合法范围 |
| 部分行距范围 | [0.2, 1.5] | 跨块合并时的行距 |
| 块间基线差倍数 | 1.3 | 最大允许 max(baseline_diff) × 1.3 |
| 紧密块间倍数 | 1.05 | close-lines 检查时的更严倍数 |
| 字号差异阈值 | [0.95, 3.97] | 比率阈值 + 绝对差阈值 |
| 对齐检测 delta | maxFontSize × 0.2 | 判定对齐方式的容差 |
| 块内对齐 delta | maxFontSize × 0.00013 | 块内行的对齐容差（极紧） |

### 9 轮合并管线

每轮采用贪心策略：从左到右扫描，当前块与输出列表末尾块比较，满足条件则合并。

| 轮次 | 名称 | 对齐类型 | 条件 |
|------|------|---------|------|
| 1 | 两端对齐段落 | JUSTIFY | 对齐=JUSTIFY + 同字号 + prob>0.75 |
| 2 | 两端对齐首尾行 | — | 首行=RIGHT + 下块=JUSTIFY 或 末行=LEFT + 上块=JUSTIFY |
| 3 | 左对齐(同样式) | LEFT | 同样式 + 同字号 + 非列表项 + prob>0.75 |
| 4 | 左对齐(不同样式) | LEFT | 忽略样式差异，其余同上 |
| 5 | 左对齐首行 | — | 单行 + prob>0.75 + X 范围重叠 + 同字号 |
| 6 | 两行段落 | — | 均为单行 + prob>0.75 + 缩进模式(prev.right ≥ next.right) |
| 7 | 居中段落 | CENTER | 同字号 + prob>0.75 |
| 8 | 右对齐段落 | RIGHT | 均单行或已 RIGHT + 同字号 + prob>0.75 |
| 9 | 兜底合并 | — | 相近样式 + prob>0.75 + X重叠 + 同字号 |

### 对齐检测逻辑

```
delta = maxFontSize × 0.2

if |leftX₁ - leftX₂| ≤ delta AND |rightX₁ - rightX₂| ≤ delta → JUSTIFY
if |leftX₁ - leftX₂| ≤ delta AND rightX 不匹配 → LEFT
if |rightX₁ - rightX₂| ≤ delta AND leftX 不匹配 → RIGHT
if |centerX₁ - centerX₂| ≤ delta → CENTER
else → null
```

### 行距概率函数

```
getUniformProbability(point, [low, high], tolerance):
    if low ≤ point ≤ high → 1.0
    if point < low - tolerance OR point > high + tolerance → 0.0
    else → 线性插值 [0.0, 1.0]
```

对 DataLoader 模式：`[low, high] = [0.7, 2.2]`（行距/fontSize 比值）

---

## 6. 列表检测 — ListProcessor

**源文件**: `ListProcessor.java`
**veraPDF 依赖**: `ListLabelsUtils.java`, `ListLabelsDetectionAlgorithm.java`

### 核心参数

| 参数 | 值 | 说明 |
|------|-----|------|
| 列表项概率 | 0.7 | 续行行距概率阈值 |
| 基线差倍数 | 1.2 | label→current / current→next 比值上限 |
| X 间距比 | 0.3 | maxXGap = fontSize × 0.3 |
| 最大回溯 | 500 | 匹配 TextLine 到已有区间的最大回溯数 |
| 行距范围 | [0.7, 2.2] | 续行判定的行距/fontSize 范围 |

### 支持的编号样式（8 种算法）

| 样式 | 示例 | 检测方式 |
|------|------|---------|
| 阿拉伯数字 | 1, 2, 3 | 数字递增序列 |
| 圆圈阿拉伯 | ①②③ | Unicode 圆圈数字 |
| 大写英文字母 | A, B, C | 字母递增 |
| 小写英文字母 | a, b, c | 字母递增 |
| 大写罗马 | I, II, III | 罗马数字解析 |
| 小写罗马 | i, ii, iii | 罗马数字解析 |
| 韩文字母 | 가, 나, 다 | 韩文字符序列 |
| 无序 | •, -, ★ | 20+ 种 bullet 字符 |

### 支持的 bullet 字符

`-`, • (U+2022), ● (U+25CF), ✔ (U+2714), ✗ (U+2717), ■ (U+25A0), – (U+2013), □ (U+25A1), ▪ (U+25AA), ◆ (U+25C6), ○ (U+25CB), ※ (U+203B), ◦ (U+25E6), ▸ (U+25B8), ▣ (U+3147), ｏ (U+FF4F), *, ◇ (U+25C7), ◯ (U+25EF), █ (U+2588)

### 处理流程

#### A. 列表区间检测

```
for each TextLine:
    skip empty/hidden text
    check Korean attachment pattern (붙 임)
    compute maxXGap = fontSize × 0.3
    scan backward through existing intervals (max 500):
        if |leftDifference| ≤ 4 × maxXGap
           AND isTwoListItemsOfOneList(interval, listItem):
            add to existing interval
    if no match:
        create new interval
```

#### B. 标签匹配 (`isTwoListItemsOfOneList`)

```
for unordered: same bullet character → match
for numbered:
    try all 8 numbering algorithms
    validate: prefix match + case match + sequential (curr = prev + 1)
    suffix must match (first char)
```

#### C. 续行判定 (`isListItemLine`)

中间文本行属于上一个列表项，当且仅当：
1. `mergeLeadingProbability(listLine, currentLine) ≥ 0.7`
2. 基线间距一致：`|listBaseline − currentBaseline| < 1.2 × |currentBaseline − nextBaseline|`
3. 若列表项已有 >1 行：对齐为 JUSTIFY 或 LEFT
4. 若单行列表项：`currentLine.leftX ≥ listLine.leftX − maxXGap`
5. 非标记行
6. 非已标记列表行

#### D. 嵌套列表检测

1. 扫描剩余 SemanticTextNode 的首行
2. 运行 8 种编号检测算法
3. 构建 nested PDFList

#### E. 邻接列表合并

```
if 两个列表相邻且中间最多 1 个 TextNode:
    取 last 2 + first 2 项，运行编号检测
    if 恰好 1 个区间覆盖所有 → 同一列表
    merge or setListConnected
```

#### F. 双重编号过滤

拒绝所有项标签匹配 `^\d+\.\d+$`（如 "1.1", "2.3"）的区间——这些是章节号而非列表项。

---

## 7. 表格检测 — 多策略

**源文件**: `AbstractTableProcessor.java`, `TableBorderProcessor.java`, `ClusterTableProcessor.java`, `SpecialTableProcessor.java`, `TableStructureNormalizer.java`

详见 [odl-table-detection.md](odl-table-detection.md)，此处列出关键参数。

### 边框法参数

| 参数 | 值 | 说明 |
|------|-----|------|
| MAX_NESTED_TABLE_DEPTH | 10 | 嵌套表格最大深度 |
| Y_DIFFERENCE_EPSILON | 0.1 | Y 方向文本对齐容差 |
| X_DIFFERENCE_EPSILON | 3.0 | X 方向文本对齐容差 |

### 聚类法参数

| 参数 | 说明 |
|------|------|
| 空白分割 | 按空白字符拆分 TextChunk |
| 空间聚类 | 通过空间关系识别表格结构 |
| 边界转换 | 从聚类结果创建 table borders |

### 韩文特殊表格

```
KOREAN_TABLE_REGEX = \((수신|경유|제목)\)?.*
```
检测"수신"(收件人)、"경유"(经手)、"제목"(标题)格式的韩文表格。

### 结构归一化参数

| 参数 | 值 | 说明 |
|------|-----|------|
| MAX_UNDERSEGMENTED_ROWS | 2 | 欠分割最大行数 |
| MIN_UNDERSEGMENTED_COLUMNS | 3 | 欠分割最小列数 |
| MIN_UNDERSEGMENTED_TEXT_LINES | 8 | 欠分割最小文本行数 |

归一化策略：
1. 检测欠分割表格（行少列多）
2. 收集列快照，识别密集列
3. 用行带 (row bands) 重建表格
4. 对比原始与重建的质量

---

## See also

- [odl-xy-cut-plus-plus.md](odl-xy-cut-plus-plus.md) — XY-Cut++ 详细分析
- [odl-triage-processor.md](odl-triage-processor.md) — 页面分流算法
- [odl-table-detection.md](odl-table-detection.md) — 表格检测详细分析
- [odl-heading-list-paragraph.md](odl-heading-list-paragraph.md) — 标题/列表/段落检测
- [odl-content-filtering.md](odl-content-filtering.md) — 内容过滤
- [odl-migration-to-pdfium.md](odl-migration-to-pdfium.md) — 迁移到 PDFium 的风险评估
