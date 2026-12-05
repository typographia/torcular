# 版面分析测试数据集与评估方法

> ODL 的测试方式 + 公开版面分析数据集 + 评估指标
> See also: [[odl-overview]], [[verapdf-wcag-algorithms]], [[kreuzberg-overview]]

## 一、ODL 的测试方法

### 1.1 测试文件结构

```
opendataloader-pdf/
├── java/.../src/test/java/           # JUnit 单元测试
│   ├── processors/
│   │   ├── TableBorderProcessorTest.java
│   │   ├── ListProcessorTest.java
│   │   ├── HeadingProcessorTest.java
│   │   └── ParagraphProcessorTest.java
│   └── hybrid/
│       ├── TriageProcessorTest.java
│       └── TriageProcessorIntegrationTest.java
├── python/opendataloader-pdf/tests/  # pytest 测试
├── node/opendataloader-pdf/test/     # Node.js 测试
├── samples/pdf/                      # 测试 PDF 样本 (15 个)
└── samples/json/                     # 期望输出 (JSON 格式)
```

### 1.2 测试数据

| 类别 | 文件 | 大小 | 说明 |
|------|------|------|------|
| 简单文档 | `lorem.pdf` | 11KB | 单页纯文本 |
| 学术论文 | `1901.03003.pdf` | 1.5MB | 研究论文 |
| 中文扫描 | `chinese_scan.pdf` | 240KB | 扫描文档 |
| 财务文档 | `issue-336-conto-*.pdf` | 57KB | 发票/财务 |
| PDFUA 套件 | 11 个文件 | ~10MB | 杂志/发票/摘要/演示/扫描/宣传册/书籍章节 |
| 特殊字体 | `cid-font-no-tounicode.pdf` | 809KB | CID Font 测试 |

**总计**: ~15-20 MB 测试数据

### 1.3 测试方法

#### 单元测试：合成数据

```java
// 创建模拟对象，而非使用真实 PDF
TextChunk chunk1 = new TextChunk("Title", 100, 100, 200, 110);
chunk1.setFontSize(16);
chunk1.setFontWeight(700);

List<TextChunk> chunks = Arrays.asList(chunk1, chunk2, ...);
HeadingProcessor processor = new HeadingProcessor();
List<HeadingNode> headings = processor.processHeadings(chunks);

// 断言
assertEquals(1, headings.size());
assertEquals("Title", headings.get(0).getText());
```

**特点**:
- 不依赖真实 PDF
- 快速、可控
- 测试边界条件

#### 集成测试：真实 PDF

```java
// 使用真实 PDF 文件
File pdfFile = new File("samples/pdf/lorem.pdf");
Document doc = processor.process(pdfFile);

// 与期望 JSON 对比
File expectedJson = new File("samples/json/lorem.json");
assertEquals(readJson(expectedJson), doc.toJson());
```

#### 性能基准测试

**脚本**: `scripts/bench.sh`

**指标**:
- NID (阅读顺序准确率)
- TEDS (表格结构)
- MHS (标题结构)
- Table Detection F1
- Speed (处理速度)

**回归检测**: 自动检查性能退化

---

## 二、公开版面分析数据集

### 2.1 主流数据集对比

⚠️ **重要发现**: **所有主流公开版面分析数据集均为图像格式,不适合PDF底层解析评估**。

| 数据集 | 规模 | 类别数 | 格式 | 适用场景 | PDF API 测试 |
|--------|------|--------|------|---------|-------------|
| **DocLayNet** | 80,863 页 | 11 | PNG (1025×1025) + PDF (extra) | 视觉模型训练 | 🟡 部分 (需下载 extra files) |
| **PubLayNet** | 358,348 页 | 5 | 渲染图像 | OCR/VLM 模型 | ❌ 无 PDF 源文件 |
| **DocBank** | 500,000 页 | 复杂 | 渲染图像 | Token 级视觉分析 | ❌ 无 PDF 源文件 |
| **IIIT-AR-13K** | 13,000 页 | 5 | 图像 | 图形检测 | ❌ 无 PDF 源文件 |
| **TableBank** | 417K 表格 | - | 图像 (Word/LaTeX 渲染) | 表格检测 | ❌ 无 PDF 源文件 |
| **FUNSD** | 199 页 | 4 | 扫描图像 | OCR 后处理 | ❌ 扫描件 |

