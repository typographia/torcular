# PDFium 写侧能力评估：保排版翻译回写

> 读侧已有结论（[[cross-pdfium-api-adequacy]]：版面分析 99.5% 覆盖）；本文只评估**编辑/回写**能力——能不能用 pdfium 直接做「删原文 → 插译文 → 存盘」
>
> **状态更新（2026-10-18）**：本地 fork 已从 `98be17817` 快进到 `72c5eb114`，本文 §3.1/§3.2 记录的上游缺口（字体子集化、`SetFontSize`）**现在都已包含在本地基座里**；同步过程见 [[pdfium-fork-sync]]
>
> 证据来源：本地 `pdfium/`（embedpdf fork，`98be17817`，2026-03-17，当前 `wasi` 分支）、`public/*.h` 全部声明、`core/fpdfapi/edit/`、`fpdfsdk/` 实现与上游 embeddertest
> See also: [[cross-pdfium-api-adequacy]], [[cross-qpdf-vs-pdfium]], [[odl-pdfium-cos-analysis]], [[cross-pdf-translate-toolchain]]

## 一、结论速览

| 能力 | pdfium | 结论 |
| --- | --- | --- |
| 页面增删/重排/旋转/Box | `FPDFPage_New/Delete`、`FPDF_MovePages`（实验） | ✅ 够用 |
| 页面对象增删改 | `InsertObject(AtIndex)`、`RemoveObject`、`Destroy`、`SetIsActive`、`Transform(F)`、`SetMatrix` | ✅ 够用（对象级，非流级） |
| 新建文本对象 | `FPDFPageObj_NewTextObj`（标准 14 字体）、`CreateTextObj`（自载字体） | ✅ |
| 修改已有文本 | `FPDFText_SetText` / `SetCharcodes` | ⚠️ **受原字体字形集限制** |
| 改字体 / 改字号 | 无 `SetFont`；`FPDFTextObj_SetFontSize` **上游 2026 年新增** | 🟡 本地 fork 尚无；改字体仍要重建 |
| 文本重排/换行/自适应 | 无 | ❌ 需自算 |
| 图片插入 | `NewImageObj` + `LoadJpegFile(Inline)` / `SetBitmap` | ✅ |
| 路径绘制 | `CreateNewPath/Rect` + MoveTo/LineTo/BezierTo + SetDrawMode | ✅ |
| 注解 | `FPDFAnnot_*` 129 个（含 `SetAP`、`GenerateAppearance`） | ✅ 充分 |
| 表单填写 | `FPDFAnnot_SetStringValue` + `FORM_*` 42 个（Replace/Undo/Redo） | ✅ 充分 |
| 涂黑删除原文 | `EPDFText_RedactInRect/InQuads` + `EPDFPage_ApplyRedactions` | 🟡 实验性，未进 pdfium-render |
| 保存 | `FPDF_SaveAsCopy(document, writer, flags)`，支持增量 | ✅ |
| **字体子集化** | 上游 2026 年已落地 `CPDF_FontSubsetter`（HarfBuzz）；本地 2026-03 fork 中仍是 no-op | 🟡 升级上游即可解决 |

## 二、写侧 API 清单（本地 fork 实测）

### 2.1 文档/页面级（fpdf_edit.h）
`FPDF_CreateNewDocument` `FPDFPage_New` `FPDFPage_Delete` `FPDF_MovePages`(实验) `FPDFPage_GetRotation/SetRotation` `FPDFPage_TransformAnnots` `FPDFPage_HasTransparency`
Box 与裁剪在 fpdf_transformpage.h：`Set/GetMediaBox|CropBox|BleedBox|TrimBox|ArtBox`、`FPDFPage_TransFormWithClip`、`FPDFPage_InsertClipPath`

### 2.2 页面对象级
`FPDFPage_InsertObject(AtIndex)` `FPDFPage_RemoveObject`(实验) `FPDFPageObj_Destroy` `FPDFPageObj_SetIsActive`(实验，隐藏而不删除) `FPDFPageObj_Transform/TransformF` `GetMatrix/SetMatrix` `GetBounds/GetRotatedBounds` `Set/GetStrokeColor|FillColor|StrokeWidth|BlendMode|DashArray|LineJoin|LineCap` `FPDFPageObj_AddMark/GetMark`（marked content）

