# QPDF vs PDFium：版面分析适用性对比

> 基于 docling-parse (C++/QPDF) 和 kreuzberg-pdfium-render (Rust/PDFium) 的实际代码分析
> See also: [[docling-overview]], [[kreuzberg-overview]], [[odl-pdfium-cos-analysis]]

## 基本信息

| 维度 | QPDF | PDFium |
|------|------|--------|
| 维护方 | QPDF Project (开源) | Google (Chromium) |
| 语言 | C++ | C/C++ |
| 许可证 | Apache 2.0 | BSD |
| 定位 | PDF 读写/转换库 | PDF 渲染引擎 |
| 使用方 | docling-parse, Apache PDFBox | Chromium, kreuzberg, pypdfium2 |

---

## 文本提取对比

### QPDF (docling-parse 实现)

| 能力 | API/方式 | 粒度 |
|------|---------|------|
| 文本内容 | 内容流操作符解析 | char/word/line 三级 |
| 坐标 | `PAGE_CELL` 的 x0,y0,x1,y1 + 旋转坐标 | 字符级 |
| 字体 | `page_font`: font_name, font_size, font_key, font_enc | 单元级 |
| 字重/斜体 | italic/bold 标志 | 单元级 |
| 渲染模式 | rendering_mode | 单元级 |

**特点**: 需要自行解析 TJ/Tj/Tf 等操作符，构建文本状态机。

### PDFium (kreuzberg 实现)

| 能力 | API | 粒度 |
|------|-----|------|
| 文本内容 | `FPDFText_GetUnicode()` | 字符级 |
| 坐标 | `FPDFText_GetCharBox()` | 字符级 |
| 字体名 | `FPDFText_GetFontInfo()` | 字符级 |
| 字号 | `FPDFText_GetFontSize()` | 字符级 |
| 字重 | `FPDFText_GetFontWeight()` (Experimental) | 字符级 |
| 填充色 | `FPDFText_GetFillColor()` (Experimental) | 字符级 |
| 角度 | `FPDFText_GetCharAngle()` | 字符级 |
| 矩阵 | `FPDFText_GetMatrix()` | 字符级 |

**特点**: PDFium 已解析所有操作符，直接提供结构化结果。无需手动解析内容流。

**结论**: PDFium 在文本提取上更直接 — 30+ FPDFText_* 函数覆盖字符级全维度数据。

---

## 路径/矢量图形对比

| 能力 | QPDF | PDFium |
|------|------|--------|
| 路径段类型 | 内容流解析 m/l/c/v/y/h | `FPDFPath_GetPathSegment()` + `GetType()` |
| 路径坐标 | 手动解析操作符参数 | `FPDFPathSegment_GetPoint()` |
| 描边色 | 手动追踪 CS/SC | `FPDFPageObj_GetStrokeColor()` |
| 填充色 | 手动追踪 cs/sc | `FPDFPageObj_GetFillColor()` |
| 线宽 | 手动解析 w 操作符 | `FPDFPageObj_GetLineWidth()` |
| 变换矩阵 | 手动追踪 cm 操作符 | `FPDFPageObj_GetMatrix()` |
| 裁剪路径 | 手动追踪 W/W* | `FPDFPageObj_GetClipPath()` |

**结论**: PDFium 提供结构化 API，QPDF 需手动解析内容流操作符。版面分析场景 PDFium 胜出。

---

## 图片提取对比

| 能力 | QPDF | PDFium |
|------|------|--------|
| 图像数据 | `decode_xobjects()` → 流解码 | `FPDFImageObj_GetBitmap()` |
| 图像元数据 | 基本属性 (w/h/ext) | `FPDFImageObj_GetImageMetadata()` |
| 图像变换 | 需自行处理矩阵 | `FPDFPageObj_GetMatrix()` |
| 渲染集成 | 无 | 内置渲染引擎 |

**结论**: PDFium 的图像处理更完整，且与渲染管线集成。

---

## 字体信息对比