#### 格式详情

**DocLayNet** (唯一提供 PDF 源文件):
- Core dataset: PNG 图像 + COCO 标注 (28 GB)
- **Extra files**: 单页 PDF + JSON 文本细胞坐标 (7.5 GB) ✅ **可用于 PDF API 测试**
- 来源: 6 类文档 (财务报告/科学论文/法律/招标/手册/专利)

**PubLayNet**:
- 数据来源: PubMed Central 1,162,856 篇科学文章
- **格式**: 仅渲染后的图像 (无 PDF 源文件)
- 获取: PMC FTP 批量下载 XML/PDF 受版权限制

**TableBank**:
- 来源: Word (.docx) 和 LaTeX (.tex) 文档
- **格式**: 渲染后的图像 (利用 Word/LaTeX 标记自动标注)
- 417K 表格标注

**结论**: 除 DocLayNet extra files 外,所有数据集均为**视觉格式**,无法测试 PDFium API 的文本提取/字体分析/路径访问能力。

### 2.2 数据集详情

#### DocLayNet (推荐首选)

**特点**:
- 80,863 页人工标注，质量最高
- 11 类细粒度分类
- 多样化文档类型
- COCO 格式标注

**类别**:
1. Caption (图表标题)
2. Footnote (脚注)
3. Formula (公式)
4. List-item (列表项)
5. Page-footer (页脚)
6. Page-header (页眉)
7. Picture (图片)
8. Section-header (章节标题)
9. Table (表格)
10. Text (正文)
11. Title (标题)

**获取**:
- 论文: https://arxiv.org/abs/2206.01062
- 数据: 通过社区数据许可协议获取

#### PubLayNet

**特点**:
- 358,348 页 (最大规模)
- 5 类基础分类
- 源自 PubMed Central (1,162,856 篇科学文章)
- 高质量标注

**类别**:
1. Text
2. Title
3. List
4. Table
5. Figure

**获取**:
- GitHub: https://github.com/ibm-aur-nlp/PubLayNet
- OpenDataLab: https://opendatalab.com/OpenDataLab/PubLayNet

#### DocBank

**特点**:
- 500,000 页
- Token 级别精细标注
- 弱监督方法
- 整合文本和布局信息

**适用场景**:
- 需要精细 token 级别分析
- 数学公式检测

#### TableBank

**特点**:
- 专注表格检测
- 从 Word/LaTeX 文档构建
- 图像格式

**适用场景**:
- 表格检测算法测试
- 表格结构识别

#### FUNSD

**特点**:
- 199 页噪声扫描文档
- 表单理解
- 真实世界质量

**适用场景**:
- OCR 后处理
- 噪声文档测试

---

## 三、评估指标

### 3.1 标准指标

#### 空间重叠指标

| 指标 | 公式 | 说明 |
|------|------|------|
| **IoU** | $A \cap B / A \cup B$ | 预测框与真实框重叠度 |
| **IoU@0.5** | IoU ≥ 0.5 为正确 | 宽松标准 |
| **IoU@0.75** | IoU ≥ 0.75 为正确 | 严格标准 |

#### 分类性能指标

| 指标 | 公式 | 用途 |
|------|------|------|
| **Precision** | TP / (TP + FP) | 预测为正的样本中，真正为正的比例 |
| **Recall** | TP / (TP + FN) | 真正为正的样本中，被预测为正的比例 |
| **F1 Score** | 2 × (Precision × Recall) / (Precision + Recall) | Precision 和 Recall 的调和平均 |
| **mAP** | 所有类别的 AP 平均 | 整体性能 |

#### Kreuzberg 专用指标

| 指标 | 全称 | 说明 |
|------|------|------|
| **TF1** | Text F1 | Token 级别词袋 F1 分数 |
| **SF1** | Structural F1 | 块级结构 F1 分数 |
| **Weighted F1** | - | 文本和数字 token 的加权 F1 |

### 3.2 高级指标

#### 阅读顺序评估

**NID (Normalized Information Distance)**:
- 衡量预测阅读顺序与真实顺序的差异
- 归一化信息距离
- 值越小越好