### 2.3 文本与字体
- 创建：`FPDFPageObj_NewTextObj(doc, font_name, size)`、`FPDFPageObj_CreateTextObj(doc, font, size)`
- 改字：`FPDFText_SetText`（整段替换）、`FPDFText_SetCharcodes`(实验，直接喂 charcode)
- 字体装载：`FPDFText_LoadFont`（Type1/TTF，ToUnicode 等自动生成）、`FPDFText_LoadStandardFont`（标准 14 字体）、`FPDFText_LoadCidType2Font`（**ToUnicode 与 CIDToGIDMap 由调用方提供**）
- 查询：`FPDFTextObj_GetText/GetFontSize/GetFont/GetRenderedBitmap`、`FPDFFont_GetBaseFontName|FamilyName|FontData|IsEmbedded|Flags|Weight|ItalicAngle|Ascent|Descent|GlyphWidth|GlyphPath`
- 渲染模式：`FPDFTextObj_Get/SetTextRenderMode`（可做隐形文字层 / OCR 文本层）

### 2.4 图像与路径
图像：`FPDFPageObj_NewImageObj` `FPDFImageObj_LoadJpegFile(Inline)` `SetBitmap` `SetMatrix` `GetBitmap/GetRenderedBitmap/GetImageData{Decoded,Raw}/GetImageMetadata/GetIccProfileDataDecoded`
路径：`FPDFPageObj_CreateNewPath/CreateNewRect` `FPDFPath_MoveTo/LineTo/BezierTo/Close/SetDrawMode` + 段查询

### 2.5 注解与表单
`FPDFAnnot_*` 129 个：创建/删除、`SetRect` `SetColor` `SetBorder` `SetStringValue` `SetAP` `SetFocusableSubtypes` `AddInkStroke` `SetURI` `SetFontColor` `AddFileAttachment`、扩展项 `EPDFAnnot_GenerateAppearance(WithBlend)` `EPDFAnnot_ApplyRedaction` `EPDFAnnot_Flatten`
表单：`FORM_ReplaceSelection` `FORM_ReplaceAndKeepSelection` `FORM_SelectAllText` `FORM_Undo/Redo` `FORM_ForceToKillFocus` `FPDF_FFLDraw`（把表单渲染进页面）
本 fork 额外提交：`EPDFAnnot_HasAppearanceStream`、caret/文本框 AP 生成、`EPDFAnnot_SetRotate`、cloudy border（`98be1781` 附近 8 个提交）

### 2.6 保存
`FPDF_SaveAsCopy(document, FPDF_FILEWRITE*, flags)`、`FPDF_SaveWithVersion`
flags（public/fpdf_save.h:44-54）：`FPDF_INCREMENTAL`、`FPDF_NO_INCREMENTAL`、`FPDF_REMOVE_SECURITY`、`FPDF_SUBSET_NEW_FONTS`

## 三、四个硬缺口（含源码证据）

### 3.1 字体子集化没有实现
- `public/fpdf_save.h:52-54` 定义 `FPDF_SUBSET_NEW_FONTS (1 << 3)`，注释写「Experiment. Subsets any embedded font files for new text objects added to the document.」
- `core/fpdfapi/edit/cpdf_creator.h:37`：`// TODO(crbug.com/42270430): Implement font subsetting.`，`kSubsetNewFonts` 只在创建掩码里出现，**无任何消费点**
- 上游测试自我证明：`fpdfsdk/fpdf_save_embeddertest.cpp:368-390`，加/不加该 flag 保存结果都是 5001 字节，且带 `TODO(crbug.com/476127152): File size increase should be smaller`
- 影响：用 `FPDFText_LoadFont` 嵌入 CJK 字体 → 整个字体进文件（10–17MB/字体，多语言页面体积失控）
- 正解：走 `FPDFText_LoadCidType2Font`，由调用方给出 ToUnicode 与 CIDToGIDMap，嵌入**自己预子集**的字体（Typst `subsetter` / pyftsubset / harumi 的 allsorts 路径）

