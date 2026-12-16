# 翻译软件对 PDF reader / torcular 的需求分析

> 行号引用锚定拆分前的工作树；内容解释器现为 `crates/torcular-content/src/interp/`，web 适配器为 `crates/torcular-web/src/` 下的模块，CLI 为 `crates/torcular-cli/src/commands/`。

> 目标：**1 vs 1 版面完全对齐的翻译页面** —— 输出页与原页同尺寸、同坐标系，所有 PDF 绘制的插图（路径、图像、 shading、pattern、透明白组、剪裁）逐像素保真，原文按段落区域被替换为译文。
>
> 本地参考：`refs/translate/BabelDOC`（v0.6.4，翻译引擎）与 `refs/translate/PDFMathTranslate-next`（v2.9.0，pdf2zh_next 壳）。工具链整体目录见 [[cross-pdf-translate-toolchain]]（retain-pdf / harumi / pdfcraft 等）。
>
> 本文只做需求识别与差距分析，**不改代码**。行号基于当前 checkout。

## 1. 参考实现的定位与结论速览

- **pdf2zh_next 不含任何 PDF 代码**：它只是 CLI/GUI/配置/翻译服务编排，全部 PDF I/O 在 BabelDOC 里（`pdf2zh_next/high_level.py:531-631` 构建 BabelDOC 配置，子进程调 `babeldoc.format.pdf.high_level.async_translate`）。
- **BabelDOC 唯一的底层 reader 是 PyMuPDF**（`pymupdf>=1.26.7`，`BabelDOC/pyproject.toml:35`；两仓库对 pymupdf 的版本约束互相矛盾，实际解析取决于 BabelDOC）。全链路 **零 pdfium 依赖**——它自己写内容流解释器，PyMuPDF 只当「对象存储 + xref 读写 + 光栅化」用。`new_parser/` 里的 "native" 指 BabelDOC 自研 Python 解释器，不是 Rust/原生运行时（grep `.so/.pyd/cargo` 零命中）。
- BabelDOC 自述短板（`docs/ImplementationDetails/PDFParsing/PDFParsing.md:116-131`）：简化图形模型、基础透明支持、简化字体度量。**这正是「插图保真」上 torcular 反超的机会点**——torcular 的渲染管线（透明组/pattern/soft mask/CMYK）已过 Allium 117 规则与 T2/T3 门禁，保真上限高于 BabelDOC 的重建式输出。

### BabelDOC 流水线（`format/pdf/high_level.py:60-75`）

Parse PDF → DetectScannedFile → LayoutParser → TableParser → ParagraphFinder → StylesAndFormulas → ILTranslator → Typesetting → FontMapper → PDFCreater → 子进程子集化字体 → 保存。解析前先做文件修复（`fix_null_page_content`/`fix_null_xref`/`fix_filter`/`fix_media_box`，:441-524、:795-820），部分修复注释直言 `# make pdfminer happy`（:464）。

## 2. BabelDOC「保插图」机制剖析（1:1 对齐的核心）

输出页**整体替换原内容流**，重发除文本外的一切（`document_il/backend/pdf_creater.py:1629-1750`）：

1. **解析期算子分类**：自研解释器（`new_parser/interpreter.py:240-315` 全算子表）把页面内容分成四类，携带捕获时的 CTM：
   - 路径 → `PdfCurve`（原始路径算子 + fill/stroke/even-odd + 剪裁快照，`il_creater_active.py:1154-1264`）；
   - `Do` → `PdfForm`（图像/表单 XObject，CTM 仿射分解 :1471-1523）；内联图 → `PdfInlineForm`（base64 数据 + 归一化参数 :1556-1601）；
   - `sh` → passthrough 绘制（:1266-1290）；
   - 非图形状态算子（颜色/gs/dash…）→ per-item passthrough 快照，逐项原样重发（`create_graphic_state` :946-1032）。
