# OpenDataLoader PDF 功能详解

> PDF 提取、OCR、版面分析、无障碍合规的技术细节
> See also: [[odl-overview]], [[cross-pdf-comparison]]

## 1. 文本提取

### XY-Cut++ 阅读顺序算法

XY-Cut++ 是核心阅读顺序算法，解决传统解析器阅读顺序错乱问题：

| 特性 | 说明 |
|------|------|
| 跨布局元素 | 正确处理跨栏的页眉页脚 |
| 多栏布局 | 自适应轴选择处理多栏 |
| L 形区域 | 处理非矩形文本区域 |
| 密度分析 | 基于文本密度选择切分轴 |
| 确定性输出 | 多次运行结果一致 |

### 配置

```bash
--reading-order off     # 关闭阅读顺序
--reading-order xycut   # XY-Cut++ 算法 (推荐)
```

### 文本保留

- 可选保留原始换行符
- 页级文本提取
- 隐藏文本检测（安全过滤）

---

## 2. OCR 能力

### OCR 引擎

- **EasyOCR** (通过 Docling 集成)
- 运行在 Docling FastAPI 服务端

### 语言支持

80+ 语言，包括：

| 语系 | 语言 |
|------|------|
| 东亚 | 中/日/韩 (简繁) |
| 欧洲 | 英/德/法/西/意等 |
| 阿拉伯 | 阿拉伯语 |
| 其他 | 印度语系、东南亚语系等 |

### 使用方式

```bash
# 启动 Hybrid 后端
opendataloader-pdf-hybrid --port 5002 --force-ocr --ocr-lang "ko,en"

# 客户端调用
opendataloader-pdf --hybrid docling-fast file.pdf
```

### OCR 特性

| 特性 | 说明 |
|------|------|
| 强制 OCR | `--force-ocr` 处理图片型 PDF |
| 多语言 | `--ocr-lang "ko,en"` 指定语言 |
| 自动检测 | 混合语言文档自动识别 |

---

## 3. 版面分析 / 文档结构解析

### 表格处理

| 方法 | 说明 | 适用场景 |
|------|------|----------|
| `default` | 基于边框检测 | 有线表格 |
| `cluster` | 边框 + 文本聚类 | 无线/复杂表格 |

```bash
--table-method default   # 边框检测
--table-method cluster   # 边框+聚类
```

### 标题层级

- 自动检测标题层级 (H1, H2, H3...)
- 建立文档层级结构

### 列表检测

- 有序列表
- 无序列表
- 嵌套列表

### 跨布局检测

- 识别跨越多栏的元素
- 正确处理页眉/页脚位置

### 段落处理

- 文本流重建
- 语义段落分组

---

## 4. 其他 PDF 功能

### 图片提取

```bash
--image-output off        # 不提取
--image-output embedded   # 嵌入输出
--image-output external   # 外部文件
--image-format png        # 图片格式
```

每个图片附带坐标 `[left, bottom, right, top]`。

### 公式提取

- LaTeX 格式的数学公式
- 科学论文 PDF 的公式识别
- 语义公式对象（类型感知）

### AI 图表描述

- Hybrid 模式下 AI 生成图表/图片描述
- 富文本内容增强

### 内容安全过滤

| 过滤器 | 说明 |
|--------|------|
| hidden-text | 隐藏文本检测 |
| off-page | 页外内容检测 |
| tiny | 极小文本过滤 |

```bash
--content-safety-off all           # 关闭所有
--content-safety-off hidden-text   # 关闭隐藏文本检测
```

### 删除线检测

- 实验性功能
- 检测带删除线的文本

### CID 字体支持

- 复杂亚洲字体处理
- ToUnicode 映射

---

## 5. 无障碍合规

### 当前支持

- Tagged PDF 结构提取
- 原生 PDF 结构标签
- WCAG 算法集成

### 计划功能 (Q2 2026)

| 功能 | 说明 |
|------|------|
| PDF/UA 合规 | 完整 PDF/UA 标准 |
| Auto-tagging | 从非标记 PDF 生成 Tagged PDF |
| Well-Tagged PDF | WTP 规范合规 |

---

## 6. Hybrid 混合模式

### 架构

```
┌─────────────┐     ┌──────────────────┐
│ ODL Core    │────▶│ TriageProcessor  │
│ (veraPDF)   │     │   ↓ 简单页面      │
│             │     │   Java 启发式     │
│             │     │   ↓ 复杂页面      │
│             │     │   AI 后端路由     │
└─────────────┘     └──────────────────┘
                           │
                    ┌──────▼──────┐
                    │  Docling    │
                    │  FastAPI    │
                    │  (EasyOCR)  │
                    └─────────────┘
```

### 模式

| 模式 | 说明 |
|------|------|
| `auto` | 自动判断页面复杂度，按需路由 |
| `full` | 所有页面都经过 AI 后端 |

### 配置

```bash
--hybrid docling-fast          # 使用 Docling 后端
--hybrid-url http://...        # 自定义后端地址
--hybrid-timeout 30000         # 超时时间 (ms)
```

---

## 7. 输出格式

- JSON（结构化数据）
- Markdown
- HTML

### 结构树模式

```python
convert(..., use_struct_tree=True)  # 使用 PDF 原生结构树
```
