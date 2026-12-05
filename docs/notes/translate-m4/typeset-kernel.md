# 区域排版内核（M4 PoC）

## 决策

- 先做 `torcular-typeset`；不先拆 `docmodel`/`geometry`。
- 目标模型是 **char → group → region**，region 带完整 affine（斜排/竖排不是
  FlatLine-only 的情况）；region 分类至少含 text/table/drawing/image/header/
  footer/separator。
- 两种模式：**Natural**（默认，region box + 目标语言排版）与 **Faithful**
  （复现源断点，作为 QA 基线）。
- 跨语言样式用 **inline 标记/占位符** 契约；source↔target 对齐是兜底，
  region 主样式是最后手段。
- 重复绘制在 **char 级**记录 copies + offsets：文本看一个字符，verbatim 写回
  重放 copies，译文强调用合成方式（per-language 策略，阿拉伯/印度系不做字符复制）。
- 验收：最终是视觉，但视觉验收成本高且难以机械化，按
  **结构/几何/感知/人工** 分层设计门槛。

## PoC 代码

`crates/torcular-typeset`：

```rust
typeset(RegionBox, ParagraphStyle, &[Item], &dyn Metrics) -> TypesetRegion
```

- 坐标是 region-local：x 向右，baseline 从顶部向下（Prelum 页面约定）。
- `Item::Char` / `Penalty` / `Break`；空白转成 interword Glue；相邻 CJK 字符
  之间插 Penalty（最小禁则集合）。
- 内部：`prelum_par::break_lines` → `prelum_box::HList::packed` →
  `visit_positions`。
- 输出：`PlacedGlyph { ch, font, style, size, source, x, baseline, advance }`、
  `PlacedLine` 和 region 高度/overflow。
- 2026-12-05：顺序 cursor 已由 `Node::Tag` 映射替代；每个 glyph 后的 tag
  指向输入 glyph 流，`PlacedGlyph::source` 指回输入 `Item` 索引；11 个单测通过。
- 对齐用 TeX 的 leftskip/rightskip/parfillskip 组合：left/justify 的
  parfillskip 为 fil；center/right 为 0，让 skip 吸收 slack。

## 依赖

- `prelum-box` / `prelum-par` 已切到 typographia git pin：
  `4c487d3` / `e856c68`（2026-12-05 Prelum 同步后的 host-seam API）。
- 上游架构 issue：#1 box 去 tokenizer、#2 BreakPlan、#3 Node::Tag、#4 KP-only
  feature、#5 git 消费的根 manifest。Prelum 改动走 issue，不直接改其源码。
- #2 的契约（2026-12-05 定）：`nodes` 保留 parfillskip 节点，最终
  `Break.at = nodes.len()`；`plain_ranges` 总是存在且按索引判定：
  `i < input_len` 映射 `(i,i+1)`（包括被改写成 INF penalty 的尾部 Glue），
  `i >= input_len` 映射空区间；空段落 `nodes = [Penalty(INF), Glue(fillskip)]`，
  break 在 2；`Discretionary.pre/post` 在断点节点自身的向量里，
  `line_node_range` 不含断点节点。

## PoC 限制

- 行映射用 `Node::Tag`（每个 glyph 后一个零宽 tag，值是输入 glyph 索引）；
  `BreakPlan::plain_ranges` 留给 hyphenation/shaping 插入节点后的映射。
- 无 hyphenation、无 shaping；拉丁逐字符 advance，CJK 只做最小禁则。
- 只做水平局部坐标；竖排/斜排由外层 region affine 旋转/变换。
- 没有段落跨 region、分页或 Faithful 断点约束。
- `Metrics` 是 host 适配层；production 需要接 torcular 字体/advance 与 shaping。

## 下一步

1. ~~用 Prelum #2/#3 的 BreakPlan/Tag 替换顺序 cursor~~ Done（2026-12-05：Tag + source；BreakPlan 留给 shaping/hyphenation）；
2. `torcular-docmodel` 的 region 树，把现有 block/line 包成 TextRegion；
3. Faithful 模式：源断点转 forced penalty/discretionary 约束；
4. 分层验收 proposal（结构门禁 / 几何门禁 / 采样视觉 / 人工签收）。