> **更新（2026-10-18 联网复核）**：上游 main 已经实现子集化——新增 `core/fpdfapi/edit/cpdf_fontsubsetter.{cpp,h}`（版权头 2026，内部使用 HarfBuzz）+ `cpdf_font_util.{cpp,h}` + `cpdf_fontsubsetter_embeddertest.cpp`，并且 `CPDF_Creator` 里 `subset_new_fonts_` 已经真正接线（`cpdf_creator.cpp:205` 调用 subsetter，`:621` 从 flag 赋值）。
>
> 相应提交：`4f046db Introduce CPDF_FontSubsetter to subset new fonts on PDF save`、`f003de8 Add third_party/harfbuzz-ng dependency`，之后还在收尾（`Update PDF objects correctly when subsetting OpenType CFF fonts`、`Add a prefix to font subset name`、`Add a CPDFFontSubsetter test for standard fonts`）。CL 自述「仍有 TODO 才能完全符合 PDF 规范，但部分阅读器已能正常渲染」，且**不支持 Type 1 字体**。
>
> 本仓库（2026-03 的 embedpdf fork）不含这些文件，所以本地仍应视为 no-op；升级上游或 cherry-pick 即可。

### 3.2 改不了已有文本对象的字体和字号（本地版本）
`public/` 全量扫描：无 `SetFont` / `SetFontSize` / `SetFontName`，只有 `FPDFTextObj_GetFontSize`、`FPDFTextObj_GetFont`。
→ 改字号只能用 `FPDFPageObj_SetMatrix` 缩放（会连带字距/基线），改字体只能 `Destroy` 后重建。

> **更新（2026-10-18 联网复核）**：上游 main 已新增 `FPDFTextObj_SetFontSize` 与 `FPDFText_SetPositions`（逐字符绝对定位，`SetAbsolutePositions` + `SetDirty`），另有 `FPDFPageObj_AddExistingMark`、`FPDFPath_GetBezierControlPoints`、`FPDFPageObj_GetRendered{Fill,Stroke}Pattern`；`FPDFPage_InsertObject` 改为返回 bool；`FPDFText_SetText/SetCharcodes` 的崩溃也刚修（`6d88cd2`）。**`SetFont`（换字体）仍然没有** —— 跨语言翻译的"新建文本对象"路线不变。

### 3.3 原地改文字受原字体字形集限制（跨语言基本不可用）
`fpdfsdk/fpdf_edittext.cpp` 的 `FPDFText_SetText` 实现：

```cpp
for (wchar_t wc : encodedText) {
  pTextObj->GetFont()->AppendChar(&byteText, pTextObj->GetFont()->CharCodeFromUnicode(wc));
}
```

而 `core/fpdfapi/font/cpdf_font.cpp:142-148`：

```cpp
return to_unicode_map_ ? to_unicode_map_->ReverseLookup(unicode) : 0;
```

未命中返回 0 → `.notdef`。原始 PDF 的嵌入字体几乎总是**子集**（只有原文用到的字形），英文子集里没有汉字 → 英译中原地替换必然出豆腐块或空白。因此跨语言翻译只能「新建文本对象 + 处理/隐藏原对象」。

### 3.4 没有重排、换行与自适应
文本对象 = 一段 run；没有断行、没有盒内缩放、没有溢出策略。需要自己实现（harumi-ai 的 `OverflowStrategy::Shrink{min_font_size}` / `Truncate` 就是这层）。

### 3.5 附带的语义陷阱
- 改动后**必须** `FPDFPage_GenerateContent(page)`，否则保存后丢失（public/fpdf_edit.h:246-254）；该函数按 pdfium 的对象模型**整页重生成内容流**，pdfium 不支持的算子无法回写
- `FPDFPage_RemoveObject` 之后，该页所有 `FPDF_TEXTPAGE` 句柄失效（头文件明确写了）
- `FPDFPage_RemoveObject` / `FPDFPageObj_SetIsActive` / `FPDF_MovePages` / `EPDF*` 均为实验性 API，接口不保证稳定

## 四、三条接入路线

**A. 混合（推荐）**：pdfium 负责读侧——页/字符 bbox、字体、路径、图像、结构树、渲染（你已有 WASI 构建）；写侧交给 `lopdf`（对象级、可控）或 `harumi`（现成回写层）。优点是绕开 3.1–3.4 全部缺口，缺点是两套文档模型之间要按坐标对齐。

