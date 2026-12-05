# 翻译版面保持：规则表说明

本文档单独说明翻译管线中所有**规则表**（人工维护的枚举判断）。规则表与
数值耦合的区别见
[translate-numeric-coupling-audit.md](translate-numeric-coupling-audit.md)：
规则表的判断形式是确定的（"名字含 X ⇒ 类别 Y"、"码点 ∈ 区块 ⇒ 保护"），
需要维护的是**表项**，而不是阈值。

## 维护总则

1. **每个表项必须可追溯到一个语料失败案例**：新增/修改表项时，在提交
   信息或下表"来源"列写明是哪篇文档的什么缺陷触发的（例如
   `nimbusrom` ← NimbusRomNo9L 衬线识别失败，2311 正文落回主字体）。
2. **每个表至少有一个单测钉住**代表性表项（见文末"钉住单测"）。
3. **先窄后宽**：优先加具体片段（`nimbusrom`），避免宽片段（`roman`）
   误伤；宽片段必须配排除样例的单测。
4. 表项冲突时按本文档各表的**判定顺序**执行（如 mono 先于 sans 先于
   serif）。

---

## T1 数学字体名片段

- 位置：`torcular-layout/src/doc_ir.rs::is_math_font`（段落/行分类）、
  `torcular-write/src/translate.rs::font_name_is_math`（run 保留原字体）。
- 判定规则：字体基名（小写化）**包含任一片段** ⇒ 该 face 视为数学 face；
  其 run 的文字按公式内容处理（verbatim、逐 glyph 回放、不进泄漏探针）。
- 附加内容规则（`run_is_math_font`）：CMR（LaTeX 正文罗马体）只有在
  run **不含字母**时才算数学（作者上标 `1,2` 是 CMR8）。
- 表项与来源：

| 片段 | 来源 |
| --- | --- |
| cmmi/cmsy/cmex | Computer Modern 数学三件套（arxiv 语料） |
| cmr?no | pdfium 对无 ToUnicode 的 CMR 子集命名（1901.00596 公式行丢失案例） |
| math / mtmi / mtsy / mtex / mjx / stix / xits / msam / msbm / euler / asana | 常见数学 face 家族 |
| latinmodern / texgyre / mathematica | 后续语料回填（曾在 arxiv_2404 误伤后按内容规则收敛） |
| **排除**：`Symbol`（base-14） | 普通文档用作 bullet/dingbat，不算数学 |

- 维护：新数学 face 家族 → 加片段 + 一篇文档样例；若片段误伤正文，
  优先补内容规则而不是删片段。

## T2 等宽 / 无衬线 / 衬线家族名（输出 companion 选择）

- 位置：`torcular-write/src/translate.rs::font_name_is_monospace /
  font_name_is_sans / font_name_is_serif / font_family`。
- 判定顺序：**mono → sans → serif**，都不中 ⇒ 主字体（family 0）。
  mono 同时是代码判别（T7）的输入。
- 表项与来源：

| 表 | 代表表项 | 来源/注意事项 |
| --- | --- | --- |
| mono | courier, cmtt, lmtt, consol, menlo, inconsolata, typewriter, nimbusmon, freemono, source code/sourcecode, fira code/fira mono, jetbrains, iosevka, cascadia, anonymous pro, roboto mono, ibm plex mono, space mono, andale | TUD p27 代码清单（CourierNewPS）、2311 图例（Inconsolata） |
| sans | arial, helvet, sans, verdana, calibri, tahoma, segoe, roboto, open sans, lato, futura, frutiger, myriad, trebuchet, candara, corbel, gothic, univers, "din " | TUD 正文/标题（ArialMT） |
| serif | times, serif, georgia, garamond, cambria, palatino, "nimbus rom", **nimbusrom**, roman, minion, book, baskerville, caslon, century, schoolbook, termes, cmr, charter | `nimbusrom` ← NimbusRomNo9L（2311 正文） |

- 维护：识别错族（衬线落回主字体、误判 sans）→ 加窄片段 + 单测
  `source_faces_select_their_companion_family` 扩展样例。
- 兜底规则（非表项）：companion 无法编码该行字符（CJK/符号）⇒ 逐行回退
  主字体。

## T3 符号保护区间（notation，永不翻译）

- 位置：`torcular-layout/src/doc_ir.rs::keep_symbol_char`（经
  `protected_spans` 生效）。
