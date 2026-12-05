# 版面组装与层级重建 (Kreuzberg)

> RT-DETR 检测结果 + OCR 元素 → 结构化文档输出的组装流水线
> See also: [[kreuzberg-rtdetr-layout]], [[kreuzberg-tatr-table]]

## 1. Layout Assembly — 版面组装

- **来源**: `crates/kreuzberg/src/ocr/layout_assembly.rs`
- **用途**: 将版面检测结果与 OCR 文本合并为结构化输出

### 输入

| 来源 | 内容 |
|------|------|
| OCR 后端 | `OcrElement` 列表（文本 + 坐标）|
| RT-DETR | `DetectionResult`（区域 + 类别）|
| 约束 | 两者必须处于**同一像素坐标系** |

### 组装流程

```
1. 文本分配 — OCR 元素 → 版面区域
2. 区域排序 — 阅读顺序排列
3. 渲染输出 — 按类别渲染各区域
```

---

### Step 1: OCR 元素分配

**策略**: 中心点包含 (Center-point Containment)

```
对每个 OCR 元素:
  计算其中心点坐标
  检查落在哪个版面区域内
  若多个区域重叠 → 选择面积最小的区域
  （面积最小 = 最精确的包含）
```

### Step 2: 区域排序（阅读顺序）

**多栏检测**:
- 分析区域边缘分布
- 最小栏间距: 20px
- 最小垂直跨度: 30% 内容高度
- 每栏需 ≥ 2 个区域
- 按栏排序，栏内按 Y 坐标排序

### Step 3: 渲染规则

| 检测类别 | 渲染方式 |
|----------|----------|
| Title | `# heading` |
| SectionHeader | `## heading` |
| Code | `` ``` fenced block ``` `` |
| Formula | `$$ math mode $$` |
| ListItem | `- list item` |
| Picture | 普通段落（保留嵌入文本）|
| PageHeader | **跳过** |
| PageFooter | **跳过** |
| Table | TATR 表格识别流程 |

### 文本质量门控

```
if 页面级文本的字母数字占比 < 40%:
    回退到纯文本输出（OCR 质量不足）
```

---

## 2. 表格处理管线

```
RT-DETR 检测 Table 区域
  → 裁剪区域图片
  → TATR 推理 (行列检测)
  → 构建单元格网格 (row × column 交集)
  → OCR 文本匹配 (IoW ≥ 20%)
  → 若 TATR 失败 → 启发式网格回退
  → Markdown 表格输出 (pipe escaping)
```

---

## 3. 文档层级重建 (Hierarchy Reconstruction)

- **来源**: `crates/kreuzberg/src/pdf/hierarchy/`
- **用途**: 从 PDF 原生结构（非 OCR）重建文档层级

### 重建流程

```
1. 字符数据提取
   → 从 PDF 提取字符 + 字体 + 位置信息

2. 字符合并
   → 基于邻近性合并为 text blocks

3. 字号聚类
   → K-means 聚类字号分布
   → 识别标题字号 vs 正文字号

4. 层级分配
   → Smart assignment: 标题字号 → H1/H2/H3...

5. 层级树构建
   → HierarchyBlock 树结构
```

### 特点

- 保留 PDF 字符位置和字体信息
- 基于字号聚类自动检测标题层级
- 处理孤立文本和废弃内容
- 无需 OCR（直接从 PDF 文本层）

---

## 4. 多栏处理 (Column Detection)

- **来源**: `crates/kreuzberg/src/pdf/structure/columns.rs`

### 栏检测算法

```
1. 分析 PDF 页面对象的 X 坐标分布
2. 查找最大间隙 > 4% 页面宽度
3. 验证两栏各跨 > 30% 页面高度
4. 分割对象为左/右栏组
```

### 布局组装中的多栏

- 在区域级别检测栏分割
- 按栏排序，栏内按 Y 坐标
- 每栏独立的阅读顺序

---

## 5. 预处理模块

- **来源**: `crates/kreuzberg/src/layout/preprocessing.rs`

### 三种预处理模式

| 模式 | 用途 | 说明 |
|------|------|------|
| `preprocess_imagenet` | 标准推理 | resize + ImageNet 标准化 |
| `preprocess_imagenet_letterbox` | RT-DETR / TATR | 保持宽高比 + padding |
| `preprocess_letterbox` | YOLO | YOLO-style padding (114.0) |

### ImageNet 标准化

```
RGB:
  mean = [0.485, 0.456, 0.406]
  std  = [0.229, 0.224, 0.225]

BGR (SLANeXT):
  mean = [0.485, 0.456, 0.406]  (按 BGR 通道)
  std  = [0.229, 0.224, 0.225]
```

---

## 6. 后处理启发式

- **来源**: `crates/kreuzberg/src/layout/postprocessing/heuristics.rs`

### 处理流水线

```
RT-DETR 原始检测
  → 置信度过滤 (0.45 / 0.50)
  → 全页图片移除 (>90%)
  → 微小区域降级 (<3%, <0.7)
  → 重叠解决 (IoU > 0.8, 最多 3 轮)
  → 标签优先规则
  → 清洗后检测结果
```

### 标签优先规则

| 场景 | 优先级 |
|------|--------|
| Code vs Other | Code 优先（80%+ 包含）|
| ListItem vs Text | ListItem 优先（面积 ±20%）|
| Text vs Table/Picture | Text 优先（置信 ≥）|

---

## 完整管线总结

```
PDF 页面
  → 渲染为图片
  → RT-DETR 版面检测 (17 类)
  → 后处理启发式清洗
  → OCR 文本分配到区域
  → 表格区域 → TATR → 网格 → Markdown
  → 多栏检测与排序
  → 按类别渲染为 Markdown
  → 输出结构化文档
```
