# HTML Tree-Sitter 结构化信息提取

> Kreuzberg TSLP 语言分析系列

- **语言**: HTML
- **文件扩展名**: .html, .htm
- **上游仓库**: https://github.com/tree-sitter/tree-sitter-html
- **查询文件**: highlights.scm, injections.scm

## AST 节点类型 (node-types.json)

HTML grammar 非常精简，只有 17 个命名节点类型。

### 核心 DOM 节点

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `document` | doctype, element, entity, erroneous_end_tag, script_element, style_element, text | 根节点 |
| `element` | start_tag, end_tag, element, text, entity, script_element, style_element, self_closing_tag, erroneous_end_tag | HTML 元素 |
| `start_tag` | tag_name, attribute* | 开始标签 `<div class="foo">` |
| `end_tag` | tag_name | 结束标签 `</div>` |
| `self_closing_tag` | tag_name, attribute* | 自闭合标签 `<br/>` |
| `script_element` | start_tag, raw_text, end_tag | `<script>` 元素（内容不解析为 HTML） |
| `style_element` | start_tag, raw_text, end_tag | `<style>` 元素（内容不解析为 HTML） |
| `doctype` | — | `<!DOCTYPE html>` |

### 属性节点

| 节点类型 | 子节点 | 说明 |
|---------|--------|------|
| `attribute` | attribute_name, attribute_value, quoted_attribute_value | HTML 属性 |
| `quoted_attribute_value` | attribute_value? | 带引号的属性值 |
| `attribute_name` | — | 属性名（叶子节点） |
| `attribute_value` | — | 属性值（叶子节点） |

### 其他节点

| 节点类型 | 说明 |
|---------|------|
| `text` | 文本内容 |
| `raw_text` | script/style 内的原始文本 |
| `comment` | HTML 注释 `<!-- ... -->` |
| `entity` | HTML 实体 `&amp;` `&#123;` |
| `erroneous_end_tag` | 错误的结束标签 |
| `erroneous_end_tag_name` | 错误结束标签名 |
| `tag_name` | 标签名（叶子节点） |

### 匿名标记

`"`, `'`, `/>`, `<`, `<!`, `</`, `=`, `>`

## SCM 查询模式

### highlights.scm

| 模式 | @capture | 说明 |
|------|----------|------|
| `(tag_name)` | `@tag` | 所有标签名（如 div, span, p） |
| `(erroneous_end_tag_name)` | `@tag.error` | 错误的结束标签名 |
| `(doctype)` | `@constant` | DOCTYPE 声明 |
| `(attribute_name)` | `@attribute` | 属性名（如 class, id, href） |
| `(attribute_value)` | `@string` | 属性值 |
| `(comment)` | `@comment` | HTML 注释 |
| `["<" ">" "</" "/>"]` | `@punctuation.bracket` | 标签尖括号 |

### injections.scm

HTML 的 injections 是关键功能——将 `<script>` 和 `<style>` 内的内容注入到对应语言解析器。

```scheme
((script_element
  (raw_text) @injection.content)
 (#set! injection.language "javascript"))

((style_element
  (raw_text) @injection.content)
 (#set! injection.language "css"))
```

| 模式 | 注入语言 | 说明 |
|------|----------|------|
| `script_element > raw_text` | javascript | `<script>` 内的 JS 代码 |
| `style_element > raw_text` | css | `<style>` 内的 CSS 样式 |

## 结构化提取要点

### 元素提取
- **element** 节点包含 start_tag + 内容 + end_tag
- **start_tag** 包含 tag_name 和多个 attribute
- **self_closing_tag** 用于 `<br/>`, `<img/>` 等
- 递归嵌套：element 可以包含子 element

### 属性提取
- **attribute** = attribute_name + (quoted_)attribute_value
- 结构：`class="foo"` → attribute(attribute_name:"class", quoted_attribute_value(attribute_value:"foo"))

### Script/Style 注入
- **script_element** 和 **style_element** 的内容为 raw_text
- 通过 injections.scm 注入到 JavaScript 和 CSS 解析器
- 实现多语言混合解析

### 注释提取
- `(comment)` 节点匹配 `<!-- ... -->`

### 错误恢复
- `erroneous_end_tag` / `erroneous_end_tag_name` 捕获不匹配的结束标签
- 允许部分解析不完整的 HTML

## See also
- [kreuzberg-tree-sitter.md](../kreuzberg-tree-sitter.md) — 通用 TSLP 集成架构
- [tsl-javascript.md](tsl-javascript.md) — JS 语言分析（HTML 注入目标）
- [tsl-css.md](tsl-css.md) — CSS 语言分析（HTML 注入目标）
