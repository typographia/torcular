# Boolan 培训 PDF 专项优化待办

源文件：`test-corpus/基于GPT的软件开发高级培训(2)(1).pdf`
翻译输出：`output-samples/boolan-gpt-llm-native.pdf`
LLM 日志：`output-samples/boolan-gpt-llm-log.jsonl`

## 问题清单（截图审计确认）

### P0 翻译内容丢失

| # | 问题 | 根因 | 修复方案 |
| --- | --- | --- | --- |
| 1 | p4 克隆页只有 footer 翻译，课程大纲完全缺失 | 5/35 段溢出 → padding 页未包含翻译内容 | 段间距借用（Level 2）使 region 够用，消除溢出 |
| 2 | p2 克隆页出现 p1 标题"基于GPT大模型…"，p2 自身内容缺失 | 段落跨页分配错误（p1 尾段落被分到 p2 的 region） | 跨页段落归属逻辑需修正 |

### P1 结构丢失

| # | 问题 | 根因 | 修复方案 |
| --- | --- | --- | --- |
| 3 | bullet 标记（■/▪）全部丢失 | 源用 Wingdings-Regular 字体（0x6E=■、0xA7=▪），重排时 companion/Noto 字体将 0x6E 渲染为字母 n | ①文字提取层：Wingdings→Unicode 映射（已实现 normalize_symbol_bullet，未传导到 reflow）②写出层：bullet 行保持 Wingdings 字体回放 |
| 4 | bullet 缩进层级丢失（一级 ■ / 二级 ▪） | typeset_paragraph 贪心 wrap 不理解列表结构 | 检测 bullet 前缀行，保留缩进量 |
| 5 | 白色容器矩形与译文不对齐 | 容器是源 PDF 的矩形图形（为中文尺寸设计），英文更长溢出 | 检测容器矩形→将译文限制在容器内，或扩展容器到译文尺寸 |
| 6 | 行距过小/文字重叠 | typeset_paragraph 的 line_skip 对此 PDF 过小 | 用源行距（source_line_pitch 已有），对无边框段落动态调整 |

### P2 文字手术

| # | 问题 | 根因 | 修复方案 |
| --- | --- | --- | --- |
| 7 | 中文残留可见（"Introdu"、"Takeaw" 等截断词） | clone_page_without_text 的 BT..ET 切割未覆盖所有 Form XObject 嵌套层级 | 深度遍历 form 资源树，对所有层级的文字都做 splice |
| 8 | footer Boolan 描述文字丢失 | Footer 类段落不做翻译，verbatim 路径的 line_anchored_output 可能因缺少 source_lines 而跳过 | 确保 Footer 段落有 paragraph_lines，verbatim 回放正常执行 |

### P3 渲染

| # | 问题 | 根因 | 修复方案 |
| --- | --- | --- | --- |
| 9 | 深蓝色背景覆盖整页 | torcular-render 的 graphics state 处理：大坐标 clip path + footer band fill 被错误扩散 | **在 main 分支上修复**（需渲染 agent 协助） |

## 实施顺序

1. **P0-1/2**：修复段落分配和溢出（消除内容丢失）
2. **P1-3/4**：bullet 保留（文字提取映射 + 列表结构重排）
3. **P2-7**：文字手术深度增强（消除中文残留）
4. **P1-5/6**：容器对齐 + 行距修正
5. **P3-9**：渲染 bug（main 分支）
