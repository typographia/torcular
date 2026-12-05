# veraPDF WCAG 段落合并概率模型

> ChunksMergeUtils: countOneLineProbability + mergeLeadingProbability (9轮策略)
> See also: [[verapdf-wcag-algorithms]]

## A. countOneLineProbability() — 同行判断

**输入**: `SemanticTextNode`, `TextLine previous`, `TextLine current`
**阈值**: `ONE_LINE_PROBABILITY = 0.75`

### 判定信号

| 信号 | 条件 | 权重倾向 |
|------|------|----------|
| 基线距离 | `|baseline₁ - baseline₂| < fontSize × 0.2` | 距离小 → 高概率 |
| 字号一致 | `areCloseNumbers(fontSize₁, fontSize₂)` | 不一致 → 低概率 |
| 水平重叠 | X 区间不重叠 | 不重叠 → probability=0 (不同列) |
| hiddenText | 一致性检查 | 不一致 → probability=0 |

**判定**: probability ≥ 0.75 → 同行

---

## B. mergeLeadingProbability() — 段落合并 (9 轮)

**阈值**: `DIFFERENT_LINES_PROBABILITY = 0.75`

### 对齐检测

```
delta = maxFontSize × 0.2

|left₁-left₂| ≤ δ AND |right₁-right₂| ≤ δ → JUSTIFY
|left₁-left₂| ≤ δ AND right mismatch          → LEFT
|right₁-right₂| ≤ δ AND left mismatch          → RIGHT
|center₁-center₂| ≤ δ                          → CENTER
else                                            → null
```

### 9 轮渐进策略

| 轮 | 对齐 | 条件 | 约束 |
|----|------|------|------|
| 1 | JUSTIFY | 全对齐 + 同字号 | prob > 0.75 |
| 2 | JUSTIFY 首/末 | 首=RIGHT+后续JUSTIFY / 末=LEFT+前序JUSTIFY | 同字号 |
| 3 | LEFT (同风格) | 同字号+同风格+非列表 | prob > 0.75 |
| 4 | LEFT (异风格) | 同字号+忽略风格+非列表 | prob > 0.75 |
| 5 | LEFT 首行 | 单行 + X重叠 + 同字号 | prob > 0.75 |
| 6 | 双行段落 | 双方单行 + 缩进 (prev.right ≥ next.right) | prob > 0.75 |
| 7 | CENTER | 同字号 + CENTER | prob > 0.75 |
| 8 | RIGHT | 单行或已RIGHT + 同字号 | prob > 0.75 |
| 9 | 兜底 | 相似风格 + X重叠 + 同字号 | prob > 0.75 |

每轮独立判断，命中即返回。9 轮覆盖了对齐+字号+风格的所有组合。

---

## C. getTrimTextChunk()

去除 TextChunk 首尾空白。纯文本操作，依赖 Unicode 判断。

---

## D. ListProcessor 概率逻辑

| 常量 | 值 | 用途 |
|------|----|------|
| `LIST_ITEM_PROBABILITY` | 0.7 | 列表项延续 |
| `LIST_ITEM_BASELINE_DIFFERENCE` | 1.2 | 基线差比率 |
| `LIST_ITEM_X_INTERVAL_RATIO` | 0.3 | X间距比率 |

列表项判定: `mergeLeadingProbability(listLine, currentLine) ≥ 0.7` + 基线一致性 + 对齐检查

---

## 迁移评估

**风险**: 🔴 高 — 9 轮策略含复杂组合判断
**完整**: ~2,000 行
**简化**: ~600 行 (仅保留轮 1/3/9: JUSTIFY + LEFT同风格 + 兜底)

### 简化方案

```python
# 替代 countOneLineProbability
def is_same_line(prev, curr):
    return abs(prev.baseline - curr.baseline) < prev.fontSize * 0.2

# 替代 9 轮 mergeLeadingProbability
def should_merge(prev_block, next_block):
    if prob < 0.75: return False
    alignment = get_alignment(prev, next)
    if alignment in (JUSTIFY, LEFT):
        return same_font_size(prev, next)
    return False  # 跳过 CENTER/RIGHT
```
