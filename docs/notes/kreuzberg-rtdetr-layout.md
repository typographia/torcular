# RT-DETR 版面检测 (Kreuzberg)

> 基于 Docling RT-DETR v2 的端到端文档版面分析模型
> See also: [[kreuzberg-pdf-capabilities]], [[kreuzberg-layout-assembly]]

## 概述

Kreuzberg 使用 **RT-DETR v2**（Real-Time Detection Transformer）进行文档版面检测。
这是一个基于 Transformer 的端到端目标检测模型，**无需 NMS 后处理**。

- **来源**: `crates/kreuzberg/src/layout/models/rtdetr.rs`
- **模型**: Docling Heron 变体 (~168MB)
- **框架**: ONNX Runtime 推理
- **特点**: NMS-free，端到端 Transformer

---

## 模型规格

### 输入

| 张量 | 类型 | 形状 | 说明 |
|------|------|------|------|
| `images` | f32 | [batch, 3, 640, 640] | 预处理后的像素数据 |
| `orig_target_sizes` | i64 | [batch, 2] | 原始图像 [height, width] |

### 输出

| 张量 | 类型 | 形状 | 说明 |
|------|------|------|------|
| `labels` | i64 | [batch, num_queries] | 类别 ID (0-16) |
| `boxes` | f32 | [batch, num_queries, 4] | 原始坐标边界框 |
| `scores` | f32 | [batch, num_queries] | 置信度分数 |

### 17 个检测类别

| ID | 类别 | 说明 |
|----|------|------|
| 0 | Caption | 图片/表格标题 |
| 1 | Footnote | 脚注 |
| 2 | Formula | 数学公式 |
| 3 | ListItem | 列表项 |
| 4 | PageFooter | 页脚 |
| 5 | PageHeader | 页眉 |
| 6 | Picture | 图片 |
| 7 | SectionHeader | 章节标题 |
| 8 | Table | 表格 |
| 9 | Text | 正文文本 |
| 10 | Title | 文档标题 |
| 11 | DocumentIndex | 文档目录 |
| 12 | Code | 代码块 |
| 13 | CheckboxSelected | 已选复选框 |
| 14 | CheckboxUnselected | 未选复选框 |
| 15 | Form | 表单区域 |
| 16 | KeyValueRegion | 键值对区域 |

---

## 预处理

### Letterbox 变换

```
1. 保持宽高比缩放到 640×640 内
2. Lanczos3 重采样（高质量）
3. 短边填充至 640（padding = ImageNet 均值色）
4. ImageNet 标准化:
   mean = [0.485, 0.456, 0.406]
   std  = [0.229, 0.224, 0.225]
```

### 坐标映射

Letterbox 变换记录 scale 和 padding，用于：
- 将模型输出的坐标映射回原始图像空间
- 保证边界框精度不受缩放影响

---

## 推理

### ONNX Runtime 配置

- 线程预算: `resolve_thread_budget()` 自动根据系统配置
- Session 通过 `build_session()` 构建
- 支持批量推理（多页并行）

### 模型下载

- 首次使用自动从 HuggingFace 下载
- 仓库: `Kreuzberg/layout-models`
- 本地缓存: `.kreuzberg/layout/` 或 `$KREUZBERG_CACHE_DIR/layout`
- SHA256 校验确保完整性

---

## 后处理

### 置信度过滤

| 类别 | 阈值 | 原因 |
|------|------|------|
| SectionHeader, Title, Code, Form, KeyValueRegion | 0.45 | 专用类别，放宽阈值 |
| 其他类别 | 0.50 | 通用阈值 |

### 启发式清理

1. **全页图片移除** — 覆盖 >90% 页面 → 删除（装饰性背景）
2. **微小降级** — 表格/图片 <3% 页面 + 置信度 <0.7 → 降为 Text
3. **重叠解决** — IoU > 0.8 或包含 > 0.8 → 迭代解决（最多 3 轮）
4. **KVR-表格冲突** — 90%+ 重叠且置信差 <0.1 → 移除 KVR

### 重叠优先规则

| 规则 | 条件 | 保留 |
|------|------|------|
| Code 优先 | Code 被 80%+ 包含 | Code |
| ListItem 优先 | 面积差 ±20% | ListItem |
| Text 优先 | Text 置信度 ≥ Table/Picture | Text |

---

## 特点总结

| 特性 | 说明 |
|------|------|
| NMS-free | 端到端 Transformer，无需非极大抑制 |
| 17 类 | 覆盖文档常见版面元素 |
| 端到端 | 单次推理输出类别 + 框 + 置信度 |
| Letterbox | 保持宽高比，坐标精确映射 |
| 批量推理 | 支持多页并行处理 |
| 自动下载 | HuggingFace 模型管理 |

---

## 与其他模型的对比

> 详见 [[kreuzberg-yolo-slanet]]

| 模型 | 用途 | 输入 | NMS | 类别数 |
|------|------|------|-----|--------|
| RT-DETR v2 | **页面级版面检测** | 640×640 | 无 | 17 |
| TATR | 表格结构识别 | 变尺寸 | IoB | 7 |
| SLANeXT | 表格 HTML 重建 | 512×512 | 无 | 50 tokens |