- 判定规则：码点 ∈ 下列区块 ⇒ 与 URL/DOI 同级保护，逐字节保留。
- 区块与依据（Unicode 区块名，规范规则）：

| 区块 | 码点 | 依据 |
| --- | --- | --- |
| 间隔号 | U+00B7 | 列表/分隔记号 |
| 各类 bullet | U+2022, U+2023, U+2043, U+2219 | `shift` 把 • 变 ‣（Noto 无此字形）导致 bullet 丢失——本表的触发案例 |
| 箭头 | U+2190..=U+21FF | 流程/指代记号 |
| 制表框线 | U+2500..=U+257F | 表格线是图形不是语言 |
| 几何图形 | U+25A0..=U+25FF | 图例符号 |
| 杂项符号 | U+2600..=U+27BF | dingbat/记号 |
| 杂项符号与箭头补充 | U+2B00..=U+2BFF | 同上 |

- 维护：新记号丢字 → 加**整个区块**（不加单个码点），并说明所属区块名。

## T4 泄漏探针符号集（notation 探针跳过）

- 位置：`torcular-write/src/translate.rs::probe_has_notation`。
- 判定规则：探针候选行含任一下列字符 ⇒ 该行不作为泄漏探针（公式内容
  按设计逐字保留）。
- 集合：关系符（= < > ≤ ≥ ≠ ≈ ≡ ∼ ∝）、大算子（∑ ∏ ∫ ∂ ∇ √ ∞）、
  量词/集合（∀ ∃ ∈ ∉ ⊂ ⊃ ⊆ ∪ ∩ ∅）、箭头（→ ← ↔ ⇒ ⇐ ↦ ∘）、
  **希腊字母 α..ω Α..Ω**、配对符号（⟨⟩ ⌊⌋ ⌈⌉ ∗ ⊕ ⊗）。
- 来源：ECS-LFCS（`lsortxExPrΓxv Hoare`）、paper（`dens(Dθ,sI)`）
  公式探针误报。
- 已知取舍：希腊语正文会被跳过泄漏探针（读回样本检查仍在）——若后续
  引入希腊语语料，应改为"希腊 + 至少一个运算符"的组合条件。
- 维护：新公式探针误报 → 先确认该行是否本应逐字保留，再考虑加字符。

## T5 URL 续行判别

- 位置：`torcular-write/src/translate.rs::ends_in_open_url /
  starts_url_continuation`（跨行保护），`doc_ir.rs::protected_spans`
  （行内保护前缀表）。
- 行内前缀表（规范 scheme，非经验）：`http:// https:// ftp:// www.
  mailto: doi: arxiv:`；bare DOI 规则 `10.` + ≥4 位数字 + `/`
  （DOI Handbook：registrant code ≥4 位）；e-mail `@` + `.`。
- 续行判别规则：前一行末 token 含 URL 语法且以 `: / ? & =` 结尾
  （开放的 URL）；下一行首 token 以 `//`、`www.` 开头，**或** 长度 ≥4 且
  含内部 `.` `/` `:` `%` `#` `~` `?` `&` `=`（"Next sentence" 这类
  短词被 ≥4 + 内部符号排除）。
- 来源：TUD 参考文献 `URL: https:` / `//public.nrao.edu/...` 断行被逐半
  "翻译"。
- 维护：新的断行方式（如 `%XX` 续行、`#fragment` 换行）→ 加续行符 +
  `open_url_tail_is_recognised_for_line_broken_urls` 扩展样例。

## T6 代码信号字符集

- 位置：`torcular-write/src/translate.rs::looks_like_code`。
- 判定规则：非空白字符中，下列字符出现 **≥ `CODE_MIN_SIGNALS`(2) 个**且
  占比 **≥ 1/`CODE_SIGNAL_DENOM`**（5 %）⇒ 文本具程序语法。
- 字符集：`{ } [ ] ( ) ; = < > # & | + * / \ _ " $ % ^ ~ \``
  （括号/运算符/预处理/引用/转义；**不含** `'` `:` `,` `.` `-`——散文常用）。
- 来源：Courier 小说（等宽但无信号字符）必须仍被翻译——本表与 T2 的
  mono 判定**合取**才是代码。
- 维护：新语言记号（如 APL/Julia 的 `←` `≡`）→ 先确认散文不含，再加；
  同时在 `open_url_tail...`/代码单测里补一正一负样例。

