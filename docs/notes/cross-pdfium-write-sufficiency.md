# PDFium 写入能力是否足够：对典型 PDF 翻译工具的逐项核对

> 把 harumi / BabelDOC(+pdf2zh_next) / RetainPDF / pdf_oxide / pdfcraft 的**实际写操作**映射到本地 PDFium（embedpdf fork @ `72c5eb114`，含上游 2026 新 API 与 522 个 `EPDF_*` 扩展），给出分场景的"够/不够"结论
>
> See also: [[cross-pdfium-edit-adequacy]], [[pdfium-fork-sync]], [[cross-pdf-translate-toolchain]], [[cross-pdfium-api-adequacy]]

## 一、五个工具的真实写入路线（源码结论）

| 工具 | 写出方式 | 关键依赖 | 底板 |
| --- | --- | --- | --- |
| **harumi / harumi-ai** | 手术式：**追加**新内容流（`q/Q` 包裹原文）＋改写已有 `Tj/TJ` 字节；整档重写保存（仅签名走增量） | lopdf 0.42、ttf-parser；**无 shaping**；自研 glyf 子集化 + Type0/CIDToGIDMap/ToUnicode/`W` | 原对象图保留 |
| **BabelDOC（+ next）** | 重绘式：用 PyMuPDF 把每页内容流**整体替换**为新内容；dual 模式新建页 `show_pdf_page` 并排 | PyMuPDF（唯一写库）、freetype-py、rtree、DocLayout ONNX；`subset_fonts()` 子进程 60s 超时 | 原页字典/Box 保留，内容流丢弃 |
| **RetainPDF** | 叠加式：自研 Node 引擎（fontkit 子集）或 Typst 生成 overlay PDF → **pikepdf `add_overlay` 原位叠加**；扫描件先改写底图/采样盖框 | PyMuPDF、pikepdf、fontkit、typst、MathJax、gs(可选) | 页对象身份保留（书签有效） |
| **pdf_oxide** | 库级全功能：builder 生成 + 编辑 DOM + 增量保存；子集化用 Typst `subsetter`；harfrust shaping；taffy 断行 | subsetter、harfrust/fontdb、taffy、unicode-linebreak | 新建为主，编辑有限 |
| **pdfcraft** | 保真编辑：COS 模型 COW + 默认 ObjStm + 增量 append；文本 replace/rewrap；**无子集化**（整字体嵌入） | hayro(渲染)、lopdf、skrifa/harfrust、RustCrypto | 高度保真 |

**共性**：五家都把「断行/字号自适应/碰撞/段落合并」做在**自研层**，没有一家指望底层 PDF 库提供排版语义。

## 二、写操作 → PDFium 能力核对