**B. 全 pdfium**：读 → 新建文本对象（自带 CJK 字体）→ 删除/隐藏原对象 → `GenerateContent` → `SaveAsCopy`。必须：① 用 `LoadCidType2Font` 嵌入**预子集**字体并自备 ToUnicode/CIDToGIDMap；② 自实现断行与缩放；③ 注意 `GenerateContent` 的回写保真。适合对象少、结构简单的页面。

**C. 在自家 fork 里补**：既有 fork（embedpdf/pdfium + `wasi` 分支）已在上游之上加过注解 AP/border 系列，说明 patch 流程可行；但核心源码 5135 个文件，当前落后 22 个提交。优先补的应是 `kSubsetNewFonts` 的真实实现或细粒度文本 API（`SetFont`/`SetFontSize`/run 级替换），而不是重写排版。

## 五、与两个 Rust 回写库的能力对照

| 能力 | PDFium | harumi | pdf_oxide |
| --- | --- | --- | --- |
| 字体子集化 | 🟡 上游 2026 已实现（HarfBuzz，`CPDF_FontSubsetter`）；本地 fork 未含 | ✅ allsorts + CID/CMap 全自动 | ✅ Typst `subsetter` + GlyphRemapper |
| 改字体/字号 | 🟡 上游新增 `FPDFTextObj_SetFontSize`/`FPDFText_SetPositions`；仍无 `SetFont` | ✅ 重建 + `resubset` | ✅ 编辑 API |
| 原地改文字 | ⚠️ 受字形集限制 | ✅ `TranslationMode::InPlace`（含多句 `Td` 回退） | ⚠️ 视实现 |
| 断行/缩放/溢出策略 | ❌ | ✅ `OverflowStrategy` | 需自算 |
| 扫描件覆盖 | 🟡 `EPDFText_RedactInRect` | ✅ `InputTextSource::OcrJson` | — |
| 读侧（bbox/字体/路径/结构树） | ✅ 最强（见 [[cross-pdfium-api-adequacy]]） | 基础 | 强（表格/Markdown） |
| WASI/WASM | ✅ 已有自家分支 | ✅ 官方支持 | — |
| 许可 | BSD-3-Clause | MIT OR Apache-2.0 | MIT OR Apache-2.0 |

## 六、给本项目的建议

1. 读侧继续用 pdfium（WASI 分支），**写侧不要指望本地 fork 里的 `SUBSET_NEW_FONTS`**（上游已实现，本地未同步）。
2. 若坚持全 pdfium：把「子集化 + ToUnicode/CIDToGIDMap 生成」做在 Rust 侧（Typst `subsetter` + `klippa`/自算 CMap），再用 `LoadCidType2Font` 注入 —— 这条路的坑与 harumi `pdf_incremental.rs` 面对的一致。
3. 需要长期可控的 CJK 回写，评估直接复用 harumi 的字体/回写模块（MIT/Apache，可 vendor），把 pdfium 留在读侧与光栅质检。
4. 无论哪条路线，都要在几个真实样本上验证：子集字体原地替换、`GenerateContent` 后未支持算子的保真、增量保存（`FPDF_INCREMENTAL`）对签名/线性化的影响。

## 七、上游与社区对写侧的增强（2026-10-18 检索）

### 7.1 上游 pdfium main（正在快速补齐）

| 变更 | 内容 | 对我们的意义 |
| --- | --- | --- |
| `CPDF_FontSubsetter` + `cpdf_font_util` | 保存时对新嵌入字体做子集化，HarfBuzz 实现，只生成覆盖对象、不改内存文档 | 3.1 缺口已被上游解决（不支持 Type 1） |
| `FPDFTextObj_SetFontSize` | 直接改文本对象字号 | 不再需要矩阵缩放 |
| `FPDFText_SetPositions` | 逐字符绝对定位（`SetAbsolutePositions`） | 断行、两端对齐、字距微调有了官方入口 |
| `FPDFPageObj_AddExistingMark`、`FPDFPath_GetBezierControlPoints`、`FPDFPageObj_GetRendered{Fill,Stroke}Pattern` | 内容标记/路径/图案 | 结构保真与调试 |
| `FPDFPage_InsertObject` 返回 bool；`FPDFText_SetText`/`SetCharcodes` 崩溃修复 | 稳定性 | 写侧更可靠 |
| 可插拔字体后端（`pdf_enable_fontations`，从 Skia 建 fontations font mgr；"initialize PDFium with a font backend library"） | PDFium 正在接入 fontations（Rust 字体栈） | 自建 WASI 构建时可选择后端，体积/许可需复评 |