## T7 代码行/单元格判别（T2 × T6 的合取）

- 位置：`line_is_code` / `lines_are_code`（`translate.rs`）。
- 规则：非空白墨迹中等宽 face 占比 ≥ `CODE_MONO_SHARE`(60 %) **且**
  文本通过 T6；单元格按全文聚合判定。行内代码词：mono 且
  （行 mono 占比 < 60 % 或词本身具语法）。
- 表依赖：mono 表 = T2；信号表 = T6。本条无独立表项。

## T8 CJK 禁则字符表（排版断行）

- 位置：`torcular-write/src/translate.rs::is_forbidden_line_start /
  is_forbidden_line_end / apply_kinsoku`（作用于 `wrap_lines` 的折行结果）。
- 判定规则（追い出法/push-out，不做悬挂标点——那会超出框宽）：
  - 下一行**行首**出现行首禁则字符 ⇒ 当前行最后一个字符推到下一行；
  - 当前行**行末**出现行末禁则字符 ⇒ 该字符移到下一行行首；
  - 单字符行不处理（不能掏空）；每对相邻行最多迭代 8 次防级联震荡。
- 表项（来源：中文/日文排版规范 JIS X 4051 与 W3C《中文排版需求》的
  通行子集）：

| 类别 | 字符 |
| --- | --- |
| 行首禁则 | 句读 `。，、；：？！．`；结束括号引号 `）］｝〉》」』】〕”’`；省略 `…‥`；单位/记号 `‰°′″℃¢·％%`；迭字/长音 `々ゝゞ〆ヾー`；小假名/促音 `ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ`；ASCII `.,;:?!)]}` |
| 行末禁则 | 开启括号引号 `（［｛〈《「『【〔“‘([ {` |

- 来源案例：中文目标语（zh mock）重排时 `，` 落行首。
- 维护：新目标语禁则 → 按类别加整组，单测
  `kinsoku_pushes_forbidden_characters_off_line_boundaries` /
  `wrap_respects_kinsoku_for_cjk_text` 一正一负扩展。

## T9 目标语脚本检测（输出字体路由）

- 位置：`torcular-write/src/translate.rs::detect_script / TargetScript`。
- 判定规则：统计文本中各脚本区间的字符数，众数即为目标脚本。
- 表项：

| 脚本 | Unicode 区间 | 输出字体路由 |
| --- | --- | --- |
| Cyrillic | U+0400–04FF | Liberation companion（全覆盖 64/64） |
| Kana | U+3040–30FF, U+31F0–31FF | 主字体 `--font`（Liberation 无假名） |
| Hangul | U+AC00–D7AF, U+1100–11FF | 主字体 `--font`（Liberation 无谚文） |
| Latin | ASCII + U+0000–024F | Liberation companion |
| Other/混排 | CJK 统一汉字 U+4E00–9FFF 归 Other | 主字体 `--font` |

- 来源：ja/ko/西里尔目标语的字体路由需求。
- 维护：新脚本（阿拉伯、天城等）→ 加区间 + 路由规则 + 单测。
- CLI：`--font-jp [PATH]` / `--font-ko [PATH]` 自动检测系统 Noto Serif
  CJK TTC（传入路径则直接读取）。

---

## 钉住单测索引

| 表 | 单测 |
| --- | --- |
| T1/T2 | `translate::pdf_native_tests::source_faces_select_their_companion_family`；layout `is_math_font` 相关既有测试 |
| T3 | layout `protected_tests`（bullet/箭头保护） |
| T5 | `open_url_tail_is_recognised_for_line_broken_urls` |
| T6/T7 | `looks_like_code` 经由代码保留路径的语料样例（TUD p27 207 glyph 全对） |
| T4 | 经由 Vienna/ECS 泄漏修复样例（见 defect 笔记） |
| T8 | `kinsoku_pushes_forbidden_characters_off_line_boundaries`、`wrap_respects_kinsoku_for_cjk_text` |
| T9 | `cyrillic_routes_to_the_liberation_companion`、`kana_and_hangul_fall_back_to_the_main_font` |
| 推导型规则 | `synthetic_shear_follows_the_source_italic_angle`、`space_gap_uses_the_painted_whitespace_advance`、`reflow_pitch_comes_from_the_source_baselines` |
