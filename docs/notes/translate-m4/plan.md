# translate-m4 新实现计划（基于当前主线）

## 现状

- 旧分支的设计与补丁见同目录 README.md 与 patches/；
- 主线已有：翻译写入 `torcular-write/src/translate.rs`（`--map` v2、
  `line_skip`、区域/段落策略）、文本页 `torcular-layout/src/textpage.rs`
  （page_textline_direction / WritingMode / MCID 标记行）、GPU 后端与
  SVG/PNG 导出；
- 缺口：旧分支的 10 项 pdfium 对齐修复没有进入主线，order gate 仍在高位。

## 新方案

以主线为基座，按依赖顺序把旧分支的修复**重新实现**，每条都用探针或语料验证：

1. **数据模型**：`TextLine` 增加 `char_boxes`（与 text 平行，空格为零框）与
   `object_rects`（每个 show object 的并集），供词提取、有界文本与命中测试；
2. **行模型**：在主线的 `order_runs` 内加入两阶段排序（收集分批 + 处理期
   containment / EndVerticalLine / 写入模式），保持主线已有的 WritingMode
   接口不变；
3. **连字/连字符**：`join_hyphenated_lines`（\\x02）与 U+FB00–FB06 展开；
4. **空格阈值**：移植 GenerateSpace/CalculateBaseSpace，先用探针校准再进语料；
5. **bidi**：行内分段与镜像；
6. **去重**：7 字形回看去重；
7. **验证**：`tools/oracle/probes/check_probes.py` 全绿；语料 text-diff 比率
   目标先回到 ≤29%，再冲 ≤25.2%；
8. **翻译链**：`torcular text --map` → 翻译 → `torcular translate` →
   `export --svg/--png` 的端到端脚本化（见 tools/ 下的示例）。

## 进度

- M1 step 1（数据模型）：Done — `TextLine::char_boxes`/`object_rects` 与 CLI map 输出（ca4adcf）。
- M1 step 2（行模型）：Done — `order_runs` 改为两阶段（`ProcessTextObject` 分批 +
  x 插入排序；`ProcessInsertObject` 以已处理对象为前驱，`EndHorizontalLine`/
  `EndVerticalLine`/containment/写入模式），generated space 在插入期决定并随行携带。
  语料 `pdfium-text-order` 71.8% → 68.7%（131 页），`pdfium-writing-cases` 14/14、
  `pdfium-vertical-order` 16/16、layout 108 测试全绿。
- M2（连字/连字符/空格阈值）：Done — U+FB00–FB06 按 pdfium AddCharInfo 展开为
  kPiece，行尾连字符改写为 `\x02`（kHyphen）并合并 `char_boxes`/`object_rects`；
  TJ 空格阈值补上 `GetCharWidth` 的声明宽度 → 字面 advance 回退，复合字体空格
  反查 ToUnicode，去掉只接受负 TJ 的早退。语料 text-diff 68.7% → **18.3%**
  （exact 107/131），`tools/oracle/probes/check_probes.py` **14/14**；spacing-diff 6，
  属已固化的 base-deficit 作用域偏差（b2/g-tc-n350/g-tc-p350）。
- M3 bidi（行内分段与镜像）：Done — `CloseTempLine` 的 `CFX_BidiChar` 分段、
  right/neutral 段反转、`GetMirrorChar` 全表（366 对，从 pdfium UCD 生成），
  `char_boxes` 随 `order` 重排。混合方向 "abc אבג def" 与 8125 oracle 逐字节一致。
- M3 去重（7 字形回看）：Done — `ProcessTextObjectItems` 的 7 字符窗口，
  以 `GlyphCompact::char_code`（源 PDF 字符码）判同，页原点差 < 0.07 em、同字体；
  零宽字形不做去重（多字符码展开的 piece 没有独立位置）。语料 text-diff
  18.3% → **16.8%**（exact 109/131，修好 2023.ccl 的重复 CJK 与 arxiv_2304）。
- M4 翻译链（分步）：进行中 — `translate-dual` 新增
  `--stage pages|pairs|inspect|write` 与 `--pairs FILE`：
  pages 打开克隆页并输出 unit inventory（id/region/size/source/placeholders），
  pairs 按 id 导入并报告 applied/missing/unknown/policy/placeholder，
  inspect 输出目标 family/size/scale/box/overflow/texts，write 仍走原 Phase E。
  `tools/translate-chain.sh` 串起五步并导出 PNG/SVG。
  顺带修复排版器在每个 CJK 字之间插入空格（`wrap_tokens` 保留源空白）。
  一页 CJK 验收：译文可回读、MuPDF 渲染正确。`export` 补齐了
  Type1/CFF → FreeType outline 回退与 Identity CMap 的 CID=GID 路径，
  第 2 页导出零 "no outline" 警告，SVG 栅格与 CPU PNG 平均差 1.5/255。
