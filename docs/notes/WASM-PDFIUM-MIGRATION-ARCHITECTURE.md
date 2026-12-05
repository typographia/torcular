# WASM PDFium 版面分析与 Doclet 提取架构设计

> 将现有PDF处理算法（ODL/Kreuzberg/Docling）迁移到WASM PDFium的完整方案
> 
> 审视对象: [[odl-pdfium-migration]], [[odl-java-pipeline]], [[cross-layout-algorithms]], [[kreuzberg-overview]]

---

## I. 现状评估与决策

### 1. 知识库资源盘点

#### 已有的算法模块
| 模块 | 来源 | 语言 | 核心特性 | 
|------|------|------|--------|
| **XY-Cut++** | ODL | Java | 递归投影分割、阅读顺序保障、多栏自适应 |
| **veraPDF WCAG** | veraPDF | Java | 表格边框检测、标题/列表/段落识别、嵌套表格支持 |
| **RT-DETR v2** | Kreuzberg | ML (ONNX) | 一阶段目标检测、元素分类、快速推理 |
| **TATR + SLANeXT** | Kreuzberg | ML (ONNX) | 表格结构识别、HTML生成 |
| **PaddleOCR** | Kreuzberg | ML (ONNX) | 80+ 语言OCR、表格识别 |
| **Docling** | Docling | Python/ONNX | 混合方法、多格式支持 |

#### 参考项目架构
| 项目 | 技术栈 | 可借鉴点 |
|------|--------|---------|
| **embed-pdf-viewer** | WASM PDFium + TypeScript + Turbo Monorepo | WASM 构建流程、API 设计、包管理 |
| **Kreuzberg** | Rust + ONNX Runtime + FFI | 模块化架构、多语言绑定、插件系统 |
| **ODL** | Java + veraPDF + stream pipeline | 流水线设计、长阶段处理、跨页状态管理 |

---

## II. 架构分层设计

### 整体架构

```
┌─────────────────────────────────────────────────────────────────┐
│              应用层 (Application Layer)                           │
│  ┌──────────────────┐ ┌──────────────────┐ ┌──────────────────┐ │
│  │  Web UI / CLI    │ │  AI Integration  │ │  Export Module   │ │
│  │  (TypeScript)    │ │  (Optional)      │ │  (JSON/MD/HTML)  │ │
│  └──────────────────┘ └──────────────────┘ └──────────────────┘ │
├─────────────────────────────────────────────────────────────────┤
│      版面分析编排层 (Layout Analysis Orchestration)               │
│  ┌──────────────────────────────────────────────────────────┐  │
│  │  DocumentProcessor (状态机)                              │  │
│  │  Phase 0 → A → B → C → D → E                           │  │
│  │  (content filter → cluster table → page proc → semantic │  │
│  │   → cross-page → output)                                │  │
│  └──────────────────────────────────────────────────────────┘  │
├─────────────────────────────────────────────────────────────────┤
│        核心算法模块层 (Algorithm Layer)                           │
│  ┌────────────────┐ ┌────────────────┐ ┌────────────────┐      │
│  │ Layout Detect  │ │ Table Recognize│ │ Semantic Parse │      │
│  │ (几何算法)      │ │ (ML + 规则)    │ │ (状态机)       │      │
│  │ • XY-Cut++     │ │ • Border Det.  │ │ • Heading      │      │
│  │ • Projection   │ │ • Cluster      │ │ • Paragraph    │      │
│  │ • Char Cluster │ │ • Structure    │ │ • List         │      │
│  └────────────────┘ └────────────────┘ └────────────────┘      │
├─────────────────────────────────────────────────────────────────┤
│        PDF操作库 (PDF Abstraction Layer)                         │
│  ┌────────────────────────────────────────────────────────┐    │
│  │  PDFium WASM Binding (WebAssembly / Native)            │    │
│  │  • Text extraction    • Page rendering                 │    │
│  │  • Object enumeration • Bbox calculation               │    │
│  │  • Image extraction   • Font properties                │    │
│  └────────────────────────────────────────────────────────┘    │
├─────────────────────────────────────────────────────────────────┤
│              PDFium (C/C++ Core / WASM)                         │
│  • libpdf.so / pdfium.wasm                                     │
└─────────────────────────────────────────────────────────────────┘
```

