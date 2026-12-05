# veraPDF WCAG 列表编号检测算法 (8 种)

> 8 种列表编号检测算法 + 项目符号检测 + 列表间隔管理
> See also: [[verapdf-wcag-algorithms]]

## 核心常量

| 常量 | 值 | 用途 |
|------|----|------|
| `MAX_LIST_INTERVAL_LOOKBACK` | 500 | 最大回溯间隔数 |
| `LIST_ITEM_PROBABILITY` | 0.7 | 列表项延续概率阈值 |
| `LIST_ITEM_BASELINE_DIFFERENCE` | 1.2 | 基线差比率上限 |
| `LIST_ITEM_X_INTERVAL_RATIO` | 0.3 | X 间距比率 |

## 8 种编号算法

### 1. ArabicNumbersListLabelsDetectionAlgorithm

**正则模式**:

| 模式 | 匹配示例 |
|------|----------|
| `^\d+[ .\]>)].*` | "1. ", "2)", "3]" |
| `^<\d+>.*` | "<1>" |
| `^\[\d+\].*` | "[1]" |
| `^\{\d+\}.*` | "{1}" |
| `^【\d+】.*` | "【1】" |

**状态机**: 严格递增 current == previous + 1

### 2. RomanNumbersListLabelsDetectionAlgorithm

**Unicode 范围**:
- `\u2160-\u216B`: ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩⅪⅫ
- `\u2170-\u217B`: ⅰⅱⅲⅳⅴⅵⅶⅷⅸⅹⅺⅻ

**状态机**: 罗马数字→阿拉伯数字转换后验证递增

### 3. AlfaLettersListLabelsDetectionAlgorithm1 (大写)

**正则**: `^[A-Z][.\)>].*` — 匹配 "A.", "B)", "C]"

**状态机**: 字母序递增 A→B→C...

### 4. AlfaLettersListLabelsDetectionAlgorithm2 (小写)

**正则**: `^[a-z][.\)>].*` — 匹配 "a.", "b)", "c]"

**状态机**: 同上，小写

### 5. KoreanLettersListLabelsDetectionAlgorithm

**正则**:
- `^[ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ][.\)>].*` — 韩文字母
- `^(제\d+[장조절]).*` — "제1장", "제2조"

**特殊处理**: 法制文档模式 (법.제1조)

### 6. CircleArabicNumbersAlgorithm

**Unicode 范围**:

| 范围 | 字符 |
|------|------|
| `\u2460-\u2473` | ①-⑳ |
| `\u2776-\u277F` | ❶-❿ |
| `\u2780-\u2789` | ➀-➉ |
| `\u278A-\u2793` | ➊-➓ |
| `\u326E-\u327B` | ㉮-㉻ |

### 7. BulletedParagraphUtils (无序项目符号)

- `POSSIBLE_LABELS`: 200+ 项目符号字符集合
- `BULLET_REGEXES`: 多个正则匹配模式
- `connectedLineArtLabel`: 图形项目符号 (LineArt 检测)

### 8. ListLabelsUtils (编排器)

选择顺序: Bullet → Arabic → Roman → Alfa(upper) → Alfa(lower) → Korean → Circle
验证: 前缀匹配 + 大小写 + 序列连续 + 后缀匹配

## 列表间隔管理

```
新 TextLine
  → 创建 ListItemTextInfo
  → 回溯 500 个间隔寻找匹配
  → X 坐标差 ≤ 4 × maxXGap (maxXGap = fontSize × 0.3)
  → isTwoListItemsOfOneList() 确认
  → 无匹配 → 新建列表间隔
```

### isListItemLine() 判定

1. `mergeLeadingProbability > 0.7`
2. 基线差 ≤ `1.2 × |当前基线 - 下行基线|`
3. 多行列表: 必须 LEFT 或 JUSTIFY 对齐
4. 排除: 已标记行、列表头

## 迁移评估

**风险**: 🔴 高工作量
**完整**: ~1,500 行
**简化**: ~800 行 (前 4 种: Arabic + Bullet + Alfa + Roman)

建议优先级: Arabic > Bullet > Alfa > Roman > Circle > Korean