- M4 可翻译模型：Started — `docs/notes/translate-m4/translatable-model.md` 定义
  **reader-first 的 overlay**：VisualDoc（char/group/region + 几何/绘制/来源）与
  TransDoc（unit/标签/策略/约束）都是由 reader facts 派生的层，核心不依赖翻译
  crate；参考 MuPDF stext、Docling/MinerU/ODL 分类、RetainPDF document.v1、
  BabelDOC IL。`crates/torcular-docmodel` 已有 Affine/Quad、RegionKind、
  CharStyle/PaintCopies、TaggedText，并新增 **LayoutPage -> VisualDoc** 适配器
  （text region、overlap 合并为 PaintCopies、style spans、source ref；2 个集成
  测试 + 5 个单测）。2026-12-05 新增 **SemanticDoc**：Pandoc 形状的
  Block/Inline、Attrs、DocMeta、stable NodeId、SpanTable，以及从 VisualDoc
  的 text region 到 Para/Header/CodeBlock、非文本 region 到
  Table/Figure/Opaque 的投影（3 个测试；table row/cell 与 figure
  caption/children 已进结构化节点，`walk`/`walk_blocks`/`walk_inlines` 可遍历）。
  2026-12-05：`TransDoc::from_semantic` 已把可翻译 block（含 table cell、figure
  caption）投影成 unit，保留 NodeId/region/tagged text/placeholders/constraints；
  `PandocProjection` 行为 block/inline 给出 Pandoc kind、semantic kind、region 和
  source；table row 的 raw_label/attrs 区分 head/body/foot；`Region.attrs` 携带
  rowspan/colspan/short_caption。Pandoc PDF 路径分析见
  `docs/notes/doc-ir-pandoc-pdf-path.md`。
  DisplayList 的 `display-adapter` 已把非文本 op 投到 Image/Drawing/Background
  region；`torcular-write` 的 `docmodel_overlay` 已能消费 TransDoc + UnitPlacement
  并走 surgical writer；`Placeholder.offset` 保留字符位置，overlay 会把 target
  placeholder 按 offset 拼回文本。`TypesetRegion -> UnitPlacement` 已有自动转换
  （typeset feature `placement`）；write 按 line placement 逐行出 overlay。
  2026-12-06：translation DocIr 已移除。最终的模型分层：
  - `torcular-docmodel::source`（always on）：`SourceLine/SourceRun/SourceWord/
    SourceGlyph/SourceStyleSpan`、`SourceParagraph`、`SourcePage`、行构建器
    `build_source_paragraphs`、`protected_spans`、`grid_from_rules_and_text`、
    以及单元格分割 `apply_cell_grids_tracked`。这里只有“事实”，没有译文状态。
  - Trans 层：`TransUnit` 承载 text/target/kind/size/rect/cell slot/word slot/
    line_anchored/vertical；`TransDoc` 承载 grids、pairs、continuation 链接，
    并拥有 `translate`/`import_targets`/`split_cell_units`/
    `link_cross_page_continuations`/`push_overflow_continuation`。
  - write/cli 不再构造 `DocIr/SemPage/Paragraph`：页面 pass 产出 `SourcePage`，
    单元格分割直接产出 unit，排版/译文/报告全部读 Trans 层。
  `translation-doc-ir` feature 与 legacy 类型（`DocIr/Paragraph/SegText/
  ParagraphStatus`）已删除；`PageRules` 作为表格规则提取留在 layout core。
  docmodel legacy 测试套件随模块删除；覆盖由 `torcular-write` 的 220 项
  端到端用例与 `source` 相关单测承担。
- M4 region 排版内核 PoC：Started — `crates/torcular-typeset` 用 Prelum
  `break_lines` + `HList::packed` + `visit_positions`，输入 region/style/items，
  输出 PlacedGlyph/PlacedLine/overflow；Natural 默认、Faithful 与分层验收待做。
  11 个单测覆盖换行/两端/居中/右对齐/CJK/样式/强制换行/缩进/overflow，且
  每个 glyph 带 `Node::Tag`、`PlacedGlyph::source` 指回输入 `Item` 索引
  （2026-12-05 替换顺序 cursor）。
  `prelum-box`/`prelum-par` 已切到 typographia git pin（`4c487d3`/`e856c68`）；
  `BreakPlan::plain_ranges` 留给 hyphenation/shaping。
- M4 源文去重：Done — 翻译 IR 的段落/行文本改用
  `dedup_run_texts`（与 pdfium 文本页同一套 7 字形窗口：源字符码、同字体、
  <0.07 em、非零 advance），`FlatLine.text`/`FlatRun.text`/`SourceLine.text`
  同步；布局行与逐字重绘几何保留副本，模拟粗体的重绘外观不变。
  `2023.ccl` 的 unit source 由 `基基基座座座…` 变为 `基座模型训练中的数据与模型架构`。

## 里程碑

- M1：数据模型 + 行模型（含探针全绿）；
- M2：连字/连字符/空格阈值（语料 ≤29%）；
- M3：bidi + 去重（≤25.2%）；
- M4：端到端翻译导出（PNG/SVG）与人工验收。
