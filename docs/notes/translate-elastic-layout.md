# 变长翻译的版面策略设计

## 实测文本膨胀比

| 方向 | 宽度比 | 含义 |
| --- | --- | --- |
| en→zh | 0.63× | 中文比英文短 37% —— **容易**（空间有富余） |
| zh→ko | 1.16× | 韩文比中文长 16% —— 可 hscale |
| zh→ja | 1.36× | 日文比中文长 36% —— 可增行 |
| zh→en | 1.59× | 英文比中文长 59% —— 需增行 + 膨胀 |
| zh→de | 1.64× | 德文比中文长 64% —— 需增行 + 膨胀 |
| zh→ru | 1.74× | 俄文比中文长 74% —— 需增行 + 膨胀 |

## 问题：当前策略的缺陷

当前管线在译文变长时的降级路径：

```
词槽镜像（等长时触发） → 行锚定（hscale 0.5–2.5）→ 字号收缩（size *= ratio/0.5）→ padding 对页
```

**字号收缩**是最大的问题：
- `scale_floor = 0.3`：重排路径文字可缩到源字号的 30% = **不可读**
- 行锚定的 `size *= ratio / HSCALE_MIN`：hscale < 0.5 时字号也缩
- `usable_height = 0.92`：只用了 region 高度的 92%，浪费 8%

用户约束：**不应假设缩小字体**。

## 推荐方案：层级弹性膨胀

核心思想：**不缩字号，增行数**。空间不够时逐级扩展，直到 padding 对页。

```
Level 0（±20% 变化）：hscale 调整 0.8–1.3，行数不变
    ↓ 不够
Level 1（+20%–100%）：同字号增行，用满 region 高度
    ↓ 不够
Level 2（+100%–200%）：向下扩展进入段间距（gap borrowing）
    ↓ 不够
Level 3（+200%+）：流入相邻列（column flow）
    ↓ 不够
Level 4（极端）：padding 对页（最终兜底，应极少触发）
```

### Level 0：hscale 调整（当前已有）

- 适用于 en→zh（缩短）、zh→ko（+16%）
- hscale 0.8–1.3 视觉可接受（字宽变化 <30%）
- **不需要修改**——当前 HSCALE_MIN=0.5 / MAX=2.5 已覆盖
- 唯一需要的修改：**删除 hscale < 0.5 时的字号收缩分支**

### Level 1：同字号增行（需要修改）

- 适用于 zh→ja（+36%）、zh→en（+59%）
- 保持源字号不变，让译文自然折行到更多行
- 关键修改：**region-anchored 替代 line-anchored**
  - 当前：每条源行映射到一条输出行（位置固定）
  - 改为：整个段落映射到一个区域（行数可变，从区域顶部开始排版）
- 行距 = 源行距（`source_line_pitch`，已有）
- 可用高度 = `region 高度 × 1.0`（不乘 0.92，用满）

```
源段落 3 行:                译文 5 行（同字号）:
┌─────────────────┐        ┌─────────────────┐
│ line 1 (y=700)  │        │ line 1 (y=700)  │
│ line 2 (y=685)  │   →    │ line 2 (y=685)  │
│ line 3 (y=670)  │        │ line 3 (y=670)  │
│                 │        │ line 4 (y=655)  │ ← 新增
└─────────────────┘        │ line 5 (y=640)  │ ← 新增
                           └─────────────────┘
```

### Level 2：段间距借用（新增）

- 适用于 zh→de（+64%）、zh→ru（+74%）
- 如果当前段落 region 底部 y=480，下一个段落 region 顶部 y=500
- 段间距 = 20pt，可借用 15pt（保留 5pt 最小间隙）
- 检测方式：`page_source_lines` 已有所有段落的位置信息

```
源布局:                    译文布局:
┌────────────────┐        ┌────────────────┐
│ para A (3行)    │        │ para A (6行)    │ ← 增行+借间距
│    gap 20pt    │        │    gap 5pt     │ ← 缩小间距
│ para B (2行)    │        │ para B (2行)    │
└────────────────┘        └────────────────┘
```