> ⚠️ **GitHub 镜像 `chromium/pdfium` 已停更**（HEAD `a8432342`，2025-11-19）。查上游一律用 `pdfium.googlesource.com/pdfium/+/refs/heads/main/...`（`?format=TEXT` 取原始内容为 base64），不要用 `raw.githubusercontent.com/chromium/pdfium`。

### 7.2 第三方 fork / 发行版

| 项目 | 做了什么 |
| --- | --- |
| **embedpdf/runtime**（原 embedpdf/pdfium，即本项目正在维护的 fork） | "PDFium, extended for editing"：`EPDFAnnot_*`（AP 生成/导出、`SetAppearanceFromPage`、border effect + 云朵边框、opacity/blend/rotate、overlay text）、redaction（`EPDFAnnot_ApplyRedaction`/`Flatten`、`EPDFPage_ApplyRedactions`、`EPDFText_RedactInRect/InQuads`）、`EPDFPage_GetAnnotByName/RemoveAnnotByName`、`EPDFDoc_GetPageObjectNumberByIndex`。**核对结论：上游 `public/fpdf_annot.h` 里 89 个 API 全部是 `FPDFAnnot_` 前缀，零个 `EPDF_`** ⇒ 这整套都是 fork 独有资产 |
| [jmckalex/pdfium-ocg](https://github.com/jmckalex/pdfium-ocg) | 补上缺失的 optional content（图层）API：`fpdf_ocg.h` + 8 个补丁 + 移植到 EmbedPDF 的 WASM 构建 + Layers 面板 |
| [MohamedRejeb/pdfium-patched](https://github.com/MohamedRejeb/pdfium-patched) | 二进制发行版：把若干内部 C++ 访问器导出为 `FPDF_EXPORT`，drop-in 兼容 bblanchon 的包 |
| [gradescope/pdfium](https://github.com/gradescope/pdfium) / [OlexiyKhokhlov/PDFium](https://github.com/OlexiyKhokhlov/PDFium) | JPEG 导出 / CMake 化构建 |
| [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)、[paulocoutinhox/pdfium-lib](https://github.com/paulocoutinhox/pdfium-lib)、[run-llama/pdfium-binaries](https://github.com/run-llama/pdfium-binaries) | 预编译二进制分发（LlamaParse 有自家 fork，liteparse 生态在用） |
| [openclaw/clawpdf](https://github.com/openclaw/clawpdf)、[hyzyla/pdfium](https://github.com/hyzyla/pdfium) | 零依赖 WASM 绑定 / TS 包装（浏览器与 Node） |

### 7.3 用 pdfium 做"真文字编辑"的成品（可参考其实现路径）

- [kudosscience/pdf-chisel](https://github.com/kudosscience/pdf-chisel)：Electron 离线编辑器，双击改文字、替换图片、撤销重做
- `muhammad-ishfaq-imaginationai/pdfium-editor-web`：WASM 版 PDFium + 同一套 C++ 编辑核心，浏览器里编辑真实文字层（仅发布构建产物，源码闭源）
- [Hmivc/DotPdfium](https://github.com/Hmivc/DotPdfium)：.NET 包装，在 pdfium 之上扩了编辑能力
- 老牌参考：[ken-sands/PDFium-Editor](https://github.com/ken-sands/PDFium-Editor)（2017，去 v8 的编辑 fork）

### 7.4 结论

写侧不是"没人做"，而是**上游这两年在集中补**（子集化、字号、定位、稳定性），社区 fork 在补**注解/redaction/图层**这类产品向能力。真正仍然没人做的是**排版语义层**（断行、盒内自适应、跨栏重排）——那部分依旧要自研，或交给 harumi / BabelDOC 这类上层。
