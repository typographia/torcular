# 可翻译文档模型（草案）

> 2026-12-05。目标：把“抽取到的页面事实”和“要翻译的单元”分开，避免继续围绕
> FlatLine/paragraph 打补丁。本文只定义模型与 crate 边界；抽取适配先以现有
> LayoutPage/DisplayList 为输入。

## 1. 参考项目扫描（本地与 mupdf）

已在本地查看并 clone 了 MuPDF（refs/engines/mupdf）。注意 MuPDF 是 AGPL：
只读行为与数据结构，不复制代码；Docling/MinerU/BabelDOC 等同样先核对许可。

- **MuPDF stext**（include/mupdf/fitz/structured-text.h）
  - 页面是 block 链：TEXT / IMAGE / STRUCT / VECTOR / GRID。
  - 文本 block -> line -> char；line 有 wmode 与归一化 baseline dir；
    char 有 origin、quad、size、font、argb、bidi、flags（bold/synthetic/
    underline/strikeout 等）。
  - STRUCT 是结构树（标准/原始类型 + index），可深度优先遍历。
  - GRID 是表格检测结果（x/y divider、cell border/cross 标志）。
  - options 有 preserve ligatures/whitespace/spans、dehyphenate、collect
    structure/vectors、table hunt 等，和我们的文本页选项一一对应。
  - story/html-layout 提供 region 内重排/溢出的参考，不是文档模型。
- **Docling**（docling-core/types/doc）
  - DocItemLabel：caption/footnote/formula/list_item/page_header/page_footer/
    paragraph/reference/section_header/table/text/title/code/...
  - GroupLabel：list/chapter/section/sheet/slide/form_area/key_value_area/...
  - 每个 item 带 provenance（page + bbox）与 reading order；表格/图片是一等
    item。
- **MinerU**（utils/enum_class.py）
  - BlockType 很细：image/table/chart 的 body/caption/footnote；
    text/title/list/index/interline_equation/equation/code/algorithm/ref_text/
    header/footer/page_number/page_footnote/aside_text/abstract/doc_title...
  - middle JSON 是 block -> lines -> spans，适合作为策略分类参考。
- **OpenDataLoader PDF**
  - 扁平 content element：type/id/level/page number/bbox + 文本属性
    （font/font size/text color/content/hidden text）。
  - 类型覆盖 paragraph/heading/caption/table/textBlock/list/image/headerFooter。
- **RetainPDF document.v1**（最接近翻译契约）
  - block：block_id/page_index/order/type/block_class/sub_type/bbox/
    lines/segments/tags/derived/continuation_hint/metadata/source/
    reading_order/geometry/content/layout_role/semantic_role。
  - 有 policy.translate/translate_reason、provenance（provider/raw_label/
    raw_bbox/raw_path）、continuation_hint（跨页/跨栏）。
  - 结论：**结构、策略、来源**三层字段都要有，且策略不要埋在 type 里。
- **BabelDOC IL**（document_il/il_version_1.py，最接近写回）
  - Page/Paragraph/Composition：line、formula、same-style chars/unicode chars。
  - paragraph 带 box/style/xobj_id/unicode/scale/optimal_scale/vertical/
    first_line_indent/render_order/layout_label/layout_id。
  - 结论：写回需要 **段落级 composition**（文本/公式/字符片）与 render order。
- **Prelum**
  - box/glue/KP 作为 region 内重排内核（torcular-typeset 已接）。
- **Torcular 现状**
  - LayoutPage：glyphs/runs/blocks/lines；doc_ir：段落/行/SegText/Placeholder。
  - text page：pdfium oracle（去重/连字/bidi/行模型）。
  - display：绘制 op；write：clone/strip/embed/emit。

## 2. 抽象原则

1. **两层文档 + 一层放置**
   - VisualDoc：页面上真实有什么（char/group/region、几何、绘制、来源）。
   - TransDoc：要翻译什么（unit、源文/标签、策略、约束、上下文）。
   - Placement：排版结果（placed glyph/line），写回与渲染共用。
2. **char -> group -> region**，region 是主要语义单位；行是 TextRegion 的
   派生视图。