### Level 3：列间流动（新增，两栏文档）

- 适用于极端膨胀（zh→ru 某些段落 +100%+）
- 左栏溢出的文字流入右栏顶部
- 前提：右栏的原文比译文短，右栏有多余空间
- 我们已检测列边界（`build_paragraphs_full` 的 column 逻辑）

```
源布局（两栏）:            译文布局:
┌──col1──┬──col2──┐       ┌──col1──┬──col2──┐
│ para A │ para C │       │ para A │ para A' │ ← A 溢出到 col2
│ para B │ para D │       │ para B │ para C │
│        │        │       │        │ para D │
└────────┴────────┘       └────────┴────────┘
```

### Level 4：Padding 对页（已有，最终兜底）

- 当前机制保留，但应极少触发（Level 1-3 吸收了绝大多数膨胀）
- 只在单页总文字量超出物理空间时使用

## 实现步骤

### 步骤 1：设定可读性底线（立即）
```rust
/// Font size never shrinks below this fraction of the source size.
const READABILITY_FLOOR: f64 = 0.85;
```
- 修改 `typeset_paragraph` / `cell_slot_output` / `typeset_cell`：
  将 `scale_floor` 从 0.3 改为 `max(options.scale_floor, READABILITY_FLOOR)`
- 删除行锚定路径的 `size *= ratio / HSCALE_MIN` 分支
  （改为跳到 Level 1 的 region-anchored）

### 步骤 2：Region-anchored 排版（变长时的主要路径）
- 检测长度比：`translated_chars / source_chars`
- 比 > 1.3 或 < 0.7 时，从 line-anchored 切换到 region-anchored
- region-anchored：同字号、源行距、从 region 顶部开始逐行排版
- 行数 = `region_height / line_advance`（不乘 0.92）
- 溢出到 Level 2

### 步骤 3：段间距借用
- 计算当前段落底部与下一段落顶部的间距
- 可借用 = `间距 - MIN_GAP(5pt)`
- 扩展 region 高度，重新排版
- 需要访问同一页面的所有段落位置（`page_source_lines` 已有）

### 步骤 4：列间流动
- 检测两栏布局（已有 column 检测）
- 左栏最后一个段落的溢出文字 → 右栏第一个段落之前插入
- 右栏整体下移
- 最复杂，可后置

### 步骤 5：删除字号收缩代码
- 确认所有路径的字号 ≥ `READABILITY_FLOOR × source_size`
- padding 对页仅在所有 Level 都不够时触发

## 与 BabelDOC 的对比

| 维度 | BabelDOC | 推荐方案 |
| --- | --- | --- |
| 字号下限 | `min_scale=0.1`（10%，不可读） | `READABILITY_FLOOR=0.85`（85%，可读） |
| 膨胀策略 | 缩字号 → 尽量塞进原空间 | 增行 → 段间距 → 列流动 → padding |
| 公式处理 | 公式占位符随译文流动 | 公式原位保留（等长时精确；变长时不移动） |
| 写出粒度 | 逐字符重排 | 等长=逐词锚定；变长=逐行 region 排版 |
| 溢出方式 | 缩字号（不可读） | padding 对页（可读，保持阅读流） |

## 结论

**不缩字号的变长翻译版面策略是可行的**，核心是把"字号收缩"替换为"层级弹性膨胀"：

1. ±20% → hscale（当前已有，不改）
2. +20%–100% → 同字号增行（改 region-anchored）
3. +100%–200% → 借段间距（新增）
4. +200%+ → 列流动 / padding 对页（新增 / 已有）

其中 zh→en（+59%）和 zh→ru（+74%）主要由 Level 1 处理（增行），
zh→de（+64%）由 Level 1+2 处理。Level 3 和 4 是极端情况。
