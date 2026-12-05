# OpenDataLoader MCP 服务器

> LLM 工具调用集成 — 通过 MCP 协议让 AI 代理直接调用 PDF 解析
> See also: [[odl-overview]], [[odl-output-formats]]

## 概述

ODL 提供了 MCP (Model Context Protocol) 服务器，允许 Claude、GPT 等 LLM 代理
通过标准工具调用接口直接解析 PDF 文件。

- **来源**: `python/opendataloader-pdf-mcp/`
- **框架**: FastMCP (Python)
- **安装**: `uvx opendataloader-pdf-mcp`

---

## 架构

```
LLM 代理 (Claude/GPT)
  │ MCP 协议
  ▼
FastMCP Server
  │ convert_pdf 工具
  ▼
opendataloader_pdf.convert()
  │ 子进程调用
  ▼
Java CLI (JAR)
  │
  ▼
veraPDF Core → 输出文件
```

---

## 暴露的工具: `convert_pdf`

### 输入参数

#### 基础参数

| 参数 | 类型 | 必填 | 说明 |
|------|------|------|------|
| `input_path` | string | 是 | PDF 文件路径 |
| `format` | string | 否 | 输出格式，默认 `markdown` |
| `password` | string | 否 | 加密 PDF 密码 |
| `pages` | string | 否 | 页码范围，如 `"1,3,5-7"` |

#### 格式选项

| format 值 | 说明 |
|-----------|------|
| `json` | JSON 结构化数据 |
| `markdown` | Markdown 文本 |
| `text` | 纯文本 |
| `html` | HTML |
| `markdown-with-html` | Markdown + HTML 混合 |
| `markdown-with-images` | Markdown + 图片 |

#### 阅读与表格

| 参数 | 类型 | 说明 |
|------|------|------|
| `reading_order` | string | `off` / `xycut` |
| `table_method` | string | `default` / `cluster` |
| `use_struct_tree` | bool | 使用 PDF 原生结构树 |

#### 内容控制

| 参数 | 类型 | 说明 |
|------|------|------|
| `keep_line_breaks` | bool | 保留原始换行 |
| `sanitize` | bool | 替换邮箱/电话/IP/信用卡/URL |
| `content_safety_off` | string | `all`/`hidden-text`/`off-page`/`tiny`/`hidden-ocg` |
| `replace_invalid_chars` | string | 替换无效字符 |
| `detect_strikethrough` | bool | 删除线检测（实验性）|
| `include_header_footer` | bool | 包含页眉页脚 |

#### 图片选项

| 参数 | 类型 | 说明 |
|------|------|------|
| `image_output` | string | `off` / `embedded` / `external` |
| `image_format` | string | `png` / `jpeg` |
| `image_dir` | string | 图片保存目录 |

#### 页面分隔

| 参数 | 说明 |
|------|------|
| `markdown_page_separator` | Markdown 页分隔符，`%page-number%` 占位 |
| `text_page_separator` | 文本页分隔符 |
| `html_page_separator` | HTML 页分隔符 |

#### Hybrid 模式

| 参数 | 类型 | 说明 |
|------|------|------|
| `hybrid` | string | `off` / `docling-fast` |
| `hybrid_mode` | string | `auto` / `full` |
| `hybrid_url` | string | 后端服务器 URL |
| `hybrid_timeout` | int | 超时 (ms) |
| `hybrid_fallback` | bool | 后端错误时 Java 回退 |

### 输出

转换后的内容作为字符串返回。

---

## 包结构

```
opendataloader-pdf-mcp/
├── pyproject.toml
├── README.md
└── src/opendataloader_pdf_mcp/
    ├── __init__.py
    └── server.py
```

---

## 错误处理

| 检查 | 行为 |
|------|------|
| 文件不存在 | 直接报错 |
| 格式不支持 | 验证拒绝 |
| 转换失败 | try-catch + 清理临时文件 |
| 无输出文件 | 验证返回空 |

---

## 特点

| 特性 | 说明 |
|------|------|
| 无认证 | 依赖文件系统权限 |
| 无流式 | 同步处理 |
| 临时目录 | `tempfile.TemporaryDirectory` 自动清理 |
| Hybrid 支持 | 完整传递 Hybrid 模式参数 |

---

## 使用示例

### Claude Desktop 配置

```json
{
  "mcpServers": {
    "opendataloader-pdf": {
      "command": "uvx",
      "args": ["opendataloader-pdf-mcp"]
    }
  }
}
```

### 调用示例

LLM 代理可调用：
```python
convert_pdf(
    input_path="/path/to/paper.pdf",
    format="markdown",
    reading_order="xycut",
    table_method="cluster",
    hybrid="docling-fast"
)
```