### 关键分层说明

**应用层 (Application)**
- 用户入口、配置管理、结果消费
- 支持多后端输出（JSON/Markdown/HTML/Tagged PDF）

**编排层 (Orchestration)**
- `DocumentProcessor`: 是状态机，管理多阶段处理流程
- 维护全局/线程本地的容器集合 (StaticLayoutContainers)
- 关键转折点：`isTriage()` 决定是否调用AI后端

**算法层 (Algorithm)**
- 三大类模块：版面检测、表格识别、语义分析
- 每个模块内聚，支持独立替换/升级
- 提供纯Java/Rust/WASM多种实现选择

**PDF操作层 (PDF Abstraction)**
- 对PDFium的统一包装，隐藏WASM/Native差异
- 批量操作优化（字符、对象、图像）

---

## III. 核心模块设计

### 3.1 版面检测模块 (Layout Detection)

**目标**: 将页面PDF对象流映射为有序的逻辑块。

#### 阶段一：原始对象提取
```
PDF Page Objects
  ↓
[Text Objects] [Path Objects] [Image Objects] [XObject References]
  ↓
TextChunk{pos, bbox, font, color}
LineChunk{start, end, width}
ImageChunk{bbox, scale}
Vector<Rect>
```

**实现**:
- 通过PDFium API遍历页面对象流
- 按Z-order维护绘制顺序（用于删除线检测）
- 缓存字体信息、颜色值、基线坐标

**工作量**: ~400行 (C++)/~600行Rust绑定

---

#### 阶段二：阅读顺序排序 (Reading Order)

**选择方案**: **推荐 XY-Cut++** (比RT-DETR+启发式更成熟)

```
理论: 递归二分投影
  1. 选择主轴(行/列)基于Y/X分布密度
  2. 寻找投影间隙，分割页面
  3. 跨布局元素检测与特殊处理
  4. 递归直到单元区域

输入: Vector<TextChunk+ImageChunk>
输出: ReadingOrder { Vector<ZoneElement> }
```

**子模块**:
1. **ProjectionAnalyzer** (~200行)
   - 计算Y/X投影直方图
   - 多峰检测（间隙识别）
   - 轴选择启发式
   
2. **MultiColumnHandler** (~150行)
   - 列数推理（基于X坐标分布）
   - 列边界精准化
   - 跨栏元素检测（宽度 > 列宽×0.8）
   
3. **RecursiveSplitter** (~200行)
   - 递归分割流程
   - 终止条件（区域过小/元素过少）
   - 嵌套L/T形处理

**工作量**: ~550行 (核心逻辑)

---

#### 阶段三：多文本行打包 (Line Grouping)

**目标**: 将相邻TextChunk打包成TextLine。

```
输入: Vector<TextChunk> (已按阅读顺序)
算法:
  1. Pass 1: 基线聚类
     - 同一行判断: |baseline_diff| < fontSize × 0.2
     - baseline = bbox.bottom + descent
     
  2. Pass 2: 空白插入
     - 检测行内X间隙 > avgCharWidth × 0.5
     - 插入 " " TextChunk
     
  3. Pass 3: 线艺链接
     - LineChunk y ∈ TextChunk.yRange? 
     - strikethrough/underline标记

输出: Vector<TextLine> { Vector<TextChunk> }
```

**工作量**: ~200行

---

### 3.2 表格识别模块 (Table Recognition)

**两条并行路线**（可配置选择）:

#### 路线 A: 边框检测 (Border-based)
**来源**: veraPDF WCAG TableBorder算法
**难度**: 🔴 中等（需完全重写，~2500行Java→C++)

