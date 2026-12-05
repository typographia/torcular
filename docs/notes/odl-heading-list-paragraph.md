# 标题/列表/段落检测算法 (ODL)

> OpenDataLoader PDF 的文本语义结构识别三大处理器
> See also: [[odl-xy-cut-plus-plus]], [[odl-table-detection]]

## 处理管线顺序

```
ContentFilter → TriageProcessor → TableProcessors → HeaderFooter
  → ListProcessor → ParagraphProcessor → HeadingProcessor → Strikethrough
```

---

## 1. HeadingProcessor — 标题检测

- **来源**: `HeadingProcessor.java`

### 算法步骤

1. **收集文本节点** — 所有非空白文本节点
2. **计算标题概率**:
   ```
   probability = baseProbability
              + fontSizeRarityBoost
              + fontWeightRarityBoost
              + (isBulleted ? 0.1 : 0)
   ```
3. **决策** — probability > 0.75 且非 LIST → 标记为 HEADING
4. **列表拆解** — 若标题原为列表项，拆解列表转为标题
5. **层级分配** — 按 TextStyle 分组，顺序分配 H1, H2, H3...

### 概率因子

| 因子 | 说明 |
|------|------|
| `baseProbability` | 基于位置、字号、邻居节点（来自 NodeUtils）|
| `fontSizeRarityBoost` | 不常见字号获得加成 |
| `fontWeightRarityBoost` | 不常见字重获得加成 |
| `BULLETED_HEADING_PROBABILITY` | 项目符号段落 +0.1 |

### 层级分配

```
按 TextStyle (color + font properties) 分组
  → 每种新样式 → 下一层级 (H1 → H2 → H3...)
  → 无颜色标题 → 按字号匹配最近层级
```

### 关键参数

| 参数 | 值 |
|------|-----|
| `HEADING_PROBABILITY` | 0.75 |
| `BULLETED_HEADING_PROBABILITY` | 0.1 |

### 边界情况

- 表格单元格内单个文本节点 → 跳过
- 项目符号段落可提升为标题
- 列表项整体转为标题序列

---

## 2. ListProcessor — 列表检测

- **来源**: `ListProcessor.java`

### 算法步骤

1. **扫描列表标签** — 正则匹配编号模式
2. **创建间隔组** — 将可能的项目归为 TextListInterval
3. **验证列表** — 过滤无效列表（如纯小数）
4. **构建 PDFList** — 转为 PDFList + ListItem
5. **内容分配** — 按邻近性和对齐分配内容到项目
6. **邻居检测** — 合并被少量内容分隔的相邻列表
7. **内容递归处理** — 列表项内容经 paragraph/list 子处理器

### 支持的列表模式

| 类型 | 示例 |
|------|------|
| 阿拉伯数字 | 1. 2. 3. |
| 罗马数字 | I. II. III. |
| 字母 | a. b. c. |
| 项目符号 | • - * |
| 韩文特殊 | 붙임 (附件标签) |

### 关键参数

| 参数 | 值 | 说明 |
|------|-----|------|
| `LIST_ITEM_PROBABILITY` | 0.7 | 列表项概率阈值 |
| `LIST_ITEM_BASELINE_DIFFERENCE` | 1.2 | 基线差容差（× 行高）|
| `LIST_ITEM_X_INTERVAL_RATIO` | 0.3 | X 间隔容差（× 字号）|
| `MAX_LIST_INTERVAL_LOOKBACK` | 500 | 回溯上限（防 O(n²)）|

### 边界情况

- 多栏列表支持
- 跨页列表正确分割
- 邻居列表合并（被少量内容分隔）
- 韩文附件表格特殊处理

---

## 3. ParagraphProcessor — 段落分组

- **来源**: `ParagraphProcessor.java`

### 算法步骤（多轮检测）

| 轮次 | 对齐类型 | 策略 |
|------|----------|------|
| 1 | JUSTIFY | 合并对齐的文本块 |
| 2 | JUSTIFY 首尾行 | 识别段落首行/末行 |
| 3 | LEFT（带样式检查）| 字号/字重一致性 |
| 4 | LEFT（无样式检查）| 宽松合并 |
| 5 | LEFT 首行 | 段落缩进识别 |
| 6 | 两行段落 | 特殊处理单行段落对 |
| 7 | CENTER/RIGHT | 居中和右对齐 |
| 8 | 剩余行 | 回退合并 |

### 合并条件

```
probability > 0.75
  AND 文本大小一致
  AND 字体样式一致（字号、字重）
  AND 非项目符号行
  AND 边界框有重叠（首行检测）
```

### 关键参数

| 参数 | 值 |
|------|-----|
| `DIFFERENT_LINES_PROBABILITY` | 0.75 |

### 数据结构

| 结构 | 用途 |
|------|------|
| `TextBlock` | 文本行分组容器 |
| `SemanticParagraph` | 最终段落对象 |
| `TextAlignment` | LEFT / CENTER / RIGHT / JUSTIFY |

### 边界情况

- 文本样式一致性检查（对齐合并）
- 项目符号行不参与合并
- 首行需边界框重叠
- 单行段落对的特殊处理

---

## 处理器间交互

```
ListProcessor 调用 ParagraphProcessor 处理列表项内容
HeadingProcessor 可拆解 ListProcessor 的结果
ParagraphProcessor 被表格处理器调用来处理单元格内容
```