2. **文本剥离靠「不重发」**：每个 Form XObject 的 base operations（`new_parser/base_operations.py:39-62`）在解析时丢弃全部 `T*` 文本算子，只留状态前缀，zstd 压缩存 IL（`il_creater_active.py:358-363`）。
3. **原文擦除 = 白底矩形**：段落框（∪ 布局框）先画白矩形（render_order 10，`paragraph_finder.py:89-122`、`pdf_creater.py:881-897`）；`ocr_workaround` 模式下白矩形是唯一擦除手段，原字符以黑色最后重画（`il_creater_active.py:1395-1397`）。
4. **剪裁重放**：`W/W* n` 捕获为带 CTM 的 `ClipPathEvent`，渲染时把剪裁从捕获 CTM 变换到目标项 CTM 再发 `... W n`（`transform_clip_path` :262-287）。
5. **文字当剪裁蒙版压图**（render mode 7）：整个 `BT..ET` 块存为 `text_clip_passthrough_operation`，在下一个图像 `Do` 周围带补偿 `cm` 重放（`interpreter.py:686-702`、`_build_text_clip_passthrough_for_image` :1525-1539）。
6. **z 序保真**：全部 RenderUnit 按 `(render_order, sub_render_order)` 排序，render_order 来自原始流顺序计数器（`pdf_creater.py:66-68, 925-944, 232-234`）。
7. **资源修复**：重发算子后扫描流内容，把引用到的 ExtGState/Shading/XObject 补进流的 Resources 字典（`_ensure_stream_extgstate_resources` :777、`_ensure_stream_shading_resources` :794）。
8. **公式保矢量**：公式区字符/曲线/表单按原样附着到段落一起重发（`create_render_units_for_page` :862-921），不栅格化。
9. **扫描件检测复用同一机制**：剥掉字符重渲染，与原图 SSIM > 0.95 判定「文字不可见→扫描件」（`detect_scanned_file.py:151-172`）——**「去文本渲染」同时服务于擦除与检测**。

Type3 字号处理（`inverse_type3_font_size_for_tf` :137-157）、字体写失败重试跳过（:1620-1627）。

**对齐语义**：BabelDOC 的「对齐」是**段落区域级**——译文经缩放搜索（1.0 → 0.6 每次 −0.05，→ 0.1 每次 −0.1）塞回原段落框，塞不下先向下、再向右扩框（`typesetting.py:941-1076, 1628`）；页尺寸、插图坐标、z 序才是逐位对齐的。字形级对齐对译文本来就不可能。

## 3. 翻译软件对 PDF reader 的需求清单

按「BabelDOC 实际调用了什么」归纳，R# 编号后文引用。

| # | 需求 | BabelDOC 的用法 |
|---|---|---|
| R1 | **对象/流随机访问** | xref 对象读取（含继承 Resources 上溯）、解码后内容流（多流 Contents 合并）、原始对象文本解析（`new_parser/pymupdf_object_access.py`） |
| R2 | **全算子内容流解释** | q/Q/cm、颜色、路径、`sh`、`Do`、内联图、全部文本算子，产出 per-char 几何事件（text matrix × CTM、Tc/Tw/Tz/TJ kern 推进循环，`text_positioning.py:24-101`） |
| R3 | **字体解码 + 度量** | CMap/ToUnicode/Differences/base14/CID/Type3 解码、char width、per-glyph bbox（freetype）、descent 框（`runtime/font_*.py`） |
| R4 | **页面几何规范化** | CropBox/MediaBox/Rotate 读取；输出以 `cm -cropbox` 归一到零原点（`pdf_creater.py:1632-1642`） |
| R5 | **任意 DPI 光栅化**（可控旋转） | 布局模型输入 72dpi、扫描检测、调试（`raster_geometry.py:107-141`） |
| R6 | **内容流替换写回** | `set_contents`/`update_stream` 整页与 Form XObject 流替换、Resources 字典补写（`fontmap.py:249-281`） |
| R7 | **字体嵌入** | TTF 文件插入页面资源 + 子集化 + 保存后重写 ToUnicode CMap（`reproduce_cmap` :524-554）；glyph 查询 `has_glyph/char_lengths` |
| R8 | **页面组装** | `insert_pdf/insert_file/new_page/move_page/show_pdf_page`（双栏并排/交替输出、拆分合并、TOC 迁移 `high_level.py:736-791`） |
| R9 | **元数据** | producer 读写（兼防重翻译门闩 :157-169）；注释实际被主动清空（`high_level.py:470-471`） |
| R10 | **段落/行几何底座** | reader 提供 per-char box → 翻译层自己组段落（IoU 分派 + DBSCAN 兜底，`paragraph_finder.py:420-505`）；布局分类模型（DocLayout-YOLO ONNX）是翻译层职责，不是 reader 职责 |
| R11 | **「去文本渲染」** | 同一管线剥字符重渲染 → 扫描检测 + OCR workaround |
| R12 | **输出质量自检** | 保存后 `fix_cmap`、重抽取验证；pdf2zh 侧 CID>80% 即 `ExtractTextError`（`high_level.py:823-833`） |

