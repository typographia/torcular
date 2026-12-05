# PDFium COS 级访问能力与 veraPDF 对比

> 分析 PDFium 公共 API 相对 veraPDF COS 访问的真实差距，修正之前的错误评估
> See also: [[odl-pdfium-migration]], [[verapdf-wcag-algorithms]]

## 一、之前的评估需要修正

之前的迁移文档将 **COS 级访问** 和 **原始操作符** 标记为 🔴 PDFium 弱。实际上 PDFium 提供了比预期更多的 API，很多之前认为缺失的能力已通过公共或 Experimental API 覆盖。

---

## 二、逐能力对比（修正后）

### 2.1 字体信息 — PDFium 覆盖度大幅超预期

| 能力 | veraPDF | PDFium API | 覆盖度 |
|------|---------|-----------|--------|
| 字体名 | COS 字典直取 | `FPDFFont_GetBaseFontName()` | ✅ |
| 字体族名 | COS 字典 | `FPDFFont_GetFamilyName()` | ✅ |
| 字体标志 | FontDescriptor Flags | `FPDFFont_GetFlags()` | ✅ |
| 字重 | FontDescriptor Weight | `FPDFFont_GetWeight()` | ✅ |
| 斜体角 | ItalicAngle | `FPDFFont_GetItalicAngle()` | ✅ |
| Ascent/Descent | FontBBox + Metrics | `FPDFFont_GetAscent/Descent()` | ✅ |
| 字形宽度 | widths[] 数组 | `FPDFFont_GetGlyphWidth()` | ✅ |
| 字形路径 | 字形轮廓 | `FPDFFont_GetGlyphPath()` | ✅ |
| 嵌入状态 | FontFile2/3 | `FPDFFont_GetIsEmbedded()` | ✅ |
| 原始字体数据 | FontFile stream | `FPDFFont_GetFontData()` | ✅ |
| 字号 | Tf 操作符参数 | `FPDFText_GetFontSize()` | ✅ |
| 字重(文本级) | 字典 | `FPDFText_GetFontWeight()` | ✅ Experimental |
| 填充色 | gs 操作符 | `FPDFText_GetFillColor()` | ✅ Experimental |
| 字体信息(文本级) | 字典 | `FPDFText_GetFontInfo()` | ✅ |

**结论**: veraPDF 通过 COS 字典获取的字体信息，PDFium **全部通过专用 API 提供**。无需 COS 访问。

### 2.2 字符级信息

| 能力 | veraPDF | PDFium API | 覆盖度 |
|------|---------|-----------|--------|
| Unicode | ToUnicode CMap | `FPDFText_GetUnicode()` | ✅ |
| 字符 bbox | TJ 操作符计算 | `FPDFText_GetCharBox()` | ✅ |
| 字符原点 | Tm 操作符 | `FPDFText_GetCharOrigin()` | ✅ |
| 字符矩阵 | Tm 操作符 | `FPDFText_GetMatrix()` | ✅ |
| 字符角度 | Tm 计算 | `FPDFText_GetCharAngle()` | ✅ |
| 字号 | Tf | `FPDFText_GetFontSize()` | ✅ |
| 生成的空格 | 检测 | `FPDFText_IsGenerated()` | ✅ |
| 连字符 | 检测 | `FPDFText_IsHyphen()` | ✅ |
| Unicode 映射错误 | ToUnicode 检测 | `FPDFText_HasUnicodeMapError()` | ✅ |
| 文本对象 | PDF 对象 | `FPDFText_GetTextObject()` | ✅ |

**结论**: 字符级数据完全覆盖。PDFium 已做了 TJ/Tj 操作符解析和 ToUnicode 映射。

### 2.3 页面对象

| 能力 | veraPDF | PDFium API | 覆盖度 |
|------|---------|-----------|--------|
| 对象类型 | 内容流解析 | `FPDFPageObj_GetType()` | ✅ |
| 对象边界 | bbox 计算 | `FPDFPageObj_GetBounds()` | ✅ |
| 旋转边界 | 矩阵变换 | `FPDFPageObj_GetRotatedBounds()` | ✅ |
| 变换矩阵 | cm 操作符 | `FPDFPageObj_GetMatrix()` | ✅ |
| 描边色 | CS/SC 操作符 | `FPDFPageObj_GetStrokeColor()` | ✅ |
| 填充色 | cs/sc 操作符 | `FPDFPageObj_GetFillColor()` | ✅ |
| 线宽 | w 操作符 | `FPDFPageObj_GetLineWidth()` | ✅ |
| 路径段数 | 内容流 | `FPDFPath_CountSegments()` | ✅ |
| 路径段类型 | m/l/c/v/y/h | `FPDFPath_GetPathSegment()` + `GetType()` | ✅ |
| 路径段坐标 | 操作符参数 | `FPDFPathSegment_GetPoint()` | ✅ |
| 图像数据 | DCTDecode/Flate | `FPDFImageObj_GetBitmap()` | ✅ |
| 图像元数据 | XObject 字典 | `FPDFImageObj_GetImageMetadata()` | ✅ |
| 裁剪路径 | W/W* 操作符 | `FPDFPageObj_GetClipPath()` | ✅ Experimental |
| 标记内容 ID | BDC/EMC | `FPDFPageObj_GetMarkedContentID()` | ✅ |