```
步骤:
  1. 水平/竖直线检测 (LineChunk过滤)
  2. 交点聚类→单元格网格推理
  3. 文本-单元格映射 (bbox交集)
  4. 跨行跨列合并→SpanningCell识别
  5. 结构规范化 (TableStructureNormalizer)
  
阈值:
  - 行高差: 1.0点
  - 列宽差: 2.0点
  - 覆盖率: 60%

支持:
  ✓ 有线表格 / 无线表格
  ✓ 嵌套表格 (最深10层)
  ✓ 跨页表格
  ✗ 复杂图形内嵌表格
```

**推荐实现**: 
- Rust版本，接收`Vec<LineChunk>` + `Vec<TextChunk>`
- 输出 `TableStructure { rows, cols, cells }`
- 逻辑复杂但可测试性强

---

#### 路线 B: 聚类检测 (Cluster-based) ⭐ 推荐快速原型
**来源**: veraPDF WCAG ClusterTableConsumer
**难度**: 🟡 低-中（~800行）

```
步骤:
  1. 文本块空间聚类 (K-means或DBSCAN)
    - 距离度量: max(xgap, ygap)
    
  2. 聚类后处理
    - 每聚类按阅读顺序排序
    - 行/列自动对齐

  3. 结构构造
    - 行数 = unique Y ranges
    - 列数 = unique X ranges
    - 格式化为表格
    
特点:
  ✓ 快速（O(n log n)）
  ✓ 无线表格友好
  ✓ 字体大小异构容错
  ✗ 复杂有线表格可能误判
```

**建议**: 
- 快速原型用**聚类方案** (800行可实现)
- 后续升级到**边框方案** (需2500行投入)

**工作量**: 800行 (聚类) / 2500行 (边框)

---

### 3.3 语义分析模块 (Semantic Analysis)

**目标**: 将TextLine/Table升级为Heading/Paragraph/List等语义概念。

#### 3.3.1 标题检测 (Heading Detection)

```
方法: 概率评分模型 (from veraPDF HeadingProcessor)

输入: TextLine + 字体信息
特征:
  • Font Size (相对页面平均)
  • Font Weight (Bold/Heavy)
  • Position (页面顶部偏好)
  • Rarity Score (该字号在文档中出现次数倒数)

概率公式:
  P(Heading) = base_score 
             × (1 + fontSizeRarity × w1)  
             × (1 + fontWeightRarity × w2)
             × positionBonus(y)
             
阈值: P >= 0.75?

层级划分:
  H1: P 最高的字号组
  H2: P 次高的字号组
  ...
  
跨页处理:
  - 同字号连续段落→升级为H特殊处理
  - 层级回溯修正（局部最小值为段落）
```

**工作量**: ~400行 (完整) / ~200行 (简化版)

---

#### 3.3.2 段落检测 (Paragraph Detection)

```
输入: Vector<TextLine>

Pass 1: 对齐检测
  - 左对齐: |x_diff| < avgCharWidth × 0.5?
  - 首行缩进: first_x - other_x > avgCharWidth × 0.3?
  - 右对齐: |x_diff| < page_width - x?
  
Pass 2: 段落合并 (9轮)
  1. 垂直距离合并 (dy < lineHeight × 0.5)
  2. 首行缩进合并
  3. 对齐度得分
  4. 字号变化检测
  5. 列表前缀排除
  6. 行长度连贯性
  7. 语言模型打分 (可选)
  8. 断句标点检测
  9. 特殊结构规范化

关键阈值:
  - verticalMergeDist = lineHeight × 0.5
  - indentThreshold = avgCharWidth × 0.3
  - minLinePerParagraph = 1
  - leadingProbability = 0.5
```

**工作量**: 600行 (完整) / 300行 (简化版)

---

#### 3.3.3 列表检测 (List Detection)