翻译层排版（非 reader 需求，但决定对齐质量）：Go Noto Kurrent 等 CDN 字体资产 + sha 校验（`assets/assets.py:111-136`）、CJK/西文边界 0.5 空宽、行距 1.5/1.3、无真两端对齐（纯左对齐）。

## 4. torcular 现状映射

✅ = 已有；⚠️ = 部分；❌ = 缺失。

| 需求 | 状态 | torcular 依据 |
|---|---|---|
| R1 对象/流访问 | ✅ | `torcular-syntax`（vendored lopdf fork）+ `torcular-content` 全量解析；资源继承已处理（gates T2/T3 通过） |
| R2 内容流解释 | ✅ | `crates/torcular-content/src/interp.rs`（9370 行）：`/ActualText`、Tr 0-7、MCID、`finish_page() -> (LayoutPage, DisplayList)`；`LayoutPage` 的 `Glyph`（trm/bbox_tight/bbox_loose/advance/RTL/vertical，`torcular-layout/src/lib.rs:161-182`）超出 AWLTChar 的信息量 |
| R3 字体解码+度量 | ✅ | `font.rs`（decode/encode_text/widths/vertical W2、可回收 `font_data` 供重嵌入）、`cmap.rs`（预定义 CMap + ToUnicode）、`substitute.rs`（base-14 Foxit CFF + Liberation）；**⚠️ 无 shaping/kerning**（HarfRust 在 M4 路线 `docs/04-roadmap.md:236-237`） |
| R4 页面几何 | ✅ | layout 全程 PDF 用户空间微点（`lib.rs:13-15`）；web 侧已有 `/Rotate` 显示映射（`torcular-web/src/lib.rs:2274-2318`） |
| R5 光栅化 | ✅ | `torcular render`（`Viewport` 缩放）+ wasm tile 管线；`tools/pixel-diff.py` 现成 |
| R6 内容流替换 | ⚠️ | writer 能改流（`replace_text_in_place*` 重写 `Tj/TJ/'/"` 且跨 `Td/TD/Tm`，`torcular-write/src/lib.rs:440-597`）并嵌共享子集字体；**但没有「整页流替换 + 资源合并」入口**；解释器**没有算子字节区间捕获**（grep 无 base_operations 类似物）——BabelDOC 式「删 BT..ET、其余原样保留」缺最后一块 |
| R7 字体嵌入 | ✅ | `append_text_overlay_with_font`（subset Type0/CIDFontType2 + Identity-H + 生成 ToUnicode，`lib.rs:400-406`）；`subsetter` 0.2 子集化；⚠️ 保存后无 ToUnicode 复核（BabelDOC `reproduce_cmap` 等价物） |
| R8 页面组装 | ❌ | writer 所有入口都吃 `&PdfFile`，无 new-page/insert-page/show-pdf-page/TOC 复制 API；双栏并排、交替页、拆分合并均做不了 |
| R9 元数据 | ⚠️ | lopdf 可改 metadata；无 producer 门闩约定 |
| R10 段落几何底座 | ✅ | `LayoutPage`：run（0.102/0.6 em 词窗，pdfium 同参）/line（Bidi 逻辑序）/block（MCID 边界 + 阅读序）`lib.rs:260-691`；结构树 MCID 挂接（`structure.rs`）。**缺**：跨栏/双栏合并、段落框下扩邻居查询 |
| R11 去文本渲染 | ❌ | 无 skip-text 开关；`DrawList.ops` 公开 `Vec` 可自行过滤，但文本在 pattern/group/mask 嵌套 `DisplayList` 里（递归过滤可抄 `estimated_op_bytes`，`torcular-render/src/lib.rs:410-485`）；`GlyphRun` 是布局标记、真笔迹是 glyph 轮廓 Path（interp.rs:2737+），且 `GlyphSnap` 只挂在 mode-0 填充文本上——**过滤判据 = GlyphRun + 带 GlyphSnap 的 Path** |
| R12 输出自检 | ⚠️ | `translate --report` 已产出 scale/overflow/collision JSON（`main.rs:627-721`）、`--verify` 重抽取；缺渲染级 mask-diff |
| 加密输入 | ❌ | writer 拒写加密文档（`lib.rs:262`）；BabelDOC 同样不处理（靠 PyMuPDF 打开即败），非短期缺口 |
| OCR | ❌（刻意） | `docs/known-differences.md:142-143`「OCR 是外部管线」；Tr 3 隐形文本已抽取并上 DOM 层——**带 OCR 层的扫描件已可用**；纯图扫描件需要外接 OCR（refs/translate 两个项目同样只做检测不做 OCR） |