| 写操作（谁需要） | 上游 pdfium | 本地 fork 扩展 | 结论 |
| --- | --- | --- | --- |
| 新建文本对象（任意 CJK 字体） | `FPDFText_LoadFont/LoadCidType2Font` + `FPDFPageObj_CreateTextObj` | `EPDFFont_RegisterMemFont(64)`、`EPDFFont_AddFallbackFont` | ✅ |
| 字体子集化 | `CPDF_FontSubsetter`（HarfBuzz）+ `FPDF_SUBSET_NEW_FONTS`；**不支持 Type1**，且**只子集"新嵌入"的字体** | `EPDFDoc_SetFontEmbeddingPolicy(SUBSET)` + `EPDFFont_GetEmbeddingPermission/AuthorizeEditing` | ✅ |
| 改字号 / 逐字定位 | `FPDFTextObj_SetFontSize`、`FPDFText_SetPositions` | 同 | ✅ |
| 换字体（已有文本对象） | `SetFont` 仍不存在，需重建对象 | 同 | 🟡 |
| Unicode→GID / shaping | 无公共 shaping API；`FPDFText_SetText` 走字体 ToUnicode 反查（子集字体缺字→notdef），`SetCharcodes` 由调用方给 charcode | `EPDFText_GetCharToTextMap`（仅读） | 🟡 拉丁+CJK 可行，复杂文字须自备 GID |
| 原地改文字且保留对象图（harumi） | `FPDFText_SetText` 只改文字内容，不能改 op 序列 | 同 | 🟡 达不到 op 级编辑 |
| 抑制/删除原文对象 | `FPDFPage_RemoveObject`(实验)、`FPDFPageObj_SetIsActive`、`Destroy` | `EPDFPage_RemoveAnnot*`、`PromoteInlineAnnotsRaw` | ✅（对象级） |
| **真删除原文内容**（涂黑/擦除） | ❌ 无 | `EPDFText_RedactInRect/InQuads` + `EPDFPage_ApplyRedactions` + `EPDFAnnot_ApplyRedaction/Flatten` | ✅ **fork 才有** |
| 白色矩形遮盖 | `FPDFPageObj_CreateNewRect` + `SetFillColor` | 同 | ✅ |
| 页面插入/删除/重排/导入/合并 | `FPDFPage_New/Delete/MovePages`、`FPDF_ImportPages(ByIndex)`、`FPDF_NewXObjectFromPage` | `EPDFPage_InsertBlankRaw`、`EPDFDoc_DeletePageByObjectNumber`、raw 导入导出 | ✅ |
| **并排双语页（双页合一）** | `FPDF_ImportNPagesToOne`（N-up）+ `CopyViewerPreferences` | 同 | ✅ 原生支持 |
| 图片替换（扫描底图/公式位图） | `FPDFImageObj_SetBitmap/LoadJpegFile(Inline)` | `EPDFImageObj_SetPng/SetJpeg` | ✅ |
| 注解 AP 生成 | 只有 `FPDFAnnot_SetAP`（要自备外观流） | `EPDFAnnot_GenerateAppearance(WithBlend)`、`GenerateFormFieldAP`、`UpdateAppearanceToRect`、`NotifyGenerateAppearance` | ✅ fork |
| 表单填写/重建 | `FPDFAnnot_SetStringValue` + `FORM_*`（含 `FORM_ReplaceSelection`、Undo/Redo） | `EPDFForm_CreateField/SetFieldValue/RedrawFieldWidgets/Repair/ExportFDF/XFDF` | ✅ fork |
| 书签 / 命名目标 | ❌ 只读 | `EPDFBookmark_*`、`EPDFDest_*`、`EPDFNamedDest_*`、`EPDFDoc_SetNamedPage` | ✅ fork |
| 数字签名（增量写） | ❌ 只读（`FPDFSignatureObj_Get*`） | `EPDFSig_Seal/WriteContents/Prepare/ByteRange` + `EPDFDoc_OpenRevision/CompareRevisions` | ✅ fork |
| 元数据 / 页 Box / 旋转 | `FPDFCatalog_SetLanguage`、`FPDFPage_Set*Box`、`SetRotation`、`TransformAnnots` | `EPDF_SetMetaText/Trapped`、`EPDFDoc_SetPageRotationByObjectNumber`、`PieceInfo` 读写 | 🟡 上游残缺、fork 补齐 |
| 图层（PDF OCG） | ❌ 无 `fpdf_ocg.h` | `EPDFLayer_*` 是**base+delta 增量层**（`OpenLayer`/`BeginTransaction`/`SaveDelta`），**不是 OCG** | ❌ 仍缺（需外部补丁，见 jmckalex/pdfium-ocg） |
| **Tagged PDF 结构树写** | ❌ 33 个 `FPDF_StructTree_*` 全是读 | 新增内容可 `FPDFPageObj_AddMark/Set*Param` 打 marked content，但结构树本体仍不能写 | ❌ 与 pdf_oxide「新建文档可产出合规标签树」差距明显 |
| **未知算子保真** | `FPDFPage_GenerateContent` 按 pdfium 对象模型**整页重生成**内容流；pdfium 不认识的算子无法回写 | 同（仅 dirty 流才重生成，未改动的页保持原流） | 🟡 需按目标文件评估风险 |
| 增量保存 | `FPDF_SaveAsCopy(..., FPDF_INCREMENTAL)`、`FPDF_REMOVE_SECURITY` | `EPDF_SaveAsCopyEx`（额外报告"是否真的变了"）、`EPDF_RemoveEncryption/SetEncryption` | ✅ / ✅ 加密写 `protect`（AES-256，`edit` feature） |
| 断行 / 盒内自适应 / 碰撞检测 | ❌ | ❌（只有测量原语：`FPDFFont_GetGlyphWidth`、`FPDFTextObj_GetRenderedBitmap`） | ❌ **必须自研**（五家工具都如此） |
| 段落合并 / 跨栏跨页 / 阅读顺序 | ❌ | ❌（读侧有字符级 box，足够喂给自研或 ONNX 版面模型） | ❌ 自研或外部模型 |

