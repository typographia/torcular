# 翻译 Doc IR 语义格式设计（M4 提案 v1）

> 翻译阶段的中间表示设计。输入源：ACL 2026 IR 论文（`docs/papers/layout-preserving-translation-ir-acl2026.pdf`，附录 A 给出 IR JSON schema Listing 1；§3.5 嵌套结构/CTM 重建；§3.2 公式占位三单元）、pdfcraft 原语（`Op.span`/`Pieces::splice`/redact fail-closed）、torcular 双 IR（LayoutPage/DisplayList）。
>
> **命名纪律**：代码、crate、标识符一律不得提及来源引擎名；用中性词（reference paper / doc IR / semantic pass）。
>
> 状态：设计提案（notes），评审后可升格为规范文档并更新 dev plan S1.3。

## 0. 产品语义（本轮拍板，IR 形状由它决定）

1. **整页克隆式翻译**：复制页面对象构造**全新页面**，在新页面上做修改；**原页永不改动**（逐字节原样）。阅读器中表现为双页：原文左、译文右。
2. **可回溯关联**：原文与译文存在段落级关联关系（读者可导航、工具可机器消费）。
3. **后续加工**：可选择删除原文仅保留译文（dual→mono 转换，靠关联表驱动）。
4. **溢出**：译文溢出原布局时，**插入一对 padding 页**——左侧为未译完的原文剩余部分，右侧为其译文；页对序〔原 i | 译 i〕〔padding 左 | padding 右〕〔原 i+1 | 译 i+1〕…，每对保持「左内容 = 右内容的源」不变量。
5. **翻译器可插拔**：第一阶段用「原文 + 随机扰动」模拟翻译结果，不接 LLM。

与两条已对拍路线的本质区别：pdfcraft 手术发生在**原页**上（redact 不可逆）；参考引擎重发**重建页**（构造性丢失）。torcular：**手术发生在克隆页上，原页与克隆页并存**——兼得 pdfcraft 的字节级干净与参考引擎的双页输出，且天然可逆。

## 1. 论文要点提炼（设计输入）

- **§3.1 解耦 IR**：统一 IR 承载 per-page 元素（characters / text lines / graphic blocks / inline images），每元素带空间坐标、bbox、样式属性；「保留源文件的原始布局元数据」是段落识别/翻译/排版的**双向基础**。
- **附录 A Listing 1 schema**（按页 JSON）：`page_layout[]`（检测框：id/class_name/box/conf）+ `pdf_font[]`（font_id/name/ascent/descent）+ `pdf_character[]`（char_unicode/**pdf_style_id** 间接引用/box/**render_order**）+ `paragraph[]`（input/**output**/pdf_unicode/**layout_label**/**placeholders**）。两个关键机制：**样式间接层**（字符→共享样式池）、**占位符**（不可译片段——引用标记/公式 span——LLM 前掩蔽，`{type, id, placeholder, source_chars}`）。
- **§3.2 公式三单元**：script detection（相邻字符字号方差→上下标）/ offset calculation（基于已建立基线坐标的片段偏移）/ vector reconstruction → 向量公式分析器；公式掩蔽为占位符，翻译后重建。
- **§3.4 自适应排版**：缩放因子从 1.0 迭代搜索，步长 0.05/0.10 递减直至放入原段落框或触底。
- **§3.5 嵌套结构重建**：XObject 栈 + 图形状态/剪裁路径栈（成对 push/pop）；段落复合扩展（字符组 + 内联图作为段落子单元）；按 render_order 调度；嵌套对象展平为稳定绘制单元。
- **消融（Table 4）**：自适应排版驱动 LF（4.50→3.00 w/o）与 VA（4.50→2.50 w/o）；词汇表/上下文控制驱动 TC（5.00→3.00 w/o）——排版引擎与术语机制是两个独立质量杠杆。
- **Limitations（对设计的警示）**：IR 计算开销（推理延迟瓶颈）；上游 OCR/布局质量决定上限；密集重叠对象/异常剪裁会产生错位；竖排文字未解决。**BBoU 仅 50.0%**（其自测的 bbox IoU，pdf2zh 48.7%）——**重建式输出连自己的框都对不齐一半**，这正是字节保留路线要消灭的问题类。