```
输入: Vector<TextLine>

8个编号类型检测器:
  1. 阿拉伯数字 (1, 2, 3, ...)
     └─ 正则: ^(\d+)\.\s
  2. 大罗马 (I, II, III, ...)
     └─ 正则: ^([IVX]+)\.\s
  3. 小罗马 (i, ii, iii, ...)
     └─ 正则: ^([ivx]+)\)\s
  4. 大字母 (A, B, C, ...)
     └─ 正则: ^([A-Z])\.\s
  5. 小字母 (a, b, c, ...)
     └─ 正则: ^([a-z])\)\s
  6. 无序符号 (•, -, *)
     └─ 正则: ^(\s*[•\-*•∘◦])\s
  7. 韩文双重编号
     └─ veraPDF SpecialTableProcessor逻辑
  8. 其他自定义格式 (可扩展)

列表合并:
  - 相同编号类型的连续行
  - 缩进深度→嵌套层级
  - 间隙容限: 500行回溯

嵌套结构:
  List {
    items: [
      ListItem{ content, children: Option<List> }
    ]
  }
```

**工作量**: ~800行

---

#### 3.3.4 图表标题关联 (Caption Association)

```
输入: ImageChunk + 周围 TextLine + Table

算法:
  1. 遍历内容流 (阅读顺序)
  2. 遇图片/表格 → 创建 Figure 候选
  3. 前/后 K 行文本作标题候选
     K = ceil(pageHeight / avgLineHeight / 10)  (~5行)
  
  4. 评分函数:
     score = proximity_bias × semanticRelevance × styleBias
     
     proximity_bias = 1 / (1 + distance_ratio)
          distance_ratio = distance / pageHeight
          
     semanticRelevance:
       - "Fig", "Table", "Image", 数字等关键词
       - 逆序列表项
       
     styleBias:
       - 小字号 (-10%)
       - 居中 (+20%)
       - 斜体 (+10%)
  
  5. 最高分 > threshold(0.75)? → 关联

输出: Figure { 
  title: TextLine, 
  content: ImageChunk|Table,
  linkedId: String
}
```

**工作量**: ~250行

---

### 3.4 内容过滤模块 (Content Filter)

```
Phase 0 处理: 全文档清洗

8个过滤器 (ContentFilterProcessor):
  1. 隐藏文本检测
     - 文本颜色 == 背景色?
     - 对比度 < WCAG 1.2?
     └─ 方案: 使用 FPDFText_GetFillColor (Experimental)
               或 页面渲染提取颜色
               
  2. 页眉页脚前检测
     - 连续/交替页重复?
     - y in [0, pageHeight/6] ∪ [5×pageHeight/6, pageHeight]?
     
  3. 水印检测
     - 横向重复纹理?
     - 半透明 alpha?
     
  4. 背景图像排除
     - Z-order最先?
     - 覆盖率 > 80%?
     
  5. 字体编码修复
     - 替换未定义字符 (U+FFFD)
     - CID→Unicode映射补齐
     
  6. 表单字段排除 (可选)
  7. 注释排除 (可选)
  8. 删除线检测 (预处理)

状态: 全局 StaticLayoutContainers.replacementCharRatios
      跨页追踪隐藏文本比例
```

**工作量**: ~500行

---

## IV. 实现路线图 (5阶段)

### Phase 1: 底层绑定层 (2-3周)

**目标**: WASM PDFium抽象接口

**可交付**:
1. `PDFiumDocument` 类
   ```typescript
   class PDFiumDocument {
     constructor(wasmModule, pdfBuffer)
     getPageCount(): number
     getPage(pageIndex): PDFiumPage
     dispose()
   }
   ```

2. `PDFiumPage` 接口
   ```typescript
   interface PDFiumPage {
     getWidth/Height(): number
     getTextObjects(): TextObject[]  // 位置、字体、内容
     getPathObjects(): PathObject[]   // 线条、矩形
     getImageObjects(): ImageObject[] // 图像、缩放
     renderToCanvas(): ImageData
   }
   ```

3. **单元测试**: 
   - 文本提取准确性 (baseline PDF)
   - 对象坐标正确性
   - 性能基准 (1000页 PDF < 2秒)

**技术选择**:
- FFI绑定: `wasm-bindgen` (Rust) 或手写JS双向调用
- 可选: 使用 `embed-pdf-viewer` 现成的PDFium绑定

---

### Phase 2: 核心算法实现 (3-4周)

**阈段一: 版面检测** (1周)