## 三、分场景结论

| 场景 | 代表工具 | 用 PDFium 够不够 | 缺口在哪 |
| --- | --- | --- | --- |
| **A. 重绘式整页翻译**（改字号+新建文本+双页对照+子集化） | BabelDOC / pdf2zh-next / RetainPDF 的 rpr 引擎 | **够**（甚至比 PyMuPDF 路线更省心：`ImportNPagesToOne` 原生做并排） | 只有"排版语义层"要自研；注释/结构树保真度差 |
| **B. 手术式回写**（保留对象图、op 级替换 `Tj`、增量） | harumi | **不够** | 无 op 级内容流 API；`GenerateContent` 整页重生成 |
| **C. 扫描件遮罩 + 叠加** | RetainPDF / harumi-ai 扫描路线 | **够** | 上游要自己画白框；真删除要靠 fork 的 redaction |
| **D. 高保真/合规输出**（Tagged PDF、OCG、未知算子、线性化） | pdfcraft / pdf_oxide | **不够** | 结构树不可写、OCG 缺失、未知算子可能被丢 |
| **E. 注解/表单/书签/签名/测量** | 产品化需求 | 上游不够、**fork 够** | 依赖 `EPDF_*`（Apache-2.0，但属 fork 扩展，上游不保证兼容） |

## 四、替代架构：独立构造"译文页" + 页级合并

> 思路：**不改原页**，另建一个高保真的译文页，再用页级工具合并/叠加。它把 pdfium 的两个短板（op 级内容流编辑、`GenerateContent` 整页重生成的算子丢失）整个绕开。

### 4.1 三种"打底"方式

| 方式 | 做法 | 保真度 | 适用 |
| --- | --- | --- | --- |
| **向量打底（首选）** | 新页 + 原页作为 **Form XObject** 引用：`FPDF_NewXObjectFromPage(dest, src, i)` → `FPDF_NewFormObjectFromXObject()` → `FPDFPageObj_Transform/SetMatrix` 铺满 → `FPDFPage_InsertObject`，再叠加译文文本对象 | ⭐⭐⭐⭐⭐ 原页字体/图元/矢量原封不动，无栅格化 | 数字 PDF 翻译 |
| overlay 叠加 | 不动原页，把译文字层追加成本页的新内容流（RetainPDF 用 `pikepdf add_overlay`） | ⭐⭐⭐⭐ | 想保留页对象身份（书签/命名目标有效） |
| 重排重建 | Typst/自研引擎按 layout 重建整页（RetainPDF 的 `typst_visual`） | ⭐⭐⭐（与原版面脱钩） | 扫描件、无文字层 |

**关键洞察**：一旦用"向量打底"，"其它工具"只需要负责**文字层**（写文本对象 + 字体子集化 + 断行），不需要处理原页图形，对写入器的要求大幅下降。

### 4.2 页级合并原语（本地 fork 实测）

| API | 作用 | 备注 |
| --- | --- | --- |
| `FPDF_ImportPagesByIndex(dest, src, indices, len, index)` | 按索引拷页进目标文档 | 实验性 |
| `FPDF_ImportPages` | 拷连续页段 | |
| `FPDF_ImportNPagesToOne(src, w, h, nx, ny)` | **N-up 合成**，返回新文档 | 天然做左右/上下双语对照 |
| `FPDF_NewXObjectFromPage` | 跨文档**引用**原页为模板（不拷贝整页） | 句柄生命周期绑 `dest_doc` |
| `EPDF_LoadBaseDocument` + `EPDFLayer_OpenLayer/OpenLayerArtifact` + `SaveDelta/SaveLayerArtifact` | **base 冻结 + delta 层**：原文字节不变，编辑落在 overlay，保存出 delta（带归属校验） | 最贴合"原文不动"的增量交付 |
| `EPDFDoc_ExportDictRawToOwnedBuffer` / `ImportDictRaw`、`EPDFPage_ExportAnnotsRawToOwnedBuffer` / `ImportAnnotsRaw`、`ExportDrawing` / `ImportDrawing`、`ExportPagesFlattened` | 跨文档搬运字典/注解/图形/capture | fork 独有，保真搬运 |
| 外部替代 | pikepdf `copy_foreign`（保留页对象身份）、PyMuPDF `insert_pdf`、lopdf 对象手术、qpdf | 工具链外的页级合并 |

