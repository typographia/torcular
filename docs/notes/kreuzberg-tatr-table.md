# TATR 表格结构识别 (Kreuzberg)

> Table Attention Transformer Recognition — 基于 DETR 的表格行列检测
> See also: [[kreuzberg-rtdetr-layout]], [[kreuzberg-slanext-table]]

## 概述

TATR 是 Kreuzberg 的表格**结构识别**模型——在 RT-DETR 检测到表格区域后，
裁剪该区域并运行 TATR 获取行、列、表头等精细结构。

- **来源**: `crates/kreuzberg/src/layout/models/tatr.rs`
- **模型**: Table Attention Transformer (DETR-based, ~30MB)
- **用途**: 表格区域 → 行列网格 + 跨行跨列

---

## 模型规格

### 输入

| 张量 | 类型 | 说明 |
|------|------|------|
| `pixel_values` | f32 [batch, 3, H, W] | 裁剪的表格图片（变尺寸）|

**预处理** (DETR 标准):
```
1. 短边缩放到 800px
2. 长边不超过 1333px
3. 保持宽高比
4. ImageNet 标准化 (RGB)
```

### 输出

| 张量 | 类型 | 形状 | 说明 |
|------|------|------|------|
| `logits` | f32 | [batch, 125, 7] | 125 个查询的类别 logits |
| `pred_boxes` | f32 | [batch, 125, 4] | 归一化框 (cx, cy, w, h) |

---

## 7 个检测类别

| ID | 类别 | 说明 |
|----|------|------|
| 0 | Table | 表格整体边界 |
| 1 | Column | 列 |
| 2 | Row | 行 |
| 3 | ColumnHeader | 列标题 |
| 4 | ProjectedRowHeader | 投影行标题 |
| 5 | SpanningCell | 跨行/跨列单元格 |
| 6 | NoObject | 背景类 |

---

## 后处理

### 置信度阈值

| 类别 | 阈值 |
|------|------|
| Row, Column, ColumnHeader, ProjectedRowHeader | 0.3 |
| SpanningCell | 0.5 |

### IoB-NMS（Intersection over Box）

不同类别使用不同 IoB 阈值:

| 类别 | IoB 阈值 | 原因 |
|------|----------|------|
| Row | 0.5 | 保留接近但独立的行 |
| Column | 0.3 | 允许窄相邻列共存 |

### 坐标转换

```
归一化框 (cx, cy, w, h) → 像素坐标 (x1, y1, x2, y2)
  cx, cy = 中心点
  w, h = 宽高
  → x1 = cx - w/2, x2 = cx + w/2
  → y1 = cy - h/2, y2 = cy + h/2
```

### 最小列宽

- 列宽 < 1% 表格宽度 → 噪声列，过滤

---

## 单元格网格构建

```
1. 收集所有检测到的 Row 和 Column
2. 对每对 (Row_i, Column_j):
   - 计算交集区域
   - 创建 Cell(i, j) 对应该交集
3. 检查 SpanningCell:
   - 若某单元格被 SpanningCell 大面积覆盖
   - 标记为跨行/跨列
4. 构建 Markdown 表格输出
```

---

## 与 RT-DETR 的协作

```
PDF 页面
  → RT-DETR 检测 Table 区域 (边界框)
  → 裁剪 Table 区域图片
  → TATR 推理 (行列检测)
  → 构建单元格网格
  → OCR 文本匹配到单元格 (IoW ≥ 20%)
  → Markdown 表格输出
```

### 文本匹配

使用 **IoW** (Intersection-over-Word-area) 将 OCR 文本分配到单元格:
- IoW ≥ 20% → 文本属于该单元格
- 多个单元格匹配 → 选择 IoW 最高的

---

## 回退机制

若 TATR 推理失败:
- 启发式网格重建
- 基于文本间距推测行列
- 降级但保证有输出

---

## 特点总结

| 特性 | 说明 |
|------|------|
| DETR-based | 端到端 Transformer，125 queries |
| 变尺寸输入 | 800-1333px 范围，适应各种表格 |
| 行列网格 | 自动构建 cell grid |
| 跨行跨列 | SpanningCell 检测 |
| IoB-NMS | 按类别不同的 NMS 策略 |
| 文本匹配 | IoW ≥ 20% 精确匹配 |
| 回退 | 启发式网格兜底 |