1. **TextChunk抽象** 
   ```cpp
   struct TextChunk {
     string content;
     BoundingBox bbox;
     float baseline;
     FontStyle font;
     Color color;
     int zOrder;
   };
   ```

2. **XY-Cut++排序**
   - 实现 `ProjectionAnalyzer` 和 `MultiColumnHandler`
   - 测试集: 5 个复杂多栏PDF
   - 基准: XY-Cut++ Java版本逐行对比

3. **TextLine打包**
   - 基线聚类算法
   - 运行时: PageN字符数 > 100? 

**阶段二: 表格识别** (1周)

- **聚类路线先行** (~800行)
- 实现 `ClusterTableAnalyzer`
- 测试集: 10 个表格PDF (有线/无线)
- 可选特性: 与TATR模型集成 (后续)

**阶段三: 语义分析** (0.5-1周)

- 标题检测 (简化版)
- 段落打包 (简化版)
- 列表编号识别 (5 大类)

**单元测试**:
- 按模块的功能测试
- 性能基准 (单页 < 100ms)
- 边界情况处理

---

### Phase 3: 编排整合层 (1-2周)

**目标**: `DocumentProcessor` 状态机

```cpp
class DocumentProcessor {
public:
  void processDocument(PDFiumDocument& doc);
  
private:
  void phase0_filterContent();        // 全文档清洗
  void phaseA_clusterTables();        // 聚类表格 (可选)
  void phaseB_processPages();         // 页内处理
  void phaseC_semanticAnalysis();     // 语义分析
  void phaseD_crossPageProcessing();  // 跨页后处理
  void phaseE_generateOutput();       // 输出生成
  
  StaticLayoutContainers state;       // ThreadLocal
};
```

**可交付**:
1. 完整处理流程 (5个Phase)
2. 全局状态容器 (ThreadLocal兼容)
3. 集成测试 (10页混合PDF)

**关键设计**:
- Phase间通过 `BlockList<ContentNode>` 传递数据
- 每个处理器可启用/禁用 (via config)
- 进度回调 (Web UI用)

---

### Phase 4: 输出模块 (1周)

**目标**: 多格式导出

**支持格式**:
1. **JSON** (结构化)
   ```json
   {
     "pages": [
       {
         "elements": [
           {"type": "heading", "level": 1, "text": "..."},
           {"type": "paragraph", "text": "..."},
           {"type": "figure", "caption": "...", "imageId": "img_1"}
         ]
       }
     ],
     "images": [{"id": "img_1", "base64": "..."}]
   }
   ```

2. **Markdown** (可读)
   ```markdown
   # 标题
   
   段落文本...
   
   ![Figure 1](image.png)
   *Figure 1: 图表描述*
   
   | Col1 | Col2 |
   |------|------|
   | ...  | ...  |
   ```

3. **HTML** (富格式)
   - 样式保留 (字号、字重、颜色)
   - 交互式图表
   - 表格互动

4. **Tagged PDF** (无障碍)
   - 标签树重建
   - 语义标签应用
   - 阅读顺序编码

**工作量**: JSON ~300行，Markdown/HTML ~400行，Tagged PDF ~600行

---

### Phase 5: Web UI & API (1-2周)

**目标**: 可交互的Web界面

**功能**:
1. **上传区域** (拖拽或选择)
2. **处理进度** (Phase级别)
3. **结果预览** (多标签页)
   - 原始文本预览
   - 版面可视化 (bbox绘制)
   - 表表格展示
   - 阅读顺序序号
4. **导出选项** (JSON/Markdown/HTML/Tagged PDF)
5. **参数调整** (实时)
   - 表格检测: Border vs Cluster
   - 语义检测: On/Off
   - OCR后备: 启用/禁用

**API**:
```typescript
POST /api/process
  {
    file: File,
    options: {
      detectTables: "cluster" | "border",
      semanticAnalysis: boolean,
      outputFormat: "json" | "markdown" | "html"
    }
  }
→ { jobId, status, progress }

GET /api/result/{jobId}
→ { status, result, images[] }
```

