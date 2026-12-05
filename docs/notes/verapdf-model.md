# veraPDF-model 详解

> PDF 对象模型的 DSL 规范 — XText 生成接口契约
> See also: [[verapdf-ecosystem]], [[verapdf-parser]]

## 定位

veraPDF-model 是 **纯规范层**，用 XText DSL 定义 PDF 对象模型。
**不包含实现代码** — 通过代码生成产出 Java 接口，供 parser 实现和 library 消费。

---

## 分层架构

model 定义了从底层到高层的 **6 个抽象层**:

```
┌─────────────────────────────────┐
│  SELayer   结构元素 (Tagged PDF) │  ← 无障碍标记
├─────────────────────────────────┤
│  SALayer   语义分析层            │  ← 标题/段落/表格/列表
├─────────────────────────────────┤
│  PDLayer   文档结构层            │  ← 页面/字体/注解
├─────────────────────────────────┤
│  CosLayer  底层 PDF 对象         │  ← 字典/数组/流
├─────────────────────────────────┤
│  OperatorLayer 内容流操作符      │  ← PDF 绘图指令
├─────────────────────────────────┤
│  ExternalLayer 外部嵌入对象      │  ← 字体文件/ICC Profile
├─────────────────────────────────┤
│  XMPLayer  XMP 元数据           │  ← Adobe XMP Schema
└─────────────────────────────────┘
```

---

## 各层详解

### CosLayer — 底层 PDF 对象

| 对象 | 说明 | 关键属性 |
|------|------|----------|
| CosDocument | PDF 文档根 | headerVersion, isLinearized, nrIndirects |
| CosDict | 字典 | 键值对 |
| CosStream | 流 | filters, Length |
| CosArray | 数组 | 元素列表 |
| CosString | 字符串 | 含十六进制字符串 |
| CosName | 名称 | 含 Unicode 名称 |
| CosNumber | 数字基类 | Integer / Real |

CosDocument 特有链接: xref, trailer, indirectObjects, EmbeddedFiles

### PDLayer — 文档结构

| 对象 | 说明 | 关键属性 |
|------|------|----------|
| PDDocument | 高级文档 | pages, metadata, AcroForm, Outlines, StructTreeRoot |
| PDPage | 页面 | contentStream, annotations, MediaBox/CropBox/TrimBox/ArtBox |
| PDContentStream | 内容流 | operators, resources |
| PDSemanticContentStream | 语义内容流 | 带语义标记 |

### SALayer — 语义分析

| 对象 | 说明 |
|------|------|
| SAPDFDocument | 文档级语义结构 |
| SAStructElem | 结构元素 (Document, Part, Div, H, P, L...) |
| SAChunk | 内容块 (文本/图片/线条) |
| SATableBorder | 表格结构检测 |
| SAList | 列表结构检测 |

> **SA 层是 veraPDF 的核心差异化** — 在原始 PDF 结构之上叠加语义理解，使 PDF/A 验证能检查文档的逻辑结构。

### SELayer — 结构元素 (Tagged PDF)

标准结构类型:
- Document, Part, Div — 文档分区
- H1-H6 — 标题层级
- P — 段落
- L, LI, LBody — 列表
- Table, TR, TH, TD — 表格
- Figure, Caption — 图片与标题
- Link, Quote, Note — 其他语义元素

### OperatorLayer — 内容流操作符

完整 PDF 操作符集: w, q, Q, m, l, c, v, y, h, re, S, f, B, Tj, TJ 等 100+ 操作符。

### ExternalLayer — 外部对象

- 外部字体程序 (TrueType, CFF)
- ICC Profile
- 嵌入文件

### XMPLayer — XMP 元数据

- XMP Package (主 Schema + 扩展 Schema)
- PDF/A 标识属性
- 文档信息字典 (Author, Title, Creator 等)

---

## 对象模型设计原则

### 1. 三级抽象

| 层级 | 抽象程度 | 用途 |
|------|----------|------|
| Cos | 原始字节/流 | 底层解析 |
| PD | 结构化组件 | 文档导航 |
| SA | 语义理解 | 合规验证 |

### 2. 链接机制

每个对象通过 `entries` 链接到子对象:
```
CosDocument.entries → [xref, trailer, indirectObjects...]
PDDocument.entries → [pages, metadata, AcroForm...]
PDPage.entries → [contentStream, annotations, resources...]
```

### 3. 属性与验证

对象的属性直接为 PDF/A 验证设计:
- `CosDocument.Marked` — 检查是否为 Tagged PDF
- `PDDocument.containsStructTreeRoot` — 结构树存在性
- `SAStructElem.type` — 语义元素类型

---

## 依赖

| 依赖 | 用途 |
|------|------|
| XText 2.26.0 | DSL 代码生成框架 |
| veraPDF-model-syntax | XText 语法定义 |
| JAXB | XML 绑定 |
| Jackson | JSON 处理 |
| Saxon-HE | XSLT 处理 |
| Rhino | JavaScript 规则引擎 |

---

## 在生态系统中的角色

```
XText DSL (.mdl 文件)
  → 代码生成 Java 接口
  → veraPDF-parser 实现 CosObject 接口
  → veraPDF-library 基于接口执行验证

接口即契约:
  model 说"应该有什么"
  parser 说"我解析出这些"
  library 说"我验证这些是否合规"
```

### 对 OpenDataLoader PDF 的意义

ODL 的以下能力直接依赖 model 的 SA/SE 层:
- Tagged PDF 结构提取 → SELayer
- 文档语义理解 → SALayer
- WCAG 算法 → SALayer + SELayer
- PDF/UA 合规 → 全层协作