3. **完整 affine**：region 有 local->page frame（x 右、y 下到 page y 上），
   char 有 page 空间 origin/advance/quad/trf；斜排/竖排不是特例。
4. **文本事实无损**：unicode/code/font/size/trf/quad/paint copies/source span
   都要保留；文本视图与绘制视图分离。
5. **策略与结构分离**：type/role 描述是什么，policy 描述是否翻译、保留、跳过，
   以及原因。
6. **翻译单位是 region 或 sub-region**：表格按 cell，列表按 item，跨栏/跨页
   用 continuation 链接；人工裁剪是 sub-region。
7. **provenance 必须可追溯**：provider/stream/object/byte range/MCID/glyph
   index；写回、诊断、QA 都靠它。

## 2.1 Reader-first 边界

- Reader 是主路径，翻译是附加载荷；核心 LayoutPage/DisplayList/Glyph/Line/
  Block 不为翻译改形。
- 依赖方向只能是 translation crates -> core；core 不依赖 docmodel/typeset/
  translate。
- VisualDoc/TransDoc 是由 reader facts **派生**的 overlay，按页惰性构建；
  抽不出来时报告能力缺口，不把翻译字段塞回核心。
- 翻译专有信息（region 分类、policy、unit、tags、redraw copies）留在
  overlay/side table，不进入 Glyph/Line/Block 的公共字段。
- 核心改动只在 reader 也受益时做（抽取正确性、去重/bidi、char boxes），或
  暴露中性的 source span/op ref 且不改变热路径成本。
- 迁移先用适配器，不替换 LayoutPage/doc_ir；适配器输出与 reader 结果并行
  校验。

## 3. 数据模型（草案）

    VisualDoc { fonts: [FontFace], pages: [VisualPage] }
    VisualPage { index, box_page: Rect, regions: [Region], reading_order: [RegionId] }
    Region {
      id, parent: Option<RegionId>, kind: RegionKind,
      bbox: Rect, quad: Quad, frame: Affine,
      reading_order: u32, z_order: u32, children: [RegionId],
      text: Option<TextContent>, graphics: Option<GraphicsRef>,
      image: Option<ImageRef>, source: SourceRef, confidence: f32,
      raw_label: Option<String>
    }

    TextContent {
      lines: [TextLine], style: TextStyle, spans: [StyleSpan],
      writing_mode: Horizontal|Vertical, align: Left|Center|Right|Justify,
      leading: Pt, first_line_indent: Pt
    }
    TextLine { bbox, origin, dir: Point, chars: [Char], justify }
    Char {
      unicode: Option<char>, code: u32, font: FontId, size: Pt,
      origin: Point, advance: Point, quad: Quad, trf: Affine,
      style: CharStyle, paint: PaintCopies, bidi_level: u8
    }
    CharStyle { weight, italic, colour: [u8;4], rise, letter_spacing,
                underline, strikeout }
    PaintCopies { copies: u8, offsets: [Point] }

    SourceRef { provider, page, object: Option<u32>, stream: Option<u32>,
                byte_range: Option<(u64,u64)>, mcid: Option<u32>,
                block: Option<String>, glyph: Option<u32> }

    TransDoc { units: [TransUnit], target_language: Option<String> }
    TransUnit {
      id, page, regions: [RegionId], kind: UnitKind,
      source: TaggedText, target: Option<TaggedText>,
      style: StyleModel, constraints: LayoutBox,
      status: Pending|Translated|Reviewed|Failed|Skipped,
      continuation: Option<UnitId>, policy: Policy, provenance: [SourceRef]
    }
    TaggedText { plain: String, spans: [StyleSpan], placeholders: [Placeholder] }
    StyleSpan { start, end, style: CharStyle, tag: u32 }
    Placeholder { id, kind: Formula|Citation|Code|Image|Other, text, source }
    LayoutBox { rect: Rect, frame: Affine, align, direction, leading,
                min_size, max_size, overflow: Shrink|Expand|Page }

## 4. Region 分类（可扩展，raw_label 保留原始模型标签）

- 结构：Document, Section, List, ListItem, Table, TableRow, TableCell,
  Figure, Form, KeyValueArea