**技术栈**:
- 前端: React + TypeScript (monorepo 复用embed-pdf-viewer框架)
- 后端: Node.js + Express 或 Rust + Actix
- 后台任务: Queue (Bull/RabbitMQ)

---

## V. 架构决策对比与选择

### 5.1 WASM vs Native选择

| 维度 | WASM | Native (Rust/C++) |
|------|------|------------------|
| 部署 | 浏览器直接 | 需服务器 |
| 开发周期 | 快 (Emscripten自动化) | 慢 (手动管理) |
| 性能 | 90-95% native | 100% baseline |
| 调试 | 困难 (DWARF/WASM symbols缺失) | 容易 |
| 库生态 | 有限 (wasm适配) | 完整 (Rust/C++) |
| 多线程 | 限制 (SharedArrayBuffer) | 完整支持 |
| 首包大小 | 10-50MB (PDFium) | 不适用 |

**推荐**: 
- **快速原型 (< 1个月)**: 全WASM
- **生产系统**: 混合 — WASM用于交互式预览，后端Node/Rust处理复杂文档

---

### 5.2 算法选择

| 决策点 | 选择 | 理由 |
|-------|------|------|
| 阅读顺序 | **XY-Cut++** | 更成熟、确定性强 (vs RT-DETR+启发式) |
| 表格检测 | **聚类** (Phase 2)→**边框** (Phase 3升级) | 快速迭代：聚类 800行快速可用，后续升级到边框 2500行 |
| ML模型 | **可选集成TATR** | 表格结构识别准确率+20%，但add 2-3周工作量 |
| 标题检测 | **概率模型** (vs K-means聚类) | 灵活性高、稀有度加成、列表转换支持 |
| 列表编号 | **8种正则** | 90%覆盖率，剩余10%交给用户定制 |

---

### 5.3 开发语言选择

| 层 | 语言 | 理由 |
|----|------|------|
| **绑定层** | TypeScript | WASM友好，embed-pdf-viewer框架复用 |
| **算法层** | Rust (可选：C++) | ONNX生态完整、性能优、可WASM编译 |
| **编排/输出** | TypeScript/Python | 易维护、快速迭代 |
| **Web UI** | React + TypeScript | 现代框架、类型安全 |

**多语言绑定** (后续):
- Python: PyO3 + Rust core
- Node.js: NAPI + Rust core
- 参考: Kreuzberg FFI模式

---

## VI. 详细工作分解 (WBS)

```
1. 底层PDFium绑定 (3周)
   1.1 WASM编译与集成 (1周)
       └─ embed-pdf-viewer参考
   1.2 PDFiumDocument/Page接口 (1周)
   1.3 单元测试套件 (1周)

2. 核心算法 (4周)
   2.1 版面检测 XY-Cut++ (1周)
   2.2 表格聚类识别 (1周)
   2.3 语义分析简化版 (1.5周)
       ├─ 标题 (400行)
       ├─ 段落 (300行)
       ├─ 列表 (400行)
       └─ 图表标题 (200行)
   2.4 集成测试 (0.5周)

3. 编排层 (2周)
   3.1 DocumentProcessor状态机 (1周)
   3.2 Phase流程编排 (1周)

4. 输出模块 (1周)
   4.1 JSON导出 (3天)
   4.2 Markdown/HTML (3天)
   4.3 Tagged PDF (可选，+1.5周)

5. Web UI + API (2周)
   5.1 React前端 (1周)
   5.2 Node/Rust后端 (1周)

6. 文档与优化 (1周)
   6.1 API文档
   6.2 性能基准测试
   6.3 边界情况修复

总计: ~13周 (快速路线) / ~18周 (完整含Tagged PDF)
```

---

## VII. 可选升级路线 (Phase 3+)

### 升级 1: 深度学习模型集成 (TATR)

**投入**: 1-2周
**收益**: +15% 表格识别准确率