## 2. IR 三层结构

形状原则：**源侧三层解耦（论文 §3.1），输出侧页对计划化（产品语义 #1/#4），关联表是一等公民（产品语义 #2/#3）**。

```
SourceDocIR（源侧，只读，由 torcular 既有产物装配）
 ├─ ContentSpans   页/Form XObject 内容流的文本算子字节区间（S0.2 产物）
 ├─ LayoutFacts    LayoutPage 引用（Glyph/Run/Line/Block + trm + MCID + bidi）
 ├─ GraphicsRef    DisplayList 引用（渲染/QA 用；输出不用它重建）
 └─ StructureRefs  MCID → 结构树节点（树优先语义）

SemanticIR（语义侧，翻译面向，可序列化契约 = 映射契约 v3）
 ├─ Page[].layout_boxes[]   语义头框（V3 输出：class/conf/polygon）
 ├─ Paragraph[]             段落（见 §3）——翻译的原子单元
 ├─ StylePool[]             共享样式池（样式间接层）
 └─ FontTable[]             字体表（源字体 + 输出字体登记）

OutputPlan（输出侧，排版产物）
 ├─ PagePair[]              〔left: PageSide | right: PageSide〕
 │    PageSide.kind         = Source（原页原样引用）| Clone（克隆手术页）| Padding（补页）
 ├─ FlowPlan                段落 → (pair, region) 分派 + 溢出裂分记录
 └─ Association[]           段落级双向关联表（一等公民）
```

## 3. SemanticIR 核心对象

serde 草案（Rust 结构即 schema；单位：PDF 用户空间 pt，y-up；与论文 unit=point 一致）：

```rust
struct DocIr {
    source: SourceRef,                 // 文件指纹 + 页数 + 单位
    pages: Vec<SemPage>,
    styles: Vec<SegStyle>,             // 样式池，Paragraph/Line 用 id 引用
    fonts: Vec<FontEntry>,             // 源字体表；输出字体在 FontPlan 另登记
}

struct SemPage {
    index: usize,
    size: [f64; 2],                    // cropbox 尺寸（0 原点归一）
    layout_boxes: Vec<LayoutBox>,      // 语义头输出: class: SemClass, conf, polygon/rrect
    paragraphs: Vec<Paragraph>,        // 阅读序即 Vec 序
}

enum SemClass {                       // 翻译语义类目（V3 25 类重映射 + 结构树标签融合）
    Body, Heading, Caption, Footnote, Header, Footer,
    Formula, Table, ListItem, Abandon, Reference, Code,
}

struct Paragraph {
    id: ParagraphId,                   // 文档唯一
    src_page: usize,
    blocks: Vec<BlockRef>,             // LayoutPage block id（可跨块：续接合并）
    region: Rect,                      // 排版目标框 = 成员 visual bbox ∪（论文: 段落框契约）
    lines: Vec<LineRef>,
    style_id: StyleId,
    class: SemClass,
    text: SegText,                     // 分段文本（§4 占位符机制）
    translation: Option<SegText>,      // 翻译器产物（扰动器 / LLM 服务）
    fit: Option<FitResult>,            // 排版回填: scale/consumed/overflow
    link: Option<LinkSpec>,            // 可选: 点击跳原页锚点
}

struct SegText {                       // 分段文本 = 可译段 + 不可译占位符 的有序序列
    segments: Vec<Seg>,
}
enum Seg {
    Text(String),                      // 交给翻译器
    Placeholder(PlaceholderRef),       // 不交翻译器，原样/重建回插
}

struct Placeholder {                   // 论文 §3.2/Listing 1 机制，类目扩展
    id: PlaceholderId,
    kind: PhKind,                      // Citation | Formula | Number | Code | Custom
    source: CharRange,                 // 源字符区间（LayoutPage glyph 范围）
    render: PhRender,                  // Keep(原字重发) | Formula(LaTeX→TeX引擎/矢量) | Omit
}
```