#### 表格结构评估

**TEDS (Table Structure Detection Score)**:
- 表格结构检测准确率
- 考虑行、列、合并单元格
- 综合评估表格理解能力

#### 标题结构评估

**MHS (Multi-level Heading Structure)**:
- 多级标题结构评估
- 考虑层级关系
- 标题树结构准确性

---

## 四、基准测试与排行榜

### 4.1 活跃排行榜

| 名称 | URL | 说明 |
|------|-----|------|
| **Nanonets IDP** | https://benchmarking.nanonets.com/ | 智能文档处理排行榜 |
| **OmniDocBench** | https://github.com/opendatalab/OmniDocBench | 多语言文档理解基准 |
| **RoDLA** | CVPR 2024 | 首个版面分析鲁棒性基准 |
| **DUE Benchmark** | - | 端到端文档理解基准 |

### 4.2 模型性能参考

#### DocLayNet mAP (来自论文)

| 模型 | mAP | 说明 |
|------|-----|------|
| **DocLayout-YOLO** | 79.7 | YOLO-v10 + G2L_CRM |
| **Faster R-CNN** | ~70 | 基线模型 |
| **LayoutLMv3** | ~75 | Transformer 模型 |

#### Kreuzberg 支持的模型

| 模型 | 类别数 | 数据集 | 用途 |
|------|--------|--------|------|
| **YOLO** | 11 | DocLayNet | 快速模式 |
| **RT-DETR** | 17 | Docling | 准确模式 |

---

## 五、测试建议

### 5.1 数据集选择策略

#### 初步验证

推荐顺序:
1. **PubLayNet** - 大规模、文档齐全
2. **DocLayNet** - 多样化类型、高质量
3. **FUNSD** - 真实噪声文档

#### 专项测试

| 目标 | 数据集 |
|------|--------|
| 表格检测 | TableBank + DocLayNet (Table 类) |
| 列表检测 | DocLayNet (List-item 类) |
| 标题检测 | DocLayNet (Section-header, Title 类) |
| 数学公式 | DocBank (Formula 类) |
| 扫描文档 | FUNSD |
| 阅读顺序 | DocLayNet (带顺序标注) |

### 5.2 评估流程

```
1. 数据准备
   ├─ 下载公开数据集 (PubLayNet/DocLayNet)
   ├─ 转换为测试格式 (PDF + 标注)
   └─ 划分训练/验证/测试集

2. 基线测试
   ├─ 运行版面分析算法
   ├─ 生成预测结果
   └─ 计算基础指标 (Precision/Recall/F1)

3. 深度评估
   ├─ mAP@0.5 / mAP@0.75
   ├─ 各类别分别评估
   ├─ 阅读顺序评估 (NID)
   ├─ 表格结构评估 (TEDS)
   └─ 标题结构评估 (MHS)

4. 对比分析
   ├─ 与公开基线对比
   ├─ 错误分析
   └─ 性能优化
```

### 5.3 ODL 的局限性

| 问题 | 说明 | 建议 |
|------|------|------|
| **测试数据少** | 仅 15 个 PDF (~20MB) | 引入公开数据集 |
| **无公开基准** | 未使用 DocLayNet/PubLayNet | 建立标准化评估 |
| **指标不透明** | 基准代码未公开 | 开源 benchmark 工具 |
| **合成数据为主** | 单元测试用模拟对象 | 增加真实 PDF 集成测试 |

---

## 六、实用资源

### 6.1 数据集获取

```bash
# PubLayNet
git clone https://github.com/ibm-aur-nlp/PubLayNet

# DocLayNet
# 通过论文申请: https://arxiv.org/abs/2206.01062

# FUNSD
wget https://guillaumejaume.github.io/FUNSD/dataset.zip

# DocBank
git clone https://github.com/doc-analysis/DocBank
```

### 6.2 评估工具

```bash
# Kreuzberg benchmark (参考实现)
cd kreuzberg
cargo test --bench layout_analysis

# 自定义评估脚本
python evaluate.py --pred results.json --gt groundtruth.json --metrics iou,f1,map
```

### 6.3 标注格式示例 (COCO)