```
实现:
  1. ONNX Runtime WASM绑定
  2. TATR 模型部署 (~120MB)
  3. 输入: 页面图像 + 表格检测结论
  4. 输出: 行列标签 (sequence tagging)
  5. 集成到 TableRecognizer.recognizeStructure()
     
条件检查:
  - 表格行列数 > 3×3?
  - 与启发式结果差异 > threshold?
  - 用户配置启用?
```

---

### 升级 2: 标签PDF无障碍输出 (Tagged PDF)

**投入**: 1.5-2周
**收益**: PDF/UA合规、屏幕阅读器支持

```
实现:
  1. 标签树重建 (StructElem)
     - Document → Pages → Sections → Headings/Paragraphs/Tables
     
  2. 语义标签分配
     - H1~H6 for headings
     - P for paragraphs
     - L/LI for lists
     - Table/THead/TBody/TR/TD for tables
     - Figure for images+captions
     
  3. 属性编码
     - ActualText for list markers
     - Alt text for images
     - ID/Parent引用完整性验证
     
  4. 阅读顺序编码 (/.Order数组)
     - 利用Phase E输出的顺序
```

---

### 升级 3: 跨格式转换 (ODT/DOCX/HTML导出)

**投入**: 1-2周

```
通过 LibreOffice UNO 或 Apache POI 绑定:
  1. 生成ODP (OpenDocument Presentation)
     - 保留分页、版面、样式
  2. 生成DOCX (Word)
     - 样式表、章节标记
  3. 完整HTML5 (含CSS)
     - 媒体查询响应式
     - Dark mode支持
```

---

### 升级 4: 混合AI模式 (Docling后端)

**投入**: 1周
**收益**: 复杂文档 +30% 准确率

```
实现:
  1. Docling API 集成 (可选)
     - 本地部署或远程服务
  2. Triage 路由
     - 页面复杂度评分
     - > threshold → 调用Docling
  3. 结果融合
     - 启发式结果 vs Docling结果
     - 置信度加权合并
```

---

## VIII. 技术风险与缓解

| 风险 | 影响 | 缓解方案 |
|------|------|---------|
| **WASM PDFium文本提取精度** | 高 | 对比官方PDFium Java绑定，需调整转义/编码处理 |
| **复杂多栏版面** | 中 | XY-Cut++已验证，但边界情况需补充处理 |
| **表格边框检测** | 中 | 先用聚类快速验证，后续升级 |
| **跨页状态管理** | 中 | ThreadLocal容器需适配WASM单线程环境 |
| **性能** (Docling百页文档) | 中 | Web Worker后台处理 + 进度条 |
| **隐藏文本检测** | 低 | FPDFText_GetFillColor不稳定，备选渲染提取 |

---

## IX. 代码组织建议

```
src.pdfium/
├── wasm/
│   ├── pdfium-rs/                # Rust bindings
│   │   ├── src/document.rs       # PDFiumDocument
│   │   ├── src/page.rs           # PDFiumPage
│   │   ├── src/lib.rs
│   │   └── Cargo.toml
│   └── pdfium.wasm               # compiled output
│
├── packages/
│   ├── pdf-layout/               # 核心算法 (可npm发布)
│   │   ├── src/
│   │   │   ├── layout-detection/
│   │   │   │   ├── xy-cut.ts
│   │   │   │   └── text-line.ts
│   │   │   ├── table-recognition/
│   │   │   │   ├── cluster.ts
│   │   │   │   └── border.ts
│   │   │   ├── semantic-analysis/
│   │   │   │   ├── heading.ts
│   │   │   │   ├── paragraph.ts
│   │   │   │   ├── list.ts
│   │   │   │   └── caption.ts
│   │   │   ├── content-filter.ts
│   │   │   ├── types.ts
│   │   │   └── index.ts
│   │   ├── tests/
│   │   └── package.json
│   │
│   ├── pdf-processor/            # 编排层
│   │   ├── src/
│   │   │   ├── document-processor.ts
│   │   │   ├── phase-*.ts
│   │   │   └── state.ts
│   │   └── package.json
│   │
│   ├── pdf-exporter/             # 输出模块
│   │   ├── src/
│   │   │   ├── json-exporter.ts
│   │   │   ├── markdown-exporter.ts
│   │   │   ├── html-exporter.ts
│   │   │   └── tagged-pdf-exporter.ts
│   │   └── package.json
│   │
│   └── pdf-web-ui/               # Web UI
│       ├── src/
│       ├── pages/
│       └── package.json
│
├── examples/                     # 示例与测试用例
│   ├── complex-layout.pdf
│   ├── tables.pdf
│   ├── titles-lists.pdf
│   └── test-expected-*.json
│
├── docs/
│   ├── ARCHITECTURE.md           # ← 本文档最终形态
│   ├── API.md
│   ├── ALGORITHM.md
│   └── DEPLOYMENT.md
│
├── pnpm-workspace.yaml
├── turbo.json
└── README.md
```

