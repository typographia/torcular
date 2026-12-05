# SLANeXT 与其他表格模型 (Kreuzberg)

> SLANeXT 表格 HTML 重建 + Table Classifier + YOLO 变体
> See also: [[kreuzberg-tatr-table]], [[kreuzberg-rtdetr-layout]]

## 1. SLANeXT — 表格 HTML 结构识别

- **来源**: `crates/kreuzberg/src/layout/models/slanet.rs`
- **模型**: SLANeXT (Sequence-to-Sequence, ~365MB each variant)
- **用途**: 表格区域 → HTML 结构 + 单元格多边形

### 模型规格

**输入**: `x` f32 [batch, 3, 512, 512] (固定尺寸)

**输出**:

| 张量 | 类型 | 形状 | 说明 |
|------|------|------|------|
| `fetch_name_0` | f32 | [batch, seq_len, 8] | 单元格多边形 bbox |
| `fetch_name_1` | f32 | [batch, seq_len, 50] | 结构 token logits |

### 50 个 HTML 结构 Token

| 索引范围 | Token 类型 | 示例 |
|----------|-----------|------|
| 0 | sos | 序列开始 |
| 49 | eos | 序列结束 |
| 1-48 | HTML 标签 | 见下表 |

**HTML 标签 Token**:

| Token | 说明 |
|-------|------|
| `<thead>`, `</thead>` | 表头区域 |
| `<tbody>`, `</tbody>` | 表体区域 |
| `<tr>`, `</tr>` | 表格行 |
| `<td>`, `</td>` | 单元格 |
| ` colspan="2"` ~ ` colspan="20"` | 跨列属性 (11 tokens) |
| ` rowspan="2"` ~ ` rowspan="20"` | 跨行属性 (19 tokens) |
| `>` | 标签关闭（带属性时）|

### 预处理

```
1. 宽高比保持缩放至 512×512 内
2. Letterbox 填充（零填充）
3. BGR 通道顺序（PaddleOCR 约定）
4. ImageNet 标准化 (BGR):
   mean = [0.485, 0.456, 0.406]
   std  = [0.229, 0.224, 0.225]
```

### 单元格多边形

每个单元格表示为 4 角点（顺时针）:
```
[x1, y1, x2, y2, x3, y3, x4, y4]
```
非矩形表格也能精确定位（倾斜、变形表格）。

### 结构解码

```
1. 解码结构 token 序列
2. 按 <tr>/<td> 构建 row-column 网格
3. 解码多边形坐标（× 原始尺寸）
4. 将 OCR 文本匹配到多边形区域
5. 生成 HTML 或 Markdown 表格
```

### 变体

| 变体 | 用途 |
|------|------|
| Wired (有线) | 有边框线的表格 |
| Wireless (无线) | 无边框线的表格 |

由 Table Classifier 自动选择变体。

---

## 2. Table Classifier — 表格分类器

- **来源**: `crates/kreuzberg/src/layout/models/table_classifier.rs`
- **用途**: 分类表格为有线/无线，选择 SLANeXT 变体

### 流程

```
裁剪的表格图片
  → Table Classifier 推理
  → wired / wireless 分类
  → 选择对应的 SLANeXT 变体
  → SLANeXT 推理获取结构
```

---

## 3. YOLO 变体

- **来源**: `crates/kreuzberg/src/layout/models/yolo.rs`
- **用途**: RT-DETR 的替代模型，用于版面检测

### 支持的 YOLO 模型

| 模型 | 类别数 | 输出格式 | 需要 NMS |
|------|--------|----------|----------|
| YOLOv10/DocLayNet | 11 | Decoded | 是 |
| DocStructBench | 10 | Raw | 是 |
| YOLOX | — | Grid decoding | 是 |

### YOLOX 特点

- 网格解码 strides: [8, 16, 32]
- 需要 Letterbox 预处理
- 需要 NMS 后处理

---

## 4. NMS — 非极大抑制

- **来源**: `crates/kreuzberg/src/layout/postprocessing/nms.rs`

### 算法: Greedy NMS

```
1. 按置信度降序排列检测框
2. 取最高分框加入结果
3. 计算与剩余框的 IoU
4. 移除 IoU > 阈值的框
5. 重复直到处理完所有框
```

### 配置

- IoU 阈值可配置
- 仅 YOLO 模型需要（RT-DETR 是 NMS-free）

---

## 5. 模型管理

- **来源**: `crates/kreuzberg/src/layout/model_manager.rs`

| 模型 | 大小 | 来源 |
|------|------|------|
| RT-DETR v2 (Heron) | ~168MB | HuggingFace |
| TATR | ~30MB | HuggingFace |
| SLANeXT wired | ~365MB | HuggingFace |
| SLANeXT wireless | ~365MB | HuggingFace |
| YOLO variants | varies | HuggingFace |

**缓存位置**: `.kreuzberg/layout/` 或 `$KREUZBERG_CACHE_DIR/layout`

---

## 模型选择对比

| 模型 | 任务 | 输入 | NMS | 输出 |
|------|------|------|-----|------|
| **RT-DETR** | 页面版面 | 640² | 无 | 17 类 bbox |
| **TATR** | 表格行列 | 800-1333 | IoB | 7 类 |
| **SLANeXT** | 表格 HTML | 512² | 无 | 50 tokens |
| **YOLO** | 页面版面 (备选) | varies | 是 | 10-11 类 |
| **Table Classifier** | 有线/无线 | 裁剪表格 | 无 | 2 类 |