设计要点：

- **样式间接层**（论文 Listing 1 的 `pdf_style_id`）：上千字符 → 十几条样式，序列化体积与 diff 噪声大幅下降；`SegStyle` 含 font_ref/size/weight/italic/color/graphic_state 摘要。
- **占位符在 `SegText` 层而非 paragraph 尾挂**：引用标记、公式、数字序列在送翻译前就被切成 `Placeholder` 段——这是论文消融里 TC 5.00 分的机制本体，且让「公式接 TeX 引擎」（兄弟项目三角色之一）成为 IR 内建能力而非补丁。
- **`blocks` 跨块引用**：续接合并（retain-pdf 语义）落在 IR 里——段落可由多 LayoutPage block 组成（跨栏/跨页），`ParagraphFinder` pass 的产出即此。
- **`fit` 回填**：排版引擎把 FitResult 写回 IR，关联表与 QA 都消费它。

## 4. OutputPlan：页克隆 + 页对 + 溢出

### 4.1 页克隆手术（产品语义 #1 的执行体）

```
对每个源页 p:
  left  = PageSide::Source(p)          // 原页零修改，直接复用页对象引用
  right = PageSide::Clone {
      // 1. 复制页字典（MediaBox/CropBox/Rotate/UserUnit 原样）
      // 2. 新内容流 = 原流字节 − 文本算子区间（ContentSpans → splice，pdfcraft Pieces 模式）
      //                 + 白底矩形 op（段落 region，可选：仅溢出/擦除需要时）
      //                 + 译文绘制 op（排版引擎产物：嵌入字体 + Tj 序列）
      // 3. Resources: 共享既有间接引用（图形对象零拷贝）；新增输出字体条目
      // 4. 含文本的 Form XObject → 深克隆并对其流做同样手术（redact 的「重写为新对象」模式）
  }
```

与原位手术的差异一目了然：**原页字节永不动** → 增量写安全、可逆、dual→mono 转换只是「丢弃 left + 重排 right」。文件体积代价 = 每页多一份内容流（图形对象走共享引用，不复制）；纯图形页可优化为共享同一流。

### 4.2 页对与溢出（产品语义 #4）

```rust
struct PagePair { left: PageSide, right: PageSide, assoc: PairAssoc }

enum PageSide {
    Source(PageRef),                   // 原页
    Clone(CloneSpec),                  // 克隆手术页
    Padding(PaddingSpec),              // 补页
}

struct PaddingSpec {                   // 溢出补页（成对出现）
    remainder_source: Vec<ParagraphId>,// 左: 未译完的原文剩余段落 → 从原流文本区间重发这些段落
    carried_translation: Vec<ParagraphId>, // 右: 对应译文（排版续排）
}
```

溢出流程：排版引擎对段落 p 在页 i 的 region 内按 expand→condense→shrink→reflow 顺序尝试；仍溢出 → `FitResult::Overflow{consumed, remainder}` → `FlowPlan` 追加一对 Padding：左侧重发 remainder 的**原文**（源流文本区间还在，直接重发 op——这就是「左侧 = 未完全翻译完的原文」），右侧续排 remainder 的译文。不变量：**每个右页的内容都能通过 Association 追溯到同对左页的某段落**。

### 4.3 关联表（产品语义 #2/#3 的执行体）

```rust
struct Association {
    paragraph: ParagraphId,
    src:  { page: usize, region: Rect, char_range: CharRange },
    out:  { pair: usize, side: Side, region: Rect },
    status: Translated | OverflowContinued | Untranslated(Reason),
}

struct PairAssoc {                     // 页对级
    left_page: PageRef,
    right_page: PageRef,
    paragraph_ids: Vec<ParagraphId>,
}
```