---

## X. 技术验证清单 (Verification)

在各Phase结束前，需完成:

### Phase 1 验证
- [ ] PDFium WASM编译成功 (文件大小 < 20MB)
- [ ] TextObject提取精度与官方PDF查看器对齐 > 95%
- [ ] 性能: 单页(500字符) < 50ms

### Phase 2 验证
- [ ] XY-Cut++ 排序与ODL Java版本一致 (10个测试PDF)
- [ ] 表格聚类准确率 > 80% (无线表格)
- [ ] 标题检测准确率 > 70% (vs手标数据)
- [ ] 列表编号识别 > 90%

### Phase 3 验证
- [ ] DocumentProcessor完整流程 (5个PDF无错误)
- [ ] 跨页表格延续识别正确
- [ ] 状态隔离测试 (并发处理不冲突)

### Phase 4 验证
- [ ] 导出JSON与原始提取对象一致
- [ ] Markdown可视化正确 (GitLab/GitHub展示无语法错)
- [ ] HTML样式保留 > 90%

### Phase 5 验证
- [ ] Web UI上传+处理+下载完整流程
- [ ] API负载 (并发10个PDF) < 2秒平均应答

---

## XI. 成功标准

### 功能标准
1. ✓ 支持 > 100页复杂PDF处理
2. ✓ 版面分析准确率 > 85%
3. ✓ 表格识别准确率 > 80%
4. ✓ 多格式导出 (JSON/MD/HTML)

### 性能标准
1. ✓ 单页处理 < 100ms
2. ✓ 整文档处理 < 30秒 (100页)
3. ✓ 内存占用 < 500MB (100页)
4. ✓ WASM包体积 < 50MB

### 可维护性标准
1. ✓ > 80% 代码覆盖率测试
2. ✓ 核心模块独立可测试
3. ✓ 清晰的模块边界 (phase间数据格式固定)
4. ✓ 完整的API文档 + 示例

---

## 总结

本架构方案核心策略:

1. **分层设计**: 绑定层→算法层→编排层→应用层，清晰职责
2. **渐进实现**: 先快速原型(聚类表格)，后完整功能(边框检测/Tagged PDF)
3. **多代码库**: WASM快速原型 + Rust核心库 + TypeScript应用，各取所长
4. **可维护性**: 每个模块独立测试，Phase间数据格式固定，支持配置替换算法

**关键决策**:
- ✓ XY-Cut++ (vs ML) 用于阅读顺序
- ✓ 聚类表格先行 (vs完整边框检测)
- ✓ 混合TypeScript+Rust (vs 全Rust/全JS)
- ✓ 完整5 Phase流水线 (vs 简化版)

**预期产出**: 
- 14-18周交付 **生产级 WASM PDF版面分析系统**
- 支持 > 100 种文档类型 (Kreuzberg继承)
- 可集成Docling/TATR升级版本

---

## 参考资源

本项目相关知识库:
- [[odl-pdfium-migration]] — 详细迁移工作量评估
- [[odl-java-pipeline]] — 5阶段处理流程
- [[cross-layout-algorithms]] — 算法对比
- [[kreuzberg-overview]] — Rust架构参考
- [[embed-pdf-viewer]] — WASM构建参考
- [[PDFIUM_WASM_BUILD_GUIDE]] — 构建指南