- 文本内容：Paragraph/Text, Heading/Title, Caption, Footnote, Reference,
  Formula, Code, Abstract, Quote
- 页面家具：Header, Footer, PageNumber, MarginNote, Watermark
- 非文本：Image, Chart, Drawing, Separator, Background
- Unknown

一个 region 同时有：kind（语义）、reading_order、z_order、parent/children、
raw_label/confidence。垂直分隔线、表格框线是独立的 Drawing/Separator region，
不并入相邻文本。

## 5. 翻译单位与策略

- 默认：每个 Text/Heading/Caption/Footnote/Reference/ListItem/TableCell 是
  一个 unit；Table 的 cell 各自成 unit，caption/footnote 独立。
- Formula/Code 默认 Keep（在 unit 内作为 Placeholder，或独立 region）。
- Header/Footer/PageNumber 默认 Skip（可配置翻译）。
- Drawing/Separator/Image/Chart 永不翻译，保持原 op。
- 跨栏/跨页：continuation_hint/continuation 连接 unit；排版时按目标 region
  链重排。
- 人工裁剪：SubUnit { region, quad/rect }，只取交集内的 chars，保留边界样式。
- 每个 unit 有 policy（Translate/Keep/Skip + reason）与 status。

## 6. 样式与跨语言

- 源样式：CharStyle + StyleSpan（char 区间）；序列化为带稳定 id 的标签
  （如 {s1}...{/s1}）而不是直接写字体名。
- placeholders 独立编号（公式/引用/代码），要求 MT 原样保留；解析后校验。
- 对不齐时降级：源->目标 span 对齐兜底；再不行用 region 主样式并报告。
- 译文强调策略 per-language：拉丁/中日韩可用合成粗体/描边；阿拉伯/印度系
  避免字符复制，优先真实 weight/face，缺面时保持 regular 并报告。

## 7. 几何与坐标

- 页面坐标：PDF points，y-up，左下原点。
- Region frame：local (x 右, y 下) -> page；typeset 在 local 里做，再 map 回。
- Char 的 quad/trf 保留 page 空间；斜排/竖排/镜像都由 affine 表达。
- 表格 cell 是子 region，有自己的 frame/box；caption/footnote 是兄弟 region。

## 8. Crate 边界

    torcular-geometry?（可选，先由 docmodel 自带）
    torcular-docmodel：VisualDoc/TransDoc、RegionKind、Style、SourceRef
    torcular-typeset：Prelum box/KP，接受 LayoutBox + TaggedText
    torcular-translate：units、policy、tags、provider 编排
    torcular-write：PDF 手术/embed/emit，消费 Placement + SourceRef
    torcular-layout：glyph runs、pdfium text page oracle；doc_ir 逐步退场
    torcular-content：解释器/DisplayList/源流 span 抽取

依赖方向：docmodel <- typeset <- translate <- write；docmodel 不依赖 PDF/渲染。

## 9. 迁移

- Phase 0：Done — docmodel crate 类型 + 测试；typeset 已有。
- Phase 1：Partial — LayoutPage -> VisualDoc 的 text region 适配器已完成
  （overlap 合并为 PaintCopies、style spans、source ref；2 个集成测试）。
  DisplayList 的 graphics/image region 仍待做；与 doc_ir 并行，不改 reader 输出。
- Phase 2：分类/表格/页眉页脚/分隔线；接入 MuPDF/docling 类标签作为 raw_label。
- Phase 3：TransDoc + policy + tags；translate 改为消费 units。
- Phase 4：typeset/placement 写回；char redraw copies/offsets；Faithful 模式。

## 10. 待定问题

- Char 逻辑序 vs 视觉序：现在按逻辑序存 + geometry；bidi 级别是否需要显式
  视觉重排字段？
- Region 树 vs 扁平列表 + parent：表格/列表/章节建议树，阅读序单独数组。
- 字体表：FontFace 用 id 引用，嵌入/子集/回退如何记录？
- 图像/绘制：只存 SourceRef/op range，还是复制几何？写回优先原 op 不动。
- 跨页 unit 的目标 region 链与溢出策略。
- ML 标签（docling/mineru）如何映射到 RegionKind，raw_label 保留多少。
