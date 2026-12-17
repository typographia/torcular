# 翻译版面保持类参考仓库调研（只读参考）

本文件记录 7 个"版面保持翻译/文档理解"开源项目的实地核对结果，用于指导
`torcular-write::translate` 的后续演进（R6 缺口：整页流替换与资源合并）。
所有仓库以 `--depth 1` 克隆到 `W:\typographia\refs-layout\`，**不在任何 git 仓库内、不参与构建**。

## 许可证与使用边界（重要）

| 仓库 | 许可证 | 允许动作 |
| --- | --- | --- |
| chocolatedesue/retain-pdf | MIT | 可读、可借鉴设计、可引用小段实现（保留版权声明） |
| docling-project/docling | MIT | 同上 |
| datalab-to/marker | Apache-2.0（模型权重 OpenRAIL-M） | 可读可借鉴；模型权重条款独立，不引入任何权重 |
| datalab-to/surya | Apache-2.0（模型权重 OpenRAIL-M） | 同上 |
| funstory-ai/BabelDOC | **AGPL-3.0** | **只读**：只看设计与数据结构思想，禁止复制代码 |
| PDFMathTranslate/PDFMathTranslate | **AGPL-3.0** | **只读**：同上 |
| opendatalab/MinerU | MinerU Open Source License（自定义） | **只读**：仅看 JSON 结构与流程，禁止复制代码 |

规则：AGPL/自定义许可仓库的一切实现细节只能转述为"设计要点"，我方代码必须独立实现；
MIT/Apache 仓库也只在确有必要时引用小段，且保留出处注释。**七个仓库均不新增依赖边**。

## 快照

| 仓库 | 本地目录 | 提交 |
| --- | --- | --- |
| BabelDOC | `refs-layout\babeldoc` | `9db85ba` |
| PDFMathTranslate | `refs-layout\pdfmathtranslate` | `6950f77` |
| retain-pdf (RetainPDF) | `refs-layout\retain-pdf` | `c986417` |
| docling | `refs-layout\docling` | `75bbd03` |
| marker | `refs-layout\marker` | `c7c3f00` |
| surya | `refs-layout\surya` | `2b5782b` |
| MinerU | `refs-layout\mineru` | `b9dce50` |

## 各仓库要点与可借鉴项

### retain-pdf（MIT，最接近我们的目标）

- 定位：全栈"版面保持"PDF 翻译（OCR/布局解析 → 文档模型 → 翻译块 → 版面再合成）。
- 核心：先把页面规范化为 **document.v1**（块级：类型、bbox、阅读序、续页提示），翻译只作用于
  文本块，再按版面重新排版写回，而不是在原位拉伸文本。
- 可借鉴：
  1. **块级角色表**：正文 / 标题 / 列表 / 表格 / 图注 / 公式 / 代码 / 页眉页脚，每类有独立的
     翻译与排版策略（代码/公式默认不译、表格单元格内译、图注跟随图）。
  2. **续页提示（continuation hint）**：跨页段落合并后再送译，避免句子被页切开。
  3. **稳定块定位符**：page + block index + bbox 作为翻译决策与回写的公共键。
- 对应我方：`torcular-docmodel` 已有块级模型，缺"角色/续页/决策日志"三者；`translate/dual.rs`
  已按 region 重排，缺按角色的策略表。

### BabelDOC（AGPL-3.0，只读）

- 核心：自建 **IL（Intermediate Language）**：`PageLayout` / `Box` / `GraphicState` / `PdfPath`
  / `PdfFigure` / `PdfXobjForm` / `PdfFont` / `GraphicState`，逐字符带指令流；翻译时在 IL 上
  做"删文本操作、留图形操作"的变换，再整体重放。
- 可借鉴（仅设计）：
  1. **保留非文本内容**是版面保持的关键：文本取自 IL 的字符层，图/线/表框仍走原内容流。
  2. **图形状态随字符携带**（`passthrough_per_char_instruction`）——这正对应我们
     `content_edit` 里"按 span 删/换、其余操作原样"的做法，可用来对齐验收标准。
  3. 双遍：先抽取+翻译，再按 IL 重排文本；不要边译边改内容流。
- 不借鉴：其 AGPL 实现与 IL 序列化格式。

### PDFMathTranslate（AGPL-3.0，只读）

- 核心：pdfminer 字符级抽取 + 规则排除（公式按字体名正则 `vfont`、图/表按区域），
  翻译后覆盖绘制，公式与图形区域原样保留。
- 可借鉴（仅设计）：
  1. **排除类别是一等公民**：公式/图/表先成"保护区域"，翻译阶段直接跳过。
  2. **字体名启发式识别公式**：确定性规则、零模型，可作为我方默认策略，再由 docmodel
     的角色标注覆盖。
  3. 保护区域用 bbox 集合表达，与我们的 region 模型天然一致。

### docling（MIT）

- 核心：`DoclingDocument` 统一文档表示：**body / furniture 两棵树** + 阅读序 + 层级
  （`export_to_dict/markdown` 均按阅读序迭代）。
- 可借鉴：
  1. **furniture 与 body 分离**：页眉/页脚/页码/水印永不翻译，也不参与版面估计。
  2. 阅读序是文档树的**属性**而非后处理排序——与我们 XY-Cut 的产物可互相校验。

### marker（Apache-2.0）

- 核心：`builders/` 流水线 `layout → line → ocr → structure → document`，块级合并 + 表格/图注配对。
- 可借鉴：**块合并规则**（相邻行合并成段、表头与表体绑定、图与图注绑定），以及"低置信度
  块回退为图片保护"的策略。

### surya（Apache-2.0）

- 核心：模型化布局检测 / 阅读序 / 表格识别（`detect_layout.py`、`table_recognition.py`）。
- 可借鉴：把"模型后端"定位为**可选 provider**（类似我们 XFA 的 feature 方式），默认零依赖；
  表格结构（行列）识别可用来决定单元格内翻译粒度。

### MinerU（自定义许可，只读）

- 核心：`middle JSON`——页 → 块（bbox、类型、阅读序）的稳定中间格式，跨页续接与定位符稳定。
- 可借鉴（仅设计）：中间 JSON 的字段选择（页号、块序、bbox、类型、文本、跨页标记），
  作为我们 `translate_decisions.jsonl` 的字段基线。

## 落地清单（按优先级，含验收标准）

1. **翻译决策日志** `translate_decisions.jsonl`（**DONE**，T-DECISIONS-1）：每段一行
   `{page, block, order, id, role, class, bbox, action(L1..L4), status, src_hash, dst_hash, layout, reordered}`。
   验收（实测）：`a11y_160f.pdf --mock zh` 两次运行日志逐字节相同；未给 `--decisions`
   时不产生该工件；`tricky.pdf` 单栏 `--layout native|xycut` 输出字节相同。
2. **块角色表 + 保护区域**（**DONE**）：`Paragraph::is_translatable` 即角色策略——
   body/heading/caption/footnote/list_item/reference/cell 译，formula/code/table/
   header/footer/abandon 保原样。验收：单测 `role_table_skips_furniture_formulas_code_and_tables`
   覆盖 formula/code/table/header/footer 五类，全部 `action=skip_policy`。
3. **furniture 排除**（**DONE**，同上）：页眉/页脚不进翻译队列；`a11y_160f.pdf`
   的 2 个 header 段在日志中为 `skip_policy`，正文 33 段正常翻译。
4. **跨页续接**（**DONE**）：`cross_page_pairs` 一处检测，`merge_cross_page_units`
   先给 provider 一次合并句、`split_translation` 按源长度比例在句界/词界切回两页
   （两侧各一条决策，`action=translate_merged`，`merged=true`）。验收：
   单测 `cross_page_merge_translates_once_and_splits_back`（1 次 provider 调用、
   两段非空且拼回等于译文、二次调用 0）；端到端
   `a_sentence_split_across_pages_is_translated_once`（两页 PDF，`cross_page_units=1`，
   日志 2 条 `translate_merged`）。
5. **XY-Cut 决策写入日志**（**DONE**）：日志的 `layout`/`reordered` 字段落盘。
   验收：单测 `xy_cut_orders_two_columns_after_a_full_width_band` 证明 header 先、
   左栏后、右栏后且二次调用为 no-op；`tricky.pdf` 单栏 `reordered=false` 且
   native/xycut 输出字节相同；`a11y_160f.pdf` 两栏 `reordered=true`、
   日志 x 逆序 15(native)→13(xycut)（含表格/图注，非纯两栏，仅作参考）。

参考：`docs/notes/translate-reference-paperforge-ocr.md`（XY-Cut++ 已实现，其余条目仍有效）。
