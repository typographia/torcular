# Notes 文件命名与组织规则

## 命名规则

- 文件名使用 `kebab-case`，格式: `{项目或主题}-{子主题}.md`
- 项目前缀区分来源: `kreuzberg-`, `odl-` (opendataloader-pdf)
- 跨项目通用主题使用 `cross-` 前缀
- 文件名应简洁但自描述，3-5 个英文单词

## 示例

- `kreuzberg-overview.md` — kreuzberg 项目总览
- `kreuzberg-pdf-extraction.md` — PDF 抽取功能详解
- `odl-overview.md` — opendataloader-pdf 项目总览
- `cross-pdf-comparison.md` — 两项目 PDF 能力对比

## 文件结构

- 每个文件 150-250 行，不超过 250 行
- 使用 wiki 风格扩展: 在文件头部用 `> See also: [[other-note]]` 链接相关笔记
- 头部包含简短的 one-liner 描述（作为 subtitle）
- 正文使用 Markdown 标题层级: h1 主题, h2 子主题, h3 细节

## 特殊文件

- `CLAUDE.md` — 本文件，命名规则说明
- `TODO.md` — 任务追踪
- `INDEX.md` — 所有笔记的索引（可选）
