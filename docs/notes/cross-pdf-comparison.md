# Kreuzberg vs OpenDataLoader PDF 能力对比

> See also: [[kreuzberg-pdf-capabilities]], [[odl-pdf-capabilities]]

## 定位差异

| 维度 | Kreuzberg | OpenDataLoader PDF |
|------|-----------|-------------------|
| 核心语言 | Rust | Java |
| PDF 引擎 | PDFium | veraPDF |
| 核心定位 | 通用文档提取 (91+ 格式) | PDF 专用 AI 就绪提取 |
| 无障碍 | 不涉及 | PDF/UA 合规、Tagged PDF |
| 范围 | 全格式 | 仅 PDF |

---

## PDF 文本提取

| 特性 | Kreuzberg | ODL |
|------|-----------|-----|
| 原生文本 | PDFium 直接提取 | veraPDF 提取 |
| 阅读顺序 | 依赖版面分析 | XY-Cut++ 专用算法 |
| 多栏处理 | RT-DETR 版面检测 | XY-Cut++ 自适应切分 |
| 加密 PDF | RC4/AES 支持 | 有限 |
| 字体编码 | 自动修复 | CID + ToUnicode 映射 |
| 确定性 | - | 保证多次运行一致 |

**评估**: ODL 的 XY-Cut++ 在阅读顺序上更成熟；Kreuzberg 在加密 PDF 上更强。

---

## OCR 能力

| 特性 | Kreuzberg | ODL |
|------|-----------|-----|
| 引擎 | Tesseract / PaddleOCR / EasyOCR | EasyOCR (via Docling) |
| 推理框架 | ONNX Runtime (PaddleOCR) | FastAPI 服务 |
| 语言数 | 全 Tesseract 语言 | 80+ |
| 表格 OCR | TATR 算法 | cluster 方法 |
| 预处理 | 二值化/纠偏/降噪/对比度 | 基础 |
| 置信度 | 支持 | - |
| hOCR 输出 | 支持 | - |
| 批量处理 | Lazy loading 批量推理 | 按页并行 |
| 配置灵活度 | 高 (3 后端 + PSM + DPI + ...) | 中 (语言 + force-ocr) |

**评估**: Kreuzberg OCR 能力明显更强 — 多后端选择、更细粒度配置、PaddleOCR 表格检测。

---

## 版面分析

| 特性 | Kreuzberg | ODL |
|------|-----------|-----|
| 模型 | RT-DETR (ONNX) | Java 启发式 + AI 混合 |
| 检测元素 | 标题/代码/公式/表格/图片 | 标题/列表/表格/段落 |
| 表格算法 | TATR (注意力机制) | 边框检测 + 聚类 |
| 公式识别 | 支持 | LaTeX 公式 |
| 文档层级 | 支持 | 支持 |
| 智能路由 | 无 | TriageProcessor 复杂度判断 |
| AI 增强 | 无 | Hybrid 模式 AI 描述 |

**评估**:
- Kreuzberg 用深度学习模型（RT-DETR）做版面检测，技术上更先进
- ODL 的混合模式（启发式 + AI）在成本和速度上可能更灵活
- ODL 独有 AI 图表描述、公式语义对象

---

## 无障碍与合规

| 特性 | Kreuzberg | ODL |
|------|-----------|-----|
| PDF/UA | 无 | 计划 Q2 2026 |
| Tagged PDF | 无 | 提取 + 生成 (Q2 2026) |
| WCAG | 无 | 内建算法 |
| Well-Tagged PDF | 无 | 规范合规 |
| 内容安全 | 无 | 隐藏文本/页外内容过滤 |

**评估**: 无障碍是 ODL 的独有优势，Kreuzberg 完全不涉及。

---

## 架构与性能

| 特性 | Kreuzberg | ODL |
|------|-----------|-----|
| 运行方式 | 单进程库 | 独立 Java 进程 + 可选 AI 服务 |
| 绑定语言 | 10+ | Python / Node / Java |
| 部署复杂度 | 低 (单二进制) | 中 (Java + 可选 FastAPI) |
| 并行 | Rust 原生并行 | ForkJoinPool 按页并行 |
| 插件系统 | 有 | 无 |
| MCP 集成 | 无 | 有 (opendataloader-pdf-mcp) |

**评估**: Kreuzberg 部署更简单、绑定更多；ODL 有 MCP 服务器支持 LLM 工具调用。

---

## 总结建议

| 场景 | 推荐 |
|------|------|
| 高性能批量 PDF 提取 | Kreuzberg (Rust + PDFium) |
| 精确阅读顺序 | ODL (XY-Cut++) |
| 强 OCR 需求 | Kreuzberg (多后端 + PaddleOCR) |
| PDF 无障碍合规 | ODL (PDF/UA + Tagged PDF) |
| 多格式处理 | Kreuzberg (91+ 格式) |
| LLM/AI 集成 | ODL (MCP + Hybrid AI) |
| 公式/科学论文 | 两者均可 (各有优势) |
