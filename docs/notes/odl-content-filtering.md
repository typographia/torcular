# 内容过滤与页眉页脚检测 (ODL)

> OpenDataLoader PDF 的内容清洗、背景去除、页眉页脚识别、删除线检测
> See also: [[odl-xy-cut-plus-plus]], [[odl-table-detection]]

## 1. ContentFilterProcessor — 内容过滤

- **来源**: `ContentFilterProcessor.java`
- **工具类**: `TextProcessor.java`（内部调用）
- **用途**: 在版面分析之前清洗原始 PDF 内容
- **时机**: 所有页面进入 Triage **之前**统一执行 (`filterAllPages()`)

### 处理流水线

```
原始内容
  → 1. 去重文本块 (removeSameTextChunks)
  → 2. 移除文本装饰图片 (removeTextDecorationImages)
  → 3. 过滤微小文本 (filterTinyText, height ≤ 1pt)
  → 4. 移除页外内容 (页面 BoundingBox 过滤)
  → 5. 合并邻近文本块 (mergeCloseTextChunks)
  → 6. 修剪空白 + 按空格分裂 (trimTextChunksWhiteSpaces)
  → 7. 背景检测与移除
  → 8. 替换未定义字符 (replaceUndefinedCharacters, U+FFFD)
  → 清洗后内容
```

### TextProcessor 工具方法

| 方法 | 说明 |
|------|------|
| `mergeCloseTextChunks()` | 合并同基线、同风格邻近 TextChunk |
| `removeSameTextChunks()` | 去除完全重复的文本块 |
| `filterTinyText()` | 移除高度 ≤ 1pt 的微文本 |
| `removeTextDecorationImages()` | 移除紧邻文本的装饰性图片 |
| `trimTextChunksWhiteSpaces()` | 修剪空白并按空格拆分 |
| `measureReplacementCharRatio()` | 检测 CID 字体替换字符比例 |

### 背景检测规则

```
IF (width > 50% page AND height > 10% page)
   OR (width > 10% page AND height > 50% page)
THEN → 背景元素，移除
```

识别大的水平/垂直矩形为背景装饰，不参与内容分析。

### 页外内容过滤

- 使用页面 BoundingBox 过滤
- 移除坐标超出页面的内容
- 防止隐藏内容干扰阅读顺序

---

## 2. HeaderFooterProcessor — 页眉页脚检测

- **来源**: `HeaderFooterProcessor.java`

### 算法步骤

1. **内容排序** — 按位置排列每页内容
2. **模式检测** — 跨页查找重复内容
3. **边界检测** — 确定页眉/页脚区域
4. **内容提取** — 从识别区域提取内容
5. **内容处理** — 布局管线处理提取的内容

### 空间过滤

| 区域 | 条件 |
|------|------|
| 页眉 | bottomY < 2/3 页面高度 |
| 页脚 | topY > 1/3 页面高度 |

### 检测策略

| 策略 | 说明 |
|------|------|
| 精确文本匹配 | 跨页完全相同的文本 |
| 列表标签模式 | 阿拉伯/罗马/字母编号 |
| 单页模式 | 单页文档的特殊处理 |
| 双页模式 | 对开页的交替模式 |

### 支持的模式

- 页码（阿拉伯、罗马、字母）
- 重复的标题/章节名
- 文档标题 + 页码组合
- 对开页（奇偶页不同页眉页脚）

---

## 3. HiddenTextProcessor — 隐藏文本检测

- **来源**: `HiddenTextProcessor.java`
- **时机**: 在 ContentFilter 之后，顺序执行（非并行，因需 PDF 渲染）

### 算法

1. 使用 `ContrastRatioConsumer` 计算文本与背景对比度
2. 对比度 < 1.2 的文本判定为隐藏
3. 可配置: 过滤移除 OR 标记为 hidden

### 应用场景

- 白底白字（PDF 无障碍合规检查）
- 低对比度水印文本
- 隐藏的元数据/标记文本

---

## 4. StrikethroughProcessor — 删除线检测

- **来源**: `StrikethroughProcessor.java`
- **类型**: 实验性功能

### 算法步骤

1. **线条检测** — 查找页面上的水平线
2. **文本匹配** — 将线条与文本块关联
3. **验证** — 多重过滤防止误报
4. **标记** — 用 `~~` Markdown 语法包裹删除线文本

### 过滤条件（全部需满足）

| 过滤器 | 阈值 | 说明 |
|--------|------|------|
| 垂直中心容差 | 0.2 | 线条在文本垂直中心附近 |
| 水平重叠 | > 80% | 线条水平覆盖文本 |
| 线宽比 | < 1.5× 文本宽度 | 排除过长的线 |
| 笔画粗细 | < 1.3× 文本高度 | 排除粗背景填充线 |
| 文本块数 | ≤ 1 | 每条线最多匹配一个文本块 |

### 排除项

- 表格边框线（不标记为删除线）
- 粗于文本高度的线（背景填充）
- 水平覆盖不足的线

### 输出格式

```markdown
正常文本 ~~被删除的文本~~ 继续正常文本
```

---

## 处理管线位置

```
Phase 0: ContentFilterProcessor  ← 最先，清洗原始内容
  ↓
Phase 0: HiddenTextProcessor     ← 可选，隐藏文本检测
  ↓
TriageProcessor                  ← 判断页面复杂度 → JAVA / BACKEND
  ↓
Phase B: TableProcessors         ← 表格边框检测
  ↓
Phase B: StrikethroughProcessor  ← 删除线标记（表格之后）
  ↓
Phase C: Paragraph/List/Heading  ← 语义检测
  ↓
Phase D: HeaderFooterProcessor   ← 页眉页脚识别（语义检测之后）
  ↓
Phase D: LevelProcessor          ← 层级结构
  ↓
Phase E: ContentSanitizer        ← 内容清理
  ↓
Phase E: XY-Cut++ + 输出生成     ← 排序与输出
```