**结论**: 页面对象（文本/路径/图像）的所有几何和样式属性均已覆盖。

### 2.4 结构树

| 能力 | veraPDF SA 层 | PDFium API | 覆盖度 |
|------|-------------|-----------|--------|
| 结构树 | SA 节点遍历 | `FPDF_StructTree_GetForPage()` | ✅ |
| 元素类型 | SA 类型 | `FPDF_StructElement_GetType()` | ✅ |
| Alt text | Alt 属性 | `FPDF_StructElement_GetAltText()` | ✅ |
| Actual text | ActualText | `FPDF_StructElement_GetActualText()` | ✅ |
| 元素 ID | ID 属性 | `FPDF_StructElement_GetID()` | ✅ |
| 语言 | Lang 属性 | `FPDF_StructElement_GetLang()` | ✅ |
| 自定义属性 | A 属性字典 | `FPDF_StructElement_GetStringAttribute()` | ✅ |
| MCID 关联 | MCID 编号 | `FPDF_StructElement_GetMarkedContentID()` | ✅ |
| 子元素 | SA 子节点 | `FPDF_StructElement_CountChildren()` | ✅ |

**结论**: Tagged PDF 能力完全覆盖。

---

## 三、真正的差距

### 3.1 COS 对象图遍历 — 🔴 不可用

| veraPDF 能力 | PDFium | 影响 |
|-------------|--------|------|
| 遍历任意 COS 字典键值对 | ❌ | 无法读取自定义/私有 PDF 条目 |
| 访问 PDF 内部结构 (xref, trailer) | ❌ | PDF 验证/修复不可用 |
| 修改 PDF 内部结构 | `fpdf_edit.h` 部分支持 | 高级编辑受限 |

**对版面分析的影响**: 🟢 **无影响** — 版面分析不需要遍历任意 COS 字典

### 3.2 原始内容流操作符 — 🟡 已通过高层 API 覆盖

| veraPDF | PDFium 替代 | 状态 |
|---------|------------|------|
| 解析 Tj/TJ → 字符+位置 | `FPDFText_GetUnicode/GetCharBox` | ✅ 已覆盖 |
| 解析 Tf → 字体+字号 | `FPDFText_GetFontSize/GetFontInfo` | ✅ 已覆盖 |
| 解析 m/l/c → 路径 | `FPDFPath_*` 系列 | ✅ 已覆盖 |
| 解析 q/Q/gs → 图形状态 | `FPDFPageObj_GetStrokeColor/GetFillColor` | ⚠️ 部分覆盖 |
| 解析 w → 线宽 | `FPDFPageObj_GetLineWidth` | ✅ 已覆盖 |
| 解析 cm → 变换矩阵 | `FPDFPageObj_GetMatrix` | ✅ 已覆盖 |
| 解析 Do → XObject 引用 | `FPDFPageObj_*` + 类型检测 | ⚠️ 间接 |
| 解析 re → 矩形路径 | `FPDFPath_*` 区分 | ✅ 已覆盖 |

**关键认知**: PDFium **已经解析了**所有内容流操作符，并通过结构化 API 暴露结果。不需要自己解析 Tj/TJ/re/m/l。

### 3.3 真正缺失的 API — 少数

| 缺失能力 | 影响 | 严重度 |
|----------|------|--------|
| 图形状态栈 (q/Q 追踪) | 无法追踪嵌套 save/restore | 🟡 中 — 影响复杂图形 |
| 字符间距 (Tc) | PDFium 合并到最终位置 | 🟢 低 — CharBox 已含间距 |
| 词间距 (Tw) | 同上 | 🟢 低 |
| 文字渲染模式 (Tr) | 填充/描边/不可见 | 🟡 中 — `FPDFTextObj_GetTextRenderMode` 已提供 |
| XObject Form 内部资源 | Form 内部结构不可访问 | 🟡 中 |

---

## 四、修正后的风险矩阵

| 项目 | 旧评估 | 修正评估 | 原因 |
|------|--------|---------|------|
| COS 级访问 | 🔴 PDFium 弱 | 🟢 **无需** | 版面分析不需要遍历任意 COS 字典 |
| 原始操作符 | 🔴 PDFium 弱 | 🟢 **已覆盖** | PDFium 已解析所有操作符并通过 API 暴露 |
| 字体信息 | 🟡 中 | 🟢 **完全覆盖** | FPDFFont_* 系列 API 非常完整 |
| 字符级数据 | ✅ 对等 | ✅ **确认对等** | FPDFText_* 完全覆盖 |
| 图形状态栈 | — | 🟡 **轻微缺失** | q/Q 追踪不可用，但有替代方案 |

---

## 五、对迁移文档的修正

`odl-pdfium-migration.md` 中的风险矩阵应修正：

1. **"COS 级访问缺失"**: 从 🔴 高风险 降为 🟢 无影响
2. **"原始操作符"**: 从 🔴 高风险 降为 🟢 已覆盖
3. **实体模型重建复杂度降低**: veraPDF 的 ChunkParser 大量工作是解析操作符，PDFium 已完成这些工作，字符→TextChunk 合并变得更简单
4. **P0 实体模型工作量**: 从 ~1600 行降至 ~1000 行

PDFium 的 API 设计理念是: **将原始操作符解析封装为结构化 API，用户不需要接触 COS 层**。这对版面分析场景是足够的。
