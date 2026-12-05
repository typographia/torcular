# veraPDF-parser 详解

> 纯 Java PDF 解析器 — 字节流到 COS 对象模型
> See also: [[verapdf-ecosystem]], [[verapdf-model]]

## 定位

veraPDF 生态的底层解析组件，负责将 PDF 文件解析为结构化对象模型。
**纯 Java 实现，零外部依赖。**

---

## 架构

### 包结构

| 包 | 职责 |
|----|------|
| `org.verapdf.parser` | 核心解析逻辑 (PDFParser, COSParser, BaseParser) |
| `org.verapdf.cos` | PDF 对象模型 (COSBase, COSDictionary, COSStream) |
| `org.verapdf.as` | 抽象语法层 (过滤器, I/O, 原子操作) |
| `org.verapdf.pd` | 高级文档抽象 (PDDocument, PDPage) |
| `org.verapdf.factory` | 对象工厂 |
| `org.verapdf.operator` | PDF 操作符和内容流处理 |

### 解析管线

```
文件/Stream 输入
  → PDFParser (入口)
  → Header 解析 (版本检测, 线性化检测)
  → XRef 表解析 (对象定位)
  → COSParser (原始字节 → COS 对象)
  → COSDocument (文档组织)
  → PDDocument (高级语义接口)
```

### 关键类

| 类 | 说明 |
|----|------|
| `PDFParser` | 主入口，接受文件路径或 InputStream |
| `COSParser` | COS 对象解析 |
| `BaseParser` / `SeekableBaseParser` | 底层 token 解析 |
| `COSDocument` | 文档级 COS 对象容器 |
| `COSBase` | 所有 PDF 对象的抽象基类 |
| `PDDocument` | 高级文档接口 |

---

## 解析能力

### 基础 PDF 对象

| 类型 | 说明 |
|------|------|
| Boolean, Integer, Real | 原子类型 |
| String, Name, Null | 标识与空值 |
| Array, Dictionary | 复合类型 |
| Stream | 流对象 |
| Indirect Reference | 间接引用 |

### 高级 PDF 特性

| 特性 | 说明 |
|------|------|
| 字体 | Type1, TrueType, OpenType, CFF, CID |
| 图片 | 多格式 + 过滤器 (JPEG, JPEG2000) |
| 注解 | 链接、控件、标记注解 |
| 表单 | AcroForm 字段、签名 |
| 色彩空间 | RGB, CMYK, ICC, DeviceN |
| 图案/渐变 | 平铺图案、梯度 |
| 函数 | Type 0-4 色彩变换函数 |
| 加密 | 标准安全处理器 (Rev 4-6) |
| 可选内容 | 图层与可见性控制 |
| 结构元素 | Tagged PDF 支持 |

### 内容流处理

- 100+ PDF 操作符完整支持
- 内联图片支持
- PostScript 子集解析
- 流过滤器: ASCIIHex, ASCII85, Flate, LZW, RunLength

---

## 解析方法

### COS 模型

- 每个 PDF 元素表示为 `COSBase` 子类
- 支持直接对象和间接引用
- 维护对象身份和关系追踪

### 输入方式

| 方式 | 类 | 适用场景 |
|------|-----|---------|
| 可随机访问 | SeekableBaseParser | 本地文件 |
| 流式 | BaseParser | HTTP、管道输入 |

### 关键特性

| 特性 | 说明 |
|------|------|
| 线性 PDF | 优化的线性化文档处理 |
| 增量更新 | 处理追加的修订版本 |
| XRef 处理 | 传统 XRef 表 + XRef 流 |
| 对象流 | 对象压缩支持 |
| 加密 | 解析时即时解密 |
| 惰性解析 | 按需解析，不一次加载 |
| 对象缓存 | 已解析对象内存缓存 |

---

## API 示例

```java
// 从文件解析
PDFParser parser = new PDFParser("document.pdf");
COSDocument doc = parser.getDocument();

// 高级接口
PDDocument pdDoc = new PDDocument("document.pdf");
PDCatalog catalog = pdDoc.getCatalog();
PDPage page = pdDoc.getPage(0);
```

---

## 性能特点

| 特点 | 说明 |
|------|------|
| 内存效率 | 流式处理，支持数百 MB PDF |
| 缓冲 I/O | 可配置缓冲区大小 |
| 惰性解析 | 按需解析对象，不预加载全部 |
| 跨平台 | 纯 Java，无 native 依赖 |
| 过滤器链 | 高效流解压缩 (支持嵌套) |

---

## 与其他组件的关系

```
veraPDF-parser  ──实现──▶  veraPDF-model 接口
       │
       │ 提供 COS/PD 对象
       ▼
veraPDF-library  ──消费──▶  模型对象执行验证
```

- parser 产出的对象实现 model 定义的接口
- library 基于这些接口执行验证规则
