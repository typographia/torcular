# Kreuzberg 数据解析功能全景

> See also: [[kreuzberg-overview]], [[kreuzberg-pdf-capabilities]]

## 解析能力总览

Kreuzberg 支持 **91+ 文件格式** 的内容提取，覆盖 10 大类别。

---

## 1. Office 文档

### 文字处理

| 格式 | 提取内容 |
|------|----------|
| `.docx .docm .dotx .dotm` | 全文本、表格、列表、图片、元数据、样式、修订 |
| `.dot` | 旧版 Word 格式支持 |
| `.odt` | OpenDocument 文本 |
| `.pages` | Apple Pages |

### 电子表格

| 格式 | 提取内容 |
|------|----------|
| `.xlsx .xlsm .xlsb .xls` | 工作表数据、公式、单元格元数据、图表、命名区域 |
| `.xla .xlam .xltm .xltx .xlt` | Excel 模板和加载项 |
| `.ods` | OpenDocument 电子表格 |
| `.numbers` | Apple Numbers |

### 演示文稿

| 格式 | 提取内容 |
|------|----------|
| `.pptx .pptm .ppsx .potx .potm` | 幻灯片、演讲备注、图片、元数据、版式 |
| `.key` | Apple Keynote |

---

## 2. PDF 文档

> 详见 [[kreuzberg-pdf-capabilities]]

- 原生文本 + OCR 回退
- 表格重建（TATR 算法）
- 图片/注解/书签提取
- 加密 PDF 支持（RC4/AES）
- 嵌入文件提取

---

## 3. 图片（OCR 启用）

### 光栅图片

| 格式 | 特性 |
|------|------|
| `.png .jpg .jpeg .gif .webp .bmp` | OCR、表格检测、EXIF 元数据、尺寸、色彩空间 |
| `.tiff .tif` | OCR、多页 TIFF 支持 |

### 高级格式

| 格式 | 特性 |
|------|------|
| `.jp2 .jpx .jpm .mj2` | JPEG 2000（纯 Rust 解码器）|
| `.jbig2 .jb2` | JBIG2（纯 Rust 解码器）|
| `.pnm .pbm .pgm .ppm` | Netpbm 系列 |

### 矢量

- `.svg` — DOM 解析、嵌入文本、图形元数据

---

## 4. Web 与数据格式

### 标记语言

| 格式 | 提取内容 |
|------|----------|
| `.html .htm .xhtml` | DOM 解析、Open Graph / Twitter Card 元数据、链接 |
| `.xml` | 结构化解析 |
| `.svg` | 矢量图形内容 |

### 结构化数据

| 格式 | 特性 |
|------|------|
| `.json` | Schema 检测、嵌套结构 |
| `.yaml .yml` | YAML 解析 |
| `.toml` | TOML 解析 |
| `.csv .tsv` | 表格数据、验证 |

### 文本与 Markdown

| 格式 | 解析器 |
|------|--------|
| `.md .markdown` | CommonMark + GFM |
| `.djot` | Djot 格式 |
| `.mdx` | MDX (JSX + Markdown) |
| `.rst` | reStructuredText |
| `.org` | Org Mode |
| `.rtf` | Rich Text Format |
| `.txt` | 纯文本 |

---

## 5. 邮件与归档

| 格式 | 提取内容 |
|------|----------|
| `.eml` | 邮件头、HTML/纯文本正文、附件、UTF-16 |
| `.msg` | Outlook MSG 格式 |
| `.zip .tar .tgz .gz .7z` | 递归提取、嵌套归档、元数据 |

---

## 6. 学术与科学

### 引文格式

| 格式 | 说明 |
|------|------|
| `.bib` | BibTeX / BibLaTeX |
| `.ris` | RIS 格式 |
| `.nbib` | PubMed / MEDLINE |
| `.enw` | EndNote XML |
| `.csl` | CSL JSON |

### 科学排版

| 格式 | 说明 |
|------|------|
| `.tex .latex` | LaTeX 源码 |
| `.typ .typst` | Typst 排版系统 |
| `.jats` | JATS 期刊文章 XML |
| `.ipynb` | Jupyter Notebook |

### 出版与文档

| 格式 | 说明 |
|------|------|
| `.fb2` | FictionBook 电子书 |
| `.docbook .dbk` | DocBook XML |
| `.opml` | OPML 大纲 |
| `.pod` | Perl POD 文档 |
| `.mdoc .troff` | Unix man 页面 |

---

## 7. 代码智能（248 种语言）

- **结构提取**: 函数、类、方法、结构体、接口、枚举
- **导入分析**: 模块依赖、re-export、通配符导入
- **符号提取**: 变量、常量、类型别名、属性
- **文档注释**: Google, NumPy, Sphinx, JSDoc, RustDoc 等 10+ 格式
- **语法感知分块**: 基于语法树的智能文本分块

---

## 8. 特殊格式

| 格式 | 说明 |
|------|------|
| `.dbf` | dBASE 数据库表、字段类型支持 |
| `.hwp .hwpx` | 韩文 Hangul 文档格式 |
| `.pages .numbers .key` | Apple iWork 套件 |

---

## 输出格式

提取结果可输出为：
- Plain Text（纯文本）
- Markdown
- Djot
- HTML

## 配置化能力

所有提取行为均可通过 `ExtractionConfig` 配置：
- OCR 开关与后端选择
- 表格检测开关
- 图片提取开关
- 缓存策略
- 分块策略（固定/语义/Token）
- 质量后处理流水线