| 能力 | QPDF | PDFium |
|------|------|--------|
| 字体名 | `font_name` | `FPDFFont_GetBaseFontName()` |
| 字体族 | `font_enc` | `FPDFFont_GetFamilyName()` |
| 字重 | bold 标志 (粗略) | `FPDFFont_GetWeight()` (精确数值) |
| 斜体角 | italic 标志 | `FPDFFont_GetItalicAngle()` |
| Ascent/Descent | 需手动计算 | `FPDFFont_GetAscent/Descent()` |
| 字形宽度 | widths[] 数组 | `FPDFFont_GetGlyphWidth()` |
| 字形路径 | 需解析轮廓 | `FPDFFont_GetGlyphPath()` |
| 嵌入状态 | 检查 FontFile | `FPDFFont_GetIsEmbedded()` |
| 原始字体数据 | 流访问 | `FPDFFont_GetFontData()` |

**结论**: PDFium 的 FPDFFont_* 14 个 API 远超 QPDF 的粗粒度标志。字重精确数值对标题检测至关重要。

---

## 结构树 (Tagged PDF) 对比

| 能力 | QPDF | PDFium |
|------|------|--------|
| 结构树访问 | ❌ 无内置支持 | `FPDF_StructTree_GetForPage()` |
| 元素类型 | — | `FPDF_StructElement_GetType()` |
| Alt text | — | `FPDF_StructElement_GetAltText()` |
| Actual text | — | `FPDF_StructElement_GetActualText()` |
| MCID 关联 | — | `FPDF_StructElement_GetMarkedContentID()` |
| 子元素遍历 | — | `FPDF_StructElement_CountChildren()` |

**结论**: PDFium 完全胜出。Tagged PDF 可直接跳过全部启发式算法。

---

## 性能对比

| 维度 | QPDF | PDFium |
|------|------|--------|
| 解析方式 | 流式解析，顺序处理 | 索引式随机访问 |
| 文本提取 | 需自建状态机 | 内置文本页 (TextPage) |
| 多线程 | 文档级锁 | 页级并行 |
| 渲染 | ❌ 无 | ✅ 内置 |
| 缓存 | 无 | TextPage 缓存 |

**docling-parse 性能**: ~0.05 秒/页 (5-10x 快于 V1)
**kreuzberg 性能**: FFI 直接调用 C，无额外序列化开销

---

## 语言绑定

| 语言 | QPDF | PDFium |
|------|------|--------|
| C++ | ✅ 原生 | ✅ 原生 |
| Python | pybind11 (docling-parse) | pypdfium2 |
| Rust | ❌ | ✅ kreuzberg-pdfium-render |
| JavaScript/WASM | ❌ | ✅ PDFium WASM |
| Java | ❌ (PDFBox 独立) | ✅ JNA |

**结论**: PDFium 生态远比 QPDF 广泛。

---

## 版面分析场景总结

### PDFium 的优势

1. **结构化 API**: 不需要手动解析内容流操作符
2. **字符级精度**: 30+ FPDFText_* 函数直接提供 bbox/font/color
3. **Tagged PDF**: fpdf_structtree.h 可零成本获取语义结构
4. **字体精度**: 精确字重数值 (vs QPDF 的粗粒度 bold 标志)
5. **路径 API**: 结构化路径段访问 (vs QPDF 的原始操作符)
6. **语言生态**: Rust/Python/JS/Java 多语言绑定

### QPDF 的优势

1. **PDF 修改/生成**: 写入能力远超 PDFium
2. **合规性验证**: 可遍历任意 COS 字典
3. **PDF 修复**: 处理损坏的 PDF 结构
4. **内容流原始访问**: 可获取未解析的操作符序列

### 结论

**对于版面分析，PDFium 明显更适合**:
- 版面分析需要的是字符/路径/图像的结构化数据，PDFium 直接提供
- QPDF 的强项在 PDF 读写和合规性，不是版面数据提取
- Tagged PDF 支持使 PDFium 可跳过启发式算法，QPDF 无此能力
- kreuzberg-pdfium-render 已提供高质量 Rust 绑定，降低集成成本