另有 `torcular translate` 端到端驱动（`main.rs:456-863`：--map/--font/--reflow/--bilingual/--in-place/--incremental/--dry-run）已是整条链路的 ~400 行参考实现。

## 5. 三条输出路线对比（面向 1:1 目标）

**路线 A —— 内容流手术（BabelDOC 同路）**：在原始流字节上删 `BT..ET`（及其间图形性算子），其余逐字节保留，追加译文流 + 资源合并。
- 插图保真：**构造性完美**（原算子未动，连 BabelDOC 重建丢失的透明组细节都保留）。
- 依赖：解释器加「文本对象字节区间捕获」（模式化改动，可仿照现有 `text_clip` 的捕获位）；writer 加整页流替换 + Resources 合并。
- 风险：删算子的边界（`BT..ET` 间夹带 `gs`/颜色属合法但罕见）；译文流仍要走 writer 嵌字体路径。

**路线 B —— DisplayList 重建**：过滤 `DisplayList` 文本 ops → 新译文 ops → 要么序列化回内容流（全新保真面，工作量大），要么栅格化贴回（视觉 1:1 但文本变图、不可选中）。
- 优点：插图由 torcular 高保真管线渲染，理论保真上限最高；兼作 R11 检测/QA 渲染。
- 风险：DisplayList→内容流序列化要重过一遍 Allium 级 parity（glyph snap、CMYK、pattern 嵌套）；栅格化路线牺牲文本层。**更适合当 QA/比对器，不适合当主输出**。

**路线 C —— 原位替换（现状 + harumi 同路）**：`replace_text_in_place` 字符串映射替换，插图构造性不动。
- 局限：只能等长/缩短替换，段落级扩缩译文（如中→英膨胀 1.5-2×）只能靠 shrink-to-fit，不重排、不跨行重组；作为 `--in-place` 精修模式保留价值高，做不了段落级翻译主路线。

**推荐组合**：A 为主路线（删原文 + 白底矩形由译文流首 op 承担 + 追加译文），C 作既有精修模式，B 的「去文本渲染」变体作扫描检测与验收 diff（原页 vs 输出页在段落框掩膜外逐像素 ≈ 0）。

## 6. 缺口清单（按优先级，均为后续工作项，本文不改码）

1. **P0 解释器文本区间捕获 / 去文本渲染开关** —— 擦除、扫描检测、QA diff 三用合一；改动面集中在 `interp.rs`（已有 text_clip 捕获先例）。
2. **P0 writer 页级内容流替换 API**：替换整页/某 Form XObject 的流 + 向 Resources 合并字体/ExtGState/Shading/XObject 引用（BabelDOC `_ensure_*` 对应物）。
3. **P1 shaping（rustybuzz）+ 带 kern 的译文测宽** —— M4 已列（`docs/04-roadmap.md:236-237`）；没有它 scale-fit 搜索会系统性偏宽。
4. **P1 段落重排引擎**：逐语言断行（CJK 字级/西文词级/禁则）、行距、scale-fit 二段搜索、向下/右扩框（需 LayoutPage 邻居查询）、白底矩形并入译文流。
5. **P1 页面组装 API**：insert/embed page（双栏并排 `show_pdf_page` 等价物 + 旋转补偿）、交替页、TOC 复制、producer 元数据。
6. **P2 保存后 ToUnicode 复核**（`reproduce_cmap` 等价物）保证输出可复制/检索。
7. **P2 渲染级验收**：段落框掩膜像素 diff（`tools/pixel-diff.py` 扩展）+ `--report` 阈值进 gate。
8. **P3 加密文档只读→可解密写回**（当前直接拒绝）。

## 7. 「1 vs 1 完全对齐」验收建议

- 页框：MediaBox/CropBox/Rotate 逐位相等；非文本区像素 diff = 0（同一 DPI，掩膜 = 译文段落框 ∪ 其扩框）。
- 文本区：段落框 IoU、译文全部落在框内或上报扩框；`--report` overflow/collision 为 0 才算过。
- z 序：白底矩形与译文 render_order 高于同区域原文本、低于后绘图形——用「文字压图」样张（render mode 7）验证不吞图。
- 复现样张集：xfermodes/TCPDF 已有门禁语料直接复用做「翻译后 diff」回归。
