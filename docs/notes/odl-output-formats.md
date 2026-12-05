# ODL 输出格式与标题检测

> JSON schema、Markdown 输出规则、CaptionProcessor 标题关联算法
> See also: [[odl-mcp-server]], [[odl-table-detection]]

## 1. JSON 输出结构

```json
{
  "file name": "document.pdf",
  "number of pages": 10,
  "author": "Author Name",
  "title": "Document Title",
  "creation date": "2024-01-01",
  "modification date": "2024-06-01",
  "kids": [
    {
      "type": "paragraph | heading | table | caption | image | list | textBlock",
      "id": 17,
      "page number": 1,
      "bounding box": [left, bottom, right, top],
      "font": "ArialMT",
      "font size": 10.0,
      "text color": "[0.0, 0.0, 0.0, 1.0]",
      "content": "Text content here..."
    }
  ]
}
```

### 类型特有字段

| 类型 | 额外字段 |
|------|----------|
| heading | `"heading level": 1` |
| table | `"number of rows"`, `"rows": [...]`, `"previous table id"`, `"next table id"` |
| caption | `"linked content id": 123` |
| image | `"image path"`, `"image format"` |
| list | `"list items": [...]` |

---

## 2. Markdown 输出规则

### 标题

```markdown
# 标题文本        ← H1
## 标题文本       ← H2
### 标题文本      ← H3
```
层级上限 H6（Markdown 标准）。

### 表格

```markdown
| Header 1 | Header 2 |
|----------|----------|
| Cell 1   | Cell 2   |
```
标准 pipe table，`---` 分隔线。

### 列表

```markdown
- 无序列表项
  - 嵌套项
```
支持嵌套，保留换行（可配置）。

### 图片

```markdown
![alt text](image_path)
```
- 支持 Base64 嵌入数据
- alt text 从描述中清理特殊字符

### 公式

```markdown
$$
\frac{a}{b}
$$
```
LaTeX 格式，`$$` 包裹。

### 页分隔

可配置分隔符，支持页码占位符 `%page-number%`:
```
--- Page 1 ---
```

---

## 3. CaptionProcessor — 图表标题关联

- **来源**: `CaptionProcessor.java`
- **用途**: 将文本标题关联到对应的表格/图片

### 关键参数

| 参数 | 值 | 说明 |
|------|-----|------|
| `CAPTION_PROXIMITY_THRESHOLD` | 0.75 | 标题匹配概率阈值 |
| `CAPTION_VERTICAL_OFFSET_RATIO` | 1.0 | 垂直偏移容差 (× 字号) |
| `CAPTION_HORIZONTAL_OFFSET_RATIO` | 1.0 | 水平偏移容差 (× 字号) |
| `SUBTLE_IMAGE_RATIO_THRESHOLD` | 0.01 | 过滤极细长图片 |

### 算法步骤

```
1. 创建图片对象
   → 从 ImageChunk 和 TableBorder 创建 SemanticFigure
   → 过滤极细长图片 (宽高比 < 0.01)

2. 文本邻近检查
   → 检查文本是否在图片边界内
   → 字号 × offset_ratio 计算邻近范围
   → 边界外文本 = 潜在标题

3. 标题概率计算
   → CaptionUtils.imageCaptionProbability()
   → 对比图片前/后的文本节点
   → 概率 ≥ 75% → 确认为标题

4. 关联
   → SemanticTextNode → SemanticCaption
   → 通过 linkedContentId 链接到图片/表格
```

### 双向检查

- **前向**: 图片之前的文本（"Table 1: ..."）
- **后向**: 图片之后的文本（"Figure 1. ..."）
- 取概率更高的方向

### 处理顺序

```
顺序处理内容列表:
  维护状态: last_text_node, current_image
  遇到文本 → 更新 last_text_node
  遇到图片 → 检查 last_text_node 是否为标题
  处理跨图片/文本边界的断裂标题
```

### 输出

- 标题通过 `linkedContentId` 关联到图片/表格
- JSON 中 caption 元素含 `"linked content id"` 字段
- Markdown 中标题紧跟图片/表格输出

---

## 4. 格式选择建议

| 场景 | 推荐格式 |
|------|----------|
| LLM/AI 处理 | `json`（结构化，含坐标和元数据）|
| 人类阅读 | `markdown`（可读性好）|
| Web 展示 | `html` |
| 纯文本提取 | `text` |
| 保留图片 | `markdown-with-images` |
| 复杂排版 | `markdown-with-html` |

---

## 5. 内容脱敏

`sanitize=true` 时替换敏感信息:

| 类型 | 替换为 |
|------|--------|
| 邮箱 | 占位符 |
| 电话 | 占位符 |
| IP 地址 | 占位符 |
| 信用卡 | 占位符 |
| URL | 占位符 |