```json
{
  "images": [{"id": 1, "width": 850, "height": 1100, "file_name": "doc1.pdf"}],
  "annotations": [{
    "id": 1,
    "image_id": 1,
    "category_id": 3,  # List-item
    "bbox": [100, 200, 300, 250],
    "area": 12500
  }],
  "categories": [
    {"id": 1, "name": "Text"},
    {"id": 2, "name": "Title"},
    {"id": 3, "name": "List-item"},
    {"id": 4, "name": "Table"},
    {"id": 5, "name": "Figure"}
  ]
}
```

---

## 七、OmniDocBench: CVPR 2025 最新基准

### 7.1 数据集概况

**OmniDocBench** 是 CVPR 2025 接收的文档解析基准，提供业界最全面的评估体系。

⚠️ **重要说明**: OmniDocBench 虽然名为 "PDF 文档解析基准"，但**实际是基于渲染图像的 OCR/VLM 测试集**。数据集包含 PDF 原文件，但评估流程全部基于渲染后的图像，**不测试 PDF 底层解析能力**。

| 维度 | 数据 |
|------|------|
| **总页面数** | 1,355 PDF 页面 |
| **文档类型** | 9 种 (学术论文/研究报告/教科书/考试试卷/杂志/报纸/笔记/PPT2PDF/彩色教材) |
| **版面类型** | 4 种 (单栏/双栏/三栏/混合栏) |
| **语言类型** | 3 种 (英文/简体中文/中英混合) |
| **块级标注** | 15 类 (20k+ 实例) |
| **Span 级标注** | 4 类 (80k+ 实例) |
| **属性标签** | 14 种 (5 页面级 + 3 文本级 + 6 表格级) |

### 7.2 标注类别

#### 块级类别 (15 类)

```
# 主要内容
'title'              # 标题
'text_block'         # 段落
'equation_isolated'  # 显示公式
'table'              # 表格
'figure'             # 图片
'code_txt'           # 代码块
'reference'          # 参考文献

# 标注/脚注
'figure_caption'     # 图标题
'figure_footnote'    # 图脚注
'table_caption'      # 表格标题
'table_footnote'     # 表格脚注
'equation_caption'   # 公式编号
'page_footnote'      # 页脚注

# 页面元素
'header'             # 页眉
'footer'             # 页脚
'page_number'        # 页码
'abandon'            # 废弃内容
```

#### Span 级别类别 (4 类)

```
'text_span'          # 文本 span
'equation_inline'    # 内联公式
'equation_ignore'    # 忽略的公式
'footnote_mark'      # 上标/下标
```

### 7.3 属性标签体系

#### 页面级属性 (5 类)

| 属性 | 值 | 说明 |
|------|-----|------|
| `data_source` | academic_literature, PPT2PDF, book, colorful_textbook, exam_paper, note, magazine, research_report, newspaper | 文档来源 |
| `language` | en, simplified_chinese, en_ch_mixed | 语言类型 |
| `layout` | single_column, double_column, three_column, 1andmore_column, other_layout | 版面结构 |
| `watermark` | true/false | 水印检测 |
| `fuzzy_scan` | true/false | 模糊扫描 |
| `colorful_background` | true/false | 彩色背景 |

#### 文本级属性 (3 类)

| 属性 | 值 |
|------|-----|
| `text_language` | text_en, text_simplified_chinese, text_en_ch_mixed |
| `text_background` | white, single_colored, multi_colored |
| `text_rotate` | normal, rotate90, rotate180, rotate270, horizontal |

#### 表格级属性 (6 类)

| 属性 | 值 |
|------|-----|
| `table_layout` | vertical, horizontal |
| `with_span` | True/False (合并单元格) |
| `line` | full_line, less_line, fewer_line, wireless_line |
| `language` | table_en, table_simplified_chinese, table_en_ch_mixed |
| `include_equation` | True/False |
| `include_background` | True/False |
| `table_vertical` | True/False (旋转 90/270 度) |

### 7.4 评估指标体系

#### 端到端评估 (4 维度)

**Overall 综合指标**:
```
Overall = ((1 - Text Edit Distance) × 100 + Table TEDS + Formula CDM) / 3
```

**分项指标**:

| 任务 | 指标 | 说明 |
|------|------|------|
| **文本** | Norm Edit Distance | 归一化编辑距离 |
| | BLEU | n-gram 匹配 |
| | METEOR | 同义词匹配 |
| **公式** | CDM (Compositional Diversification Metric) | 公式结构化匹配 |
| | Edit Distance | LaTeX 字符串编辑距离 |
| **表格** | TEDS (Tree Edit Distance Similarity) | HTML 结构树编辑距离 |
| | Edit Distance | 归一化编辑距离 |
| **阅读顺序** | Edit Distance | 顺序编辑距离 |

#### 组件检测评估

| 任务 | 指标 |
|------|------|
| **Layout Detection** | COCODet (mAP, mAR) |
| **Formula Detection** | COCODet |

### 7.5 排行榜 (v1.5 最新)

#### 端到端综合性能

| 模型类型 | 模型 | Overall | TextEdit | FormulaCDM | TableTEDS |
|---------|------|---------|----------|------------|-----------|
| **Specialized VLMs** | PaddleOCR-VL | **92.86** | **0.035** | 91.22 | 90.89 |
| | MinerU2.5 | 90.67 | 0.047 | 88.46 | 88.22 |
| | MonkeyOCR-pro-3B | 88.85 | 0.075 | 87.25 | 86.78 |
| **General VLMs** | Qwen3-VL-235B | 89.15 | 0.069 | 88.14 | 86.21 |
| | Gemini-2.5 Pro | 88.03 | 0.075 | 85.82 | 85.71 |
| | GPT-4o | 75.02 | 0.217 | 79.70 | 67.07 |
| **Pipeline Tools** | PP-StructureV3 | 86.73 | 0.073 | 85.79 | 81.68 |
| | MinerU2-pipeline | 75.51 | 0.209 | 76.55 | 70.90 |
| | Marker-1.8.2 | 71.30 | 0.206 | 76.66 | 57.88 |

#### 版面检测 mAP (按文档类型)

| 模型 | Academic | Magazine | Newspaper | Notes | Average |
|------|----------|----------|-----------|-------|---------|
| DocLayout-YOLO | 64.64 | 51.44 | **57.54** | 9.54 | **47.38** |
| DiT-L | **66.13** | 29.23 | 23.65 | 0.21 | 26.90 |
| LayoutLMv3 | 64.66 | 31.81 | 30.84 | 0.80 | 28.84 |

#### 表格识别 TEDS (按表格类型)

| 模型 | Full Line | Merge Cell | With Formula | Overall |
|------|-----------|------------|--------------|---------|
| RapidTable | 83.0 | **85.4** | 83.9 | **82.5** |
| PaddleOCR | 67.9 | 75.2 | 74.1 | 73.6 |
| StructEqTable | 72.9 | 81.0 | 76.6 | 75.8 |

### 7.6 与其他基准对比

| 基准 | 规模 | 类别数 | 特色 |
|------|------|--------|------|
| **OmniDocBench** | 1,355 页 | 15 块级 + 4 span | 最全面：阅读顺序 + 属性标签 |
| **DocLayNet** | 80,863 页 | 11 类 | 最大规模人工标注 |
| **PubLayNet** | 358,348 页 | 5 类 | 最大规模 |
| **PubTabNet** | - | - | 专注表格 |

### 7.7 数据集获取

```bash
# Hugging Face
https://huggingface.co/datasets/opendatalab/OmniDocBench

# OpenDataLab
https://opendatalab.com/OpenDataLab/OmniDocBench

# GitHub (评估代码)
git clone https://github.com/opendatalab/OmniDocBench
```

### 7.8 评估代码使用

```bash
# 环境配置
conda create -n omnidocbench python=3.10
conda activate omnidocbench
pip install -r requirements.txt

# 端到端评估
python pdf_validation.py --config configs/end2end.yaml

# 组件级评估 (Layout / Formula / Table / OCR)
python pdf_validation.py --config configs/layout_detection.yaml
python pdf_validation.py --config configs/formula_recognition.yaml
python pdf_validation.py --config configs/table_recognition.yaml
python pdf_validation.py --config configs/ocr.yaml
```

---

## 八、总结
