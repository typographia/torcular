# veraPDF WCAG 标题概率模型

> headingProbability 10 系数模型 + TextNodeStatistics 稀有度统计
> See also: [[verapdf-wcag-algorithms]]

## 核心评分: NodeUtils.headingProbability()

**阈值**: `HEADING_PROBABILITY = 0.75`

### veraPDF 7 系数 (同字体 vs 异字体)

| # | 维度 | 同字体权重 | 异字体权重 | 条件 |
|---|------|-----------|-----------|------|
| 1 | 字重更大 | +0.55 | +0.46 | current.weight > neighbor + ε |
| 2 | 字重更小 | -0.15 | -0.10 | neighbor > current + ε |
| 3 | 字号显著更大 | +0.55 | +0.40 | current > neighbor.maxSize + ε |
| 4 | 字号显著更小 | -0.40 | -0.23 | neighbor.maxSize > current + ε |
| 5 | 字号略大 | +0.50 | +0.35 | current > neighbor.size + ε |
| 6 | 字号略小 | -0.15 | -0.10 | neighbor > current + ε |
| 7 | 颜色不同 | +0.10 | +0.10 | textColor ≠ neighborColor |

### ODL 3 补充系数

| # | 维度 | 权重 | 条件 |
|---|------|------|------|
| 8 | 全大写 | +0.25 | current 全大写 且 neighbor 非 |
| 9 | 邻居全大写 | -0.20 | neighbor 全大写 且 current 非 |
| 10 | 行数惩罚 | `max(0, 1-0.0291×(L-1)²)` | 1行=1.0, 7行≈0.0 |

---

## TextNodeStatistics 稀有度提升

**来源**: `TextNodeStatistics.java` (47 行) + `TextNodeStatisticsConfig.java` (21 行)

### 配置

| 参数 | 值 | 说明 |
|------|----|------|
| `fontSizeDominantMin` | 10.0pt | 正文最小字号 |
| `fontSizeDominantMax` | 13.0pt | 正文最大字号 |
| `fontSizeHeadingMin` | 10.0pt | 标题最小字号 |
| `fontSizeHeadingMax` | 32.0pt | 标题最大字号 |
| `fontSizeRarityBoost` | 0.5 | 字号稀有度最大提升 |
| `fontWeightDominantMin` | 395 | 正文最小字重 (≈400) |
| `fontWeightDominantMax` | 405 | 正文最大字重 |
| `fontWeightRarityBoost` | 0.3 | 字重稀有度最大提升 |

### 稀有度计算 (ModeWeightStatistics, 76 行)

```
1. 收集所有文本节点的字号/字重
2. 在 [10pt, 13pt] 范围内找 mode (最频繁字号)
3. 收集 > mode 且在 [10pt, 32pt] 范围内的值
4. 排序 → boost = (index + 1) / total_count × maxBoost
```

---

## 最终概率公式

```
probability = NodeUtils.headingProbability(current, prev, next, current)
            + textNodeStatistics.fontSizeRarityBoost(textNode)   // 最高 +0.5
            + textNodeStatistics.fontWeightRarityBoost(textNode) // 最高 +0.3
            + (if bulleted) 0.1

if probability > 0.75 → SemanticType.HEADING
```

### 概率区间示例

| 场景 | 基础分 | 结果 |
|------|--------|------|
| 字重700, 18pt, 单行 | +0.55+0.55+1.0 = 2.1 | 标题 |
| 字重400, 12pt, 单行 | 0+0+1.0 = 1.0 | 看稀有度 |
| 字重400, 12pt, 3行 | 0+0+0.88 = 0.88 | 稀有度高则标题 |
| 字重400, 11pt, 5行 | 0+0+0.53 = 0.53 | 非标题 |

---

## 层级分配

1. 按 TextStyle (字体+颜色) 分组
2. TreeMap 自然排序 (字号降序)
3. 按序分配 H1 → H2 → H3 ...
4. 无色标题: 按字号找最近层级

---

## 迁移评估

**风险**: 🔴 高 — 10 系数 + 稀有度统计
**完整**: ~1,500 行 / **简化**: ~300 行

### 简化方案

```python
def is_heading(node, body_size, body_weight):
    if node.font_size > body_size * 1.2 and node.font_weight > 400:
        return True
    if node.font_weight > 600 and node.line_count == 1:
        return True
    if node.is_all_caps and node.line_count <= 2:
        return True
    return False
```

损失: 多字号文档稀有度提升无法实现，但覆盖 80% 常见场景。