三层落地：
1. **IR 内**：`Association[]` 是权威事实，dual→mono 转换、QA（段落 IoU/UTB 统计——论文的 Untranslated Text Blocks 指标直接复用）、导航全部消费它。
2. **PDF 内导航（可选）**：右页段落加 link annotation → 目标 = 原页 + XYZ destination（段落 region 顶点）；读者点击译文跳原文。
3. **PDF 内机读（可选）**：Association 序列化为 JSON 挂 `/Names` EmbeddedFile 或 XMP——外部工具（含 mono 转换器）不重跑 IR 即可消费。

## 5. 翻译器接口与扰动模拟（产品语义 #5）

```rust
trait TranslationProvider {
    fn translate(&self, batch: Vec<(ParagraphId, &SegText)>) -> Result<Vec<SegText>>;
}
```

- `PerturbationProvider`（第一实现，S1 交付）：对 `Text` 段做保长度分布的扰动——随机大小写翻转/相邻字符交换/注入 CJK 字符，**并按可配参数膨胀长度（默认 +15%~+60% 随机）**，专门压测溢出/补页路径；`Placeholder` 段原样保留（顺带验证占位符机制不会被扰动破坏）。
- LLM 服务实现属上层工程（retain-pdf 四原则那条线），只消费 `SegText`、只产出 `SegText`——占位符掩蔽在引擎内完成，服务永远看不到公式/引用原文。

## 6. 与施工计划的对接

| IR 组件 | 施工切片 | 既有依赖 |
|---|---|---|
| ContentSpans | S0.2 区间捕获 | interp.rs text_clip 捕获先例；pdfcraft Op.span/Pieces 参照 |
| SemPage.layout_boxes | S2b V3 语义头 + 树优先调和 | oar-ocr-vl / ort-ONNX 基准 |
| Paragraph（blocks 合并） | S1.3 ParagraphFinder pass | LayoutPage.block 已有 |
| SegText/Placeholder | S1.3（占位符 v1 只做 Citation/Number；Formula 留 S3.3 接 TeX 引擎） | LayoutPage glyph 范围 |
| TranslationProvider::Perturbation | S1.3 | — |
| 页克隆手术 | S1.1/S1.2 | writer 嵌字体路径已有；media-box 归一照 pdfcraft model |
| 排版 + fit 回填 | S1.4 → S2a | rustybuzz（S2a） |
| PagePair/FlowPlan/Association | S3.1 | 页面组装 API |
| QA（段落 IoU/UTB/掩膜 diff） | S2 QA harness | pixel-diff.py + Association |

## 7. 与参考设计的差异声明（评审要点）

1. **原页不动 vs 全页重建**：论文路线重发整页（BBoU 50% 的错位来源）；本设计克隆页手术、原页逐字节保留——非文本区对齐是构造性的，IR 只为译文侧服务。
2. **页对模型是新增**：论文无页对/补页概念（其 dual 是 XObject 嵌入并排）；本设计把「原文左/译文右 + 溢出补对」做成 OutputPlan 一等结构，关联不变量内建于流。
3. **占位符从掩蔽技巧升格为类型系统**：`Seg` 枚举让公式/引用成为 IR 静态事实，TeX 引擎接入是 `PhRender::Formula` 的一个实现。
4. **风险承袭**：论文 Limitations 中「上游布局质量决定上限」「密集重叠对象错位」同样适用于本设计（语义头质量 → S2b 基准把关）；「竖排未解决」记入 backlog。
5. **性能**：论文自述 IR 开销是延迟瓶颈——本设计的 IR 全部来自 torcular 解析已有产物（LayoutPage 一次解析两用），新增计算只有区间捕获与段落 pass，无独立「布局分析阶段」。