### 4.3 合并时最容易丢的东西（核对清单）

- **页 Box 必须一致**：MediaBox/CropBox/Rotate 差一点就可能错位（RetainPDF 的合并器在 0.5pt 容差外**直接拒绝**）
- **书签/命名目标**：整页拷贝后目标可能失效；用 pikepdf 式"保留页对象身份"的合并可救
- **注解/链接/表单**：`ImportPages` 会带注解；但跨页拼装的 AcroForm 字段名冲突需要处理
- **Tagged 结构树**：合并后 MCID 失效，RetainPDF 选择直接删 `StructTreeRoot/MarkInfo/StructParents`
- **OCG 图层**：base 文档的图层开关状态不会自动继承到新页
- **字体/图片去重**：多份 XObject 引用同一资源不会重复，但跨文档导入会复制 → 合并后建议按内容哈希去重（RetainPDF 的做法）
- **增量保存**：新增页必须全量重写；只有注解类修改能走 `FPDF_INCREMENTAL`

### 4.4 建议的三段式流水线

```
① 读（pdfium 读侧：字符 bbox / 字体 / 路径 / 结构树 / 渲染）
② 排版决策（自研或 harumi 的断行+收缩+碰撞；扫描件走 Typst）
③ 生成译文页（新 doc：原页 XObject 打底 → 注册 CJK 字体 → 写文本对象）
④ 合并（pdfium ImportPages / ImportNPagesToOne / EPDFLayer delta；
        需保书签时改用 pikepdf copy_foreign）
⑤ 质检（pdftoppm + 视觉比对 / FPDFTextObj_GetRenderedBitmap）
```

**代价**：交付形态变成"并排/对照/替换"三选一；原页注解与结构树的自动继承丢失；体积与去重需要单独处理。
**收益**：原页零风险、字体可控（子集化+兜底链）、合并逻辑与排版逻辑解耦、天然支持双语对照。

### 4.5 待验证

- [ ] `FPDF_NewXObjectFromPage` 是否允许 `dest_doc == src_doc`（同文档自引用打底）
- [ ] XObject 打底后，原页的 OCG/透明度/软掩码是否完整呈现（渲染比对）
- [ ] `ImportNPagesToOne` 与手工 2-up（两页 XObject 并排）在体积与保真上的差异
- [ ] `EPDFLayer_SaveDelta` 的 delta 能否被主流阅读器接受（Chrome/Acrobat/pdftoppm）

## 五、给本项目的建议

1. **字体层直接用 fork 的扩展**：`EPDFFont_RegisterMemFont` → `EPDFFont_AddFallbackFont`（中英混排兜底）→ `EPDFDoc_SetFontEmbeddingPolicy(SUBSET)`；这比上游 `LoadCidType2Font` + 自备 CIDToGIDMap 省一半工作。
2. **排版层自研**（断行/缩放/碰撞/段落合并）。可 vendor harumi 的实现（MIT/Apache），它已覆盖 HarfBuzz 之外的八成场景（CJK 逐字断行 + shrink-to-fit + 碰撞）。
3. **保真要求高的文档走混合路线**：pdfium 负责读 + 版面，写回交给 lopdf/pdfcraft；`GenerateContent` 的算子丢失风险在含 OCG/Type3/复杂 shading 的文件上必须先测。
4. **优先级最高的可补能力**（若要做 fork 补丁）：OCG 写 API（有现成参考实现）、结构树写、op 级内容流编辑。

## 六、可执行的验证清单

- [ ] `EPDFFont_RegisterMemFont` 注册的字体，`SUBSET` 策略下是否真的子集化（存盘对比字体流长度）
- [ ] 对同一 PDF 跑「pdfium 重绘」vs「PyMuPDF 重绘」，用 pdftoppm 像素级对比，量化 `GenerateContent` 的保真损失
- [ ] 含 inline image / Type3 / OCG 的样本上验证 `GenerateContent` 后是否丢内容
- [ ] `FPDFText_SetPositions` + `FPDFFont_GetGlyphWidth` 自写一个断行器原型，与 harumi 断行结果比对
- [ ] `EPDFLayer_SaveDelta` 能否用于"原文为底 + 译文为 delta"的增量交付（体积/兼容性）
