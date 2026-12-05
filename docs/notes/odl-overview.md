# OpenDataLoader PDF 项目总览

> 开源 PDF 解析器 — 面向 AI 就绪数据提取与 PDF 无障碍自动化
> See also: [[odl-pdf-capabilities]], [[cross-pdf-comparison]]

## 基本信息

| 属性 | 值 |
|------|-----|
| 语言 | Java 11+ (核心), Python/Node.js (绑定) |
| 许可证 | Apache 2.0 |
| 核心 PDF 库 | veraPDF (非 pdfium) |
| 定位 | AI 就绪的 PDF 数据提取 + 无障碍合规 |

## 解决什么问题

1. **阅读顺序丢失** — 传统解析器破坏 PDF 阅读顺序
2. **复杂版面** — 多栏、表格、混合布局难以正确解析
3. **无障碍合规** — EAA/ADA/Section 508 自动化合规

## 核心差异化

> **首个开源端到端 Tagged PDF 生成工具**

## 架构

```
opendataloader-pdf/
├── java/
│   ├── opendataloader-pdf-core/    # 核心 Java 库 (veraPDF)
│   └── opendataloader-pdf-cli/     # CLI 工具
├── python/
│   ├── opendataloader-pdf/         # Python 封装
│   └── opendataloader-pdf-mcp/     # MCP 服务器
├── node/
│   └── opendataloader-pdf/         # Node.js 封装
└── samples/                        # 示例 PDF
```

### 核心组件

| 组件 | 职责 |
|------|------|
| veraPDF Core | PDF 解析与验证引擎 |
| TriageProcessor | 复杂页面路由到 AI 后端 |
| XY-Cut++ | 阅读顺序算法 |
| DocumentProcessor | 主编排器 |
| Hybrid Mode | Java 启发式 + AI 后端混合 |

## 关键依赖

| 依赖 | 用途 |
|------|------|
| veraPDF | PDF 验证与解析 (PDF Association 开发) |
| Docling | AI 后端 (OCR + 智能提取) |
| EasyOCR | 80+ 语言 OCR |
| OkHttp | HTTP 客户端 |
| Jackson | JSON 处理 |

### 未来后端

- Hancom Document AI
- Azure Document Intelligence
- Google Document Intelligence

## API 概览

### Python

```python
import opendataloader_pdf

opendataloader_pdf.convert(
    input_path=["file.pdf", "folder/"],
    output_dir="output/",
    format="json,markdown",
    reading_order="xycut",
    hybrid="docling-fast",
)
```

### Node.js

```typescript
import { convert } from '@opendataloader/pdf';
await convert(['file.pdf'], { outputDir: 'output/' });
```

### Java

```java
Config config = new Config();
config.setGenerateJSON(true);
OpenDataLoaderPDF.processFile("input.pdf", config);
```

### CLI

```bash
opendataloader-pdf file1.pdf file2.pdf folder/
opendataloader-pdf --hybrid docling-fast file.pdf
```

## 设计特点

1. **veraPDF 基础** — PDF 协会开发的行业标准验证库
2. **XY-Cut++ 算法** — 先进阅读顺序重排
3. **混合模式** — Java 启发式 + AI 后端协作
4. **多语言 API** — Python / Node.js / Java
5. **无障碍导向** — PDF/UA 合规、Tagged PDF 生成
6. **并行处理** — `ForkJoinPool` 按页并行

## 与 veraPDF 的关系

veraPDF 是 PDF Association 和 Dual Lab 联合开发的行业参考 PDF 验证库。
OpenDataLoader 在其之上构建了：

- WCAG 算法集成
- PDF/A 和 PDF/UA 验证
- Well-Tagged PDF 规范支持
- 结构树 (Structure Tree) 提取

**注意：本项目不使用 pdfium。**